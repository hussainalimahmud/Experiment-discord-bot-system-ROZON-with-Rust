use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::services::anti_spam_service::AntiSpamService;

pub const SOUNDBOARD_LIMIT: usize = 5;
pub const SOUNDBOARD_WINDOW: Duration = Duration::from_secs(10);
pub const TIMEOUT_DURATION: Duration = Duration::from_secs(60);
pub const AUTO_DISCONNECT_AFTER: Duration = Duration::from_secs(150);

pub struct VoiceHandler {
    anti_spam: AntiSpamService,
    penalty_until: Mutex<HashMap<String, Instant>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundboardDecision {
    Monitor,
    TimeoutAndPenalize,
}

impl VoiceHandler {
    pub fn new() -> Self {
        Self {
            anti_spam: AntiSpamService::new(SOUNDBOARD_LIMIT, SOUNDBOARD_WINDOW),
            penalty_until: Mutex::new(HashMap::new()),
        }
    }

    pub fn record_soundboard(&self, user_id: &str, now: Instant) -> SoundboardDecision {
        let Ok(mut penalty_until) = self.penalty_until.lock() else {
            return SoundboardDecision::Monitor;
        };

        if let Some(until) = penalty_until.get(user_id).copied() {
            if now < until {
                return SoundboardDecision::Monitor;
            }
            penalty_until.remove(user_id);
        }

        if self.anti_spam.record_soundboard(user_id, now) {
            penalty_until.insert(user_id.to_string(), now + TIMEOUT_DURATION);
            SoundboardDecision::TimeoutAndPenalize
        } else {
            SoundboardDecision::Monitor
        }
    }

    pub fn clean_soundboard_tracker(&self, now: Instant) -> usize {
        let mut cleaned = self.anti_spam.clean(now);
        if let Ok(mut penalty_until) = self.penalty_until.lock() {
            let before = penalty_until.len();
            penalty_until.retain(|_, until| now < *until);
            cleaned += before.saturating_sub(penalty_until.len());
        }
        cleaned
    }

    pub fn should_auto_disconnect(empty_since: Option<Instant>, now: Instant) -> bool {
        empty_since
            .map(|started| now.duration_since(started) >= AUTO_DISCONNECT_AFTER)
            .unwrap_or(false)
    }
}
