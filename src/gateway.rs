use serde_json::{Value, json};
use std::env;
use std::error::Error;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

type Ws = WebSocket<MaybeTlsStream<TcpStream>>;

const MAX_RETRIES: u32 = 5;

#[derive(Debug, Clone)]
pub struct Event {
    pub name: String,
    pub data: Value,
}

pub struct Gateway {
    token: String,
    url: String,
    ws: Ws,
    next_beat: Instant,
    interval: Duration,
    seq: Value,
    session: Option<Session>,
    retries: u32,
}

struct Session {
    id: String,
    resume_url: String,
}

impl Gateway {
    pub fn connect(token: &str) -> Result<Self, Box<dyn Error>> {
        let body = ureq::get("https://discord.com/api/v10/gateway/bot")
            .header("Authorization", format!("Bot {token}"))
            .call()?
            .body_mut()
            .read_to_string()?;
        let info: Value = serde_json::from_str(&body)?;
        let url = info["url"].as_str().ok_or("no gateway url")?.to_string();

        let (ws, next_beat, interval) = ws_connect(&url, token, None)?;
        Ok(Self {
            token: token.to_string(),
            url,
            ws,
            next_beat,
            interval,
            seq: Value::Null,
            session: None,
            retries: 0,
        })
    }

    pub fn next_event(&mut self) -> Result<Event, Box<dyn Error>> {
        loop {
            if Instant::now() >= self.next_beat {
                let beat = json!({ "op": 1, "d": self.seq }).to_string();
                if self.ws.send(Message::text(beat)).is_err() {
                    self.reconnect()?;
                    continue;
                }
                self.next_beat = Instant::now() + self.interval;
            }

            let text = match self.ws.read() {
                Ok(Message::Text(text)) => text,
                Ok(Message::Close(frame)) => {
                    let code = frame.as_ref().map(|f| u16::from(f.code));
                    if code.is_some_and(is_fatal) {
                        return Err(format!("gateway closed: {frame:?}").into());
                    }
                    if matches!(code, Some(4007 | 4009)) {
                        self.session = None;
                    }
                    self.reconnect()?;
                    continue;
                }
                Ok(_) => continue,
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    continue;
                }
                Err(_) => {
                    self.reconnect()?;
                    continue;
                }
            };

            let mut msg: Value = serde_json::from_str(text.as_str())?;
            if !msg["s"].is_null() {
                self.seq = msg["s"].clone();
            }
            match msg["op"].as_u64() {
                Some(0) => {
                    self.retries = 0;
                    let name = msg["t"].as_str().ok_or("event has no name")?.to_string();
                    let data = msg["d"].take();
                    if name == "READY" {
                        self.session = Some(Session {
                            id: data["session_id"].as_str().ok_or("no session_id")?.to_string(),
                            resume_url: data["resume_gateway_url"]
                                .as_str()
                                .ok_or("no resume url")?
                                .to_string(),
                        });
                    }
                    return Ok(Event { name, data });
                }
                Some(1) => self.next_beat = Instant::now(),
                Some(7) => self.reconnect()?,
                Some(9) => {
                    self.session = None;
                    self.reconnect()?;
                }
                _ => {} // 11 = heartbeat acknowledged
            }
        }
    }

    fn reconnect(&mut self) -> Result<(), Box<dyn Error>> {
        let mut last_error = None;
        while self.retries < MAX_RETRIES {
            if self.session.is_none() || self.retries > 0 {
                thread::sleep(Duration::from_secs(2 << self.retries));
            }
            self.retries += 1;

            let result = match &self.session {
                Some(s) => ws_connect(&s.resume_url, &self.token, Some((&s.id, &self.seq))),
                None => {
                    self.seq = Value::Null;
                    ws_connect(&self.url, &self.token, None)
                }
            };
            match result {
                Ok((ws, next_beat, interval)) => {
                    self.ws = ws;
                    self.next_beat = next_beat;
                    self.interval = interval;
                    return Ok(());
                }
                Err(e) => last_error = Some(e),
            }
        }
        self.retries = 0;
        Err(last_error.unwrap_or_else(|| "gateway connection keeps dropping".into()))
    }
}

fn is_fatal(code: u16) -> bool {
    matches!(code, 4004 | 4010..=4014)
}

fn ws_connect(
    url: &str,
    bot_token: &str,
    resume: Option<(&str, &Value)>,
) -> Result<(Ws, Instant, Duration), Box<dyn Error>> {
    let (mut ws, _) = tungstenite::connect(format!("{url}/?v=10&encoding=json"))?;

    let hello: Value = serde_json::from_str(ws.read()?.to_text()?)?;
    let ms = hello["d"]["heartbeat_interval"].as_u64().ok_or("expected Hello")?;
    let interval = Duration::from_millis(ms);

    let login = match resume {
        Some((session_id, seq)) => json!({
            "op": 6,
            "d": { "token": bot_token, "session_id": session_id, "seq": seq }
        }),
        None => json!({
            "op": 2,
            "d": {
                "token": bot_token,
                "intents": (1 << 0) | (1 << 9),
                "properties": { "os": env::consts::OS, "browser": "discord-api", "device": "discord-api" }
            }
        }),
    };
    ws.send(Message::text(login.to_string()))?;

    if let MaybeTlsStream::NativeTls(s) = ws.get_ref() {
        s.get_ref().set_read_timeout(Some(Duration::from_secs(1)))?;
    }

    let next_beat = Instant::now() + interval / 2;
    Ok((ws, next_beat, interval))
}
