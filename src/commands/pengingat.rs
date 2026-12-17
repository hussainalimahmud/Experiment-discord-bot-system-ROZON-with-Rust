pub const NAME: &str = "pengingat";

pub fn name() -> &'static str {
    NAME
}

use rusqlite::Result;

use crate::models::reminder::Reminder;
use crate::repositories::reminder_repository::ReminderRepository;
use crate::services::reminder_service::ReminderService;

pub fn create(
    repository: &ReminderRepository<'_>,
    user_id: &str,
    channel_id: &str,
    task: &str,
    scheduled_at: &str,
    is_public: bool,
) -> Result<i64, String> {
    let reminder = ReminderService::build(
        user_id,
        channel_id,
        task,
        scheduled_at,
        is_public,
    )?;

    repository.create(&reminder).map_err(|error| error.to_string())
}

pub fn list(repository: &ReminderRepository<'_>, user_id: &str) -> Result<Vec<Reminder>> {
    repository.list_by_user(user_id)
}

pub fn delete(repository: &ReminderRepository<'_>, reminder_id: i64) -> Result<bool> {
    repository.delete(reminder_id)
}
