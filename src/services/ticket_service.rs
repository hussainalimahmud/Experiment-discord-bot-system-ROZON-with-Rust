use std::time::Duration;

pub struct TicketService;

pub const TICKET_CLEANUP_INTERVAL: Duration = Duration::from_secs(300);
pub const TICKET_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(3600);

impl TicketService {
    pub fn channel_name(display_name: &str) -> String {
        let sanitized = display_name
            .chars()
            .filter_map(|character| {
                if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                    Some(character.to_ascii_lowercase())
                } else if character.is_whitespace() {
                    Some('-')
                } else {
                    None
                }
            })
            .collect::<String>();

        let name = if sanitized.is_empty() {
            "member".to_string()
        } else {
            sanitized
        };

        format!("tiket-{name}")
    }
}
