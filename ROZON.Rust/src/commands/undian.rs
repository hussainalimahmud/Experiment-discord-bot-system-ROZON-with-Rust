pub const NAME: &str = "undian";

pub fn name() -> &'static str {
    NAME
}

use std::time::{SystemTime, UNIX_EPOCH};

pub fn extract_user_mentions(text: &str) -> Vec<String> {
    let mut mentions = Vec::new();
    let mut remainder = text;

    while let Some(start) = remainder.find("<@") {
        let after_start = &remainder[start + 2..];
        let after_prefix = if after_start.starts_with('!') {
            &after_start[1..]
        } else {
            after_start
        };

        if let Some(end) = after_prefix.find('>') {
            let id = &after_prefix[..end];
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                mentions.push(id.to_string());
            }
            remainder = &after_prefix[end + 1..];
        } else {
            break;
        }
    }

    mentions
}

pub fn validate_participants(participants: &[String]) -> Result<(), &'static str> {
    if participants.len() < 2 {
        Err("❌ Minimal pesertanya 2 orang dong Chuy biar bisa diundi! (Pastikan pakai tag @nama)")
    } else {
        Ok(())
    }
}

pub fn shuffle_participants(mut participants: Vec<String>) -> Vec<String> {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let mut state = seed | 1;

    for index in (1..participants.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let target = (state as usize) % (index + 1);
        participants.swap(index, target);
    }

    participants
}

pub fn build_step_description(fixed_lines: &str, current_user_id: &str, rank: usize) -> String {
    format!(
        "Jeng jeng! Inilah urutan hasil undiannya:\n\n{fixed_lines}**{rank}.** <@{current_user_id}> 🔄\n"
    )
}

pub fn build_final_description(results: &[String]) -> String {
    let mut text = String::from("Jeng jeng! Inilah urutan hasil undiannya:\n\n");
    for (index, user_id) in results.iter().enumerate() {
        text.push_str(&format!("**{}.** <@{user_id}> ✅\n", index + 1));
    }
    text
}
