#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    pub id: i64,
    pub user_id: String,
    pub channel_id: String,
    pub task: String,
    pub scheduled_at: String,
    pub is_public: bool,
}

impl Reminder {
    pub fn new(
        user_id: impl Into<String>,
        channel_id: impl Into<String>,
        task: impl Into<String>,
        scheduled_at: impl Into<String>,
        is_public: bool,
    ) -> Self {
        Self {
            id: 0,
            user_id: user_id.into(),
            channel_id: channel_id.into(),
            task: task.into(),
            scheduled_at: scheduled_at.into(),
            is_public,
        }
    }
}
