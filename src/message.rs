use serde_json::{Value, json};

pub fn create_message(channel_id: &str, 
    bot_token: &str,
    content: &str
) -> Result<Value, Box<dyn std::error::Error>> {
    let resp = ureq::post(format!("https://discord.com/api/v10/channels/{channel_id}/messages"))
    .header("Authorization", format!("Bot {bot_token}"))
    .header("Content-Type", "application/json")
    .send(json!({ "content": content  }).to_string())?
    .body_mut()
    .read_to_string()?;

    Ok(serde_json::from_str(&resp)?)
}

pub fn get_message(channel_id: &str, 
    message_id: &str,
    bot_token: &str
) -> Result<Value, Box<dyn std::error::Error>> {
    let resp = ureq::get(format!("https://discord.com/api/v10/channels/{channel_id}/messages/{message_id}"))
    .header("Authorization", format!("Bot {bot_token}"))
    .header("Content-Type", "application/json")
    .call()?
    .body_mut()
    .read_to_string()?;

    Ok(serde_json::from_str(&resp)?)
}

pub fn get_channel_messages(channel_id: &str, 
    bot_token: &str
) -> Result<Value, Box<dyn std::error::Error>> {
    let resp = ureq::get(format!("https://discord.com/api/v10/channels/{channel_id}/messages"))
    .header("Authorization", format!("Bot {bot_token}"))
    .header("Content-Type", "application/json")
    .call()?
    .body_mut()
    .read_to_string()?;

    Ok(serde_json::from_str(&resp)?)
}

pub fn search_messages(guild_id: &str, 
    
    bot_token: &str,
) -> Result<Value, Box<dyn std::error::Error>> {
    let resp = ureq::get(format!("https://discord.com/api/v10/channels/{guild_id}/messages/search"))
    .header("Authorization", format!("Bot {bot_token}"))
    .header("Content-Type", "application/json")
    .call()?
    .body_mut()
    .read_to_string()?;

    Ok(serde_json::from_str(&resp)?)
}