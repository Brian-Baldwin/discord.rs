use discord_api::{Gateway, message};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let token = std::env::var("BOT_TOKEN")?;
    let mut gateway = Gateway::connect(&token)?;

    loop {
        let event = gateway.next_event()?;
        if event.name == "GUILD_CREATE" {
            for ch in event.data["channels"].as_array().into_iter().flatten() {
                if ch["name"] == "general" && ch["type"] == 0 {
                    if let Some(id) = ch["id"].as_str() {
                        println!("{:?}", message::create_message(id, &token, "Hello World!"));
                    }
                }
            }
        }
    }
}