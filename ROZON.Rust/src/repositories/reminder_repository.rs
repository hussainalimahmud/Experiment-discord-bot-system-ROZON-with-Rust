use rusqlite::Result;

use crate::database::Database;
use crate::models::reminder::Reminder;

pub struct ReminderRepository<'a> {
    database: &'a Database,
}

impl<'a> ReminderRepository<'a> {
    pub fn new(database: &'a Database) -> Self {
        Self { database }
    }

    pub fn create(&self, reminder: &Reminder) -> Result<i64> {
        let connection = self.database.connection()?;

        connection.execute(
            "INSERT INTO deadlines (user_id, channel_id, tugas, waktu, is_public)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                &reminder.user_id,
                &reminder.channel_id,
                &reminder.task,
                &reminder.scheduled_at,
                reminder.is_public,
            ),
        )?;

        Ok(connection.last_insert_rowid())
    }

    pub fn list_by_user(&self, user_id: &str) -> Result<Vec<Reminder>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, user_id, channel_id, tugas, waktu, is_public
             FROM deadlines
             WHERE user_id = ?1
             ORDER BY waktu ASC, id ASC",
        )?;

        let reminders = statement
            .query_map([user_id], |row| {
                Ok(Reminder {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    channel_id: row.get(2)?,
                    task: row.get(3)?,
                    scheduled_at: row.get(4)?,
                    is_public: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        Ok(reminders)
    }

    pub fn list_all(&self) -> Result<Vec<Reminder>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, user_id, channel_id, tugas, waktu, is_public
             FROM deadlines
             ORDER BY waktu ASC, id ASC",
        )?;

        let reminders = statement
            .query_map([], |row| {
                Ok(Reminder {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    channel_id: row.get(2)?,
                    task: row.get(3)?,
                    scheduled_at: row.get(4)?,
                    is_public: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        Ok(reminders)
    }

    pub fn list_due(&self, scheduled_at: &str) -> Result<Vec<Reminder>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, user_id, channel_id, tugas, waktu, is_public
             FROM deadlines
             WHERE (
                 CASE
                     WHEN substr(waktu, 3, 1) = '-' THEN substr(waktu, 7, 4) || '-' || substr(waktu, 4, 2) || '-' || substr(waktu, 1, 2) || ' ' || substr(waktu, 12, 5)
                     ELSE waktu
                 END
             ) <= (
                 CASE
                     WHEN substr(?1, 3, 1) = '-' THEN substr(?1, 7, 4) || '-' || substr(?1, 4, 2) || '-' || substr(?1, 1, 2) || ' ' || substr(?1, 12, 5)
                     ELSE ?1
                 END
             )
             ORDER BY waktu ASC, id ASC",
        )?;

        let reminders = statement
            .query_map([scheduled_at], |row| {
                Ok(Reminder {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    channel_id: row.get(2)?,
                    task: row.get(3)?,
                    scheduled_at: row.get(4)?,
                    is_public: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        Ok(reminders)
    }

    pub fn delete(&self, reminder_id: i64) -> Result<bool> {
        let connection = self.database.connection()?;
        let changed = connection.execute("DELETE FROM deadlines WHERE id = ?1", [reminder_id])?;

        Ok(changed > 0)
    }
}
