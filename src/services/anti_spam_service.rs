use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const CHAT_FLOOD_LIMIT: usize = 3;
pub const CHAT_FLOOD_WINDOW: Duration = Duration::from_secs(5);
pub const CHAT_DUPLICATE_LIMIT: usize = 3;
pub const CHAT_DUPLICATE_WINDOW: Duration = Duration::from_secs(8);

pub struct AntiSpamService {
    events: Mutex<HashMap<String, Vec<Instant>>>,
    limit: usize,
    window: Duration,
}

impl AntiSpamService {
    pub fn new(limit: usize, window: Duration) -> Self {
        Self {
            events: Mutex::new(HashMap::new()),
            limit,
            window,
        }
    }
}

struct ChatState {
    flood_events: Vec<Instant>,
    duplicate_content: String,
    duplicate_events: Vec<Instant>,
}

pub struct ChatAntiSpamService {
    states: Mutex<HashMap<String, ChatState>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSpamDecision {
    Allowed,
    Flood,
    Duplicate,
}

impl ChatAntiSpamService {
    pub fn new() -> Self {
        Self {
            states: Mutex::new(HashMap::new()),
        }
    }

    pub fn record(&self, key: &str, content: &str, now: Instant) -> ChatSpamDecision {
        let Ok(mut states) = self.states.lock() else {
            return ChatSpamDecision::Allowed;
        };

        let normalized = content.trim().to_lowercase();
        let state = states.entry(key.to_string()).or_insert_with(|| ChatState {
            flood_events: Vec::new(),
            duplicate_content: normalized.clone(),
            duplicate_events: Vec::new(),
        });

        state
            .flood_events
            .retain(|event| now.duration_since(*event) <= CHAT_FLOOD_WINDOW);
        state.flood_events.push(now);

        if state.duplicate_content == normalized {
            state
                .duplicate_events
                .retain(|event| now.duration_since(*event) <= CHAT_DUPLICATE_WINDOW);
        } else {
            state.duplicate_content = normalized;
            state.duplicate_events.clear();
        }
        state.duplicate_events.push(now);

        if state.flood_events.len() > CHAT_FLOOD_LIMIT {
            ChatSpamDecision::Flood
        } else if state.duplicate_events.len() >= CHAT_DUPLICATE_LIMIT {
            ChatSpamDecision::Duplicate
        } else {
            ChatSpamDecision::Allowed
        }
    }

    pub fn clean(&self, now: Instant) -> usize {
        let Ok(mut states) = self.states.lock() else {
            return 0;
        };

        let before = states.len();
        states.retain(|_, state| {
            state
                .flood_events
                .retain(|event| now.duration_since(*event) <= CHAT_FLOOD_WINDOW);
            state
                .duplicate_events
                .retain(|event| now.duration_since(*event) <= CHAT_DUPLICATE_WINDOW);
            !state.flood_events.is_empty() || !state.duplicate_events.is_empty()
        });
        before.saturating_sub(states.len())
    }

    pub fn clear(&self, key: &str) {
        if let Ok(mut states) = self.states.lock() {
            states.remove(key);
        }
    }
}

impl AntiSpamService {

    pub fn record_soundboard(&self, user_id: &str, now: Instant) -> bool {
        let Ok(mut events) = self.events.lock() else {
            return false;
        };

        let user_events = events.entry(user_id.to_string()).or_default();
        user_events.retain(|event| now.duration_since(*event) <= self.window);
        user_events.push(now);

        user_events.len() >= self.limit
    }

    pub fn clean(&self, now: Instant) -> usize {
        let Ok(mut events) = self.events.lock() else {
            return 0;
        };

        let before = events.len();
        events.retain(|_, user_events| {
            user_events.retain(|event| now.duration_since(*event) <= self.window);
            !user_events.is_empty()
        });
        before.saturating_sub(events.len())
    }

}
