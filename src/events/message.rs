use crate::services::text_filter_service::TextFilterService;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageAnalysis {
    pub is_toxic: bool,
    pub is_greeting: bool,
    pub is_farewell: bool,
    pub is_ping: bool,
    pub is_login: bool,
    pub is_rules: bool,
}

pub fn analyze_message(
    content: &str,
    filter: &TextFilterService,
    command_ping: &str,
    command_login: &str,
    command_rules: &str,
) -> MessageAnalysis {
    let trimmed = content.trim().to_lowercase();
    let normalized = TextFilterService::normalize(content);

    MessageAnalysis {
        is_toxic: filter.contains_bad_word(&normalized),
        is_greeting: filter.contains_greeting(&normalized),
        is_farewell: filter.contains_farewell(&normalized),
        is_ping: trimmed == command_ping,
        is_login: trimmed == command_login,
        is_rules: trimmed == command_rules,
    }
}
