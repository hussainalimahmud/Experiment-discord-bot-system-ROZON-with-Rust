use rusqlite::Result;

use crate::database::Database;
use crate::models::user::User;

pub struct UserRepository<'a> {
    database: &'a Database,
}

impl<'a> UserRepository<'a> {
    pub fn new(database: &'a Database) -> Self {
        Self { database }
    }

    pub fn ensure_user(&self, user_id: &str) -> Result<()> {
        let connection = self.database.connection()?;

        connection.execute(
            "INSERT OR IGNORE INTO users (user_id, msg_count, points) VALUES (?1, 0, 0)",
            [user_id],
        )?;

        Ok(())
    }

    pub fn record_message(&self, user_id: &str, toxic: bool) -> Result<(i64, i64)> {
        let mut connection = self.database.connection()?;
        let transaction = connection.transaction()?;

        transaction.execute(
            "INSERT OR IGNORE INTO users (user_id, msg_count, points) VALUES (?1, 0, 0)",
            [user_id],
        )?;

        let old_points: i64 = transaction.query_row(
            "SELECT points FROM users WHERE user_id = ?1",
            [user_id],
            |row| row.get(0),
        )?;

        let delta = if toxic { -1 } else { 1 };

        transaction.execute(
            "UPDATE users SET msg_count = msg_count + 1, points = points + ?1 WHERE user_id = ?2",
            (delta, user_id),
        )?;

        let new_points: i64 = transaction.query_row(
            "SELECT points FROM users WHERE user_id = ?1",
            [user_id],
            |row| row.get(0),
        )?;

        transaction.commit()?;

        Ok((old_points, new_points))
    }

    pub fn add_points(&self, user_id: &str, amount: i64) -> Result<i64> {
        let mut connection = self.database.connection()?;
        let transaction = connection.transaction()?;

        transaction.execute(
            "INSERT OR IGNORE INTO users (user_id, msg_count, points) VALUES (?1, 0, 0)",
            [user_id],
        )?;

        transaction.execute(
            "UPDATE users SET points = points + ?1 WHERE user_id = ?2",
            (amount, user_id),
        )?;

        let points: i64 = transaction.query_row(
            "SELECT points FROM users WHERE user_id = ?1",
            [user_id],
            |row| row.get(0),
        )?;

        transaction.commit()?;

        Ok(points)
    }

    pub fn get_stats(&self, user_id: &str) -> Result<User> {
        self.ensure_user(user_id)?;
        let connection = self.database.connection()?;

        connection.query_row(
            "SELECT CAST(user_id AS TEXT), msg_count, points FROM users WHERE user_id = ?1",
            [user_id],
            |row| {
                Ok(User {
                    user_id: row.get(0)?,
                    msg_count: row.get(1)?,
                    points: row.get(2)?,
                })
            },
        )
    }

    pub fn top_points(&self, limit: i64) -> Result<Vec<User>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT CAST(user_id AS TEXT), msg_count, points
             FROM users
             ORDER BY points DESC, msg_count DESC
             LIMIT ?1",
        )?;

        let users = statement
            .query_map([limit], |row| {
                Ok(User {
                    user_id: row.get(0)?,
                    msg_count: row.get(1)?,
                    points: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        Ok(users)
    }

    pub fn list_all(&self) -> Result<Vec<User>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT CAST(user_id AS TEXT), msg_count, points FROM users",
        )?;

        let users = statement
            .query_map([], |row| {
                Ok(User {
                    user_id: row.get(0)?,
                    msg_count: row.get(1)?,
                    points: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        Ok(users)
    }
}
