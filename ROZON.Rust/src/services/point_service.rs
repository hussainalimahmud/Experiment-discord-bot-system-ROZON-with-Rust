use rusqlite::Result;

use crate::database::Database;
use crate::repositories::user_repository::UserRepository;
use crate::models::user::User;

pub struct PointService<'a> {
    users: UserRepository<'a>,
}

impl<'a> PointService<'a> {
    pub fn new(database: &'a Database) -> Self {
        Self {
            users: UserRepository::new(database),
        }
    }

    pub fn record_message(&self, user_id: &str, toxic: bool) -> Result<(i64, i64)> {
        self.users.record_message(user_id, toxic)
    }

    pub fn add_admin_points(&self, user_id: &str, amount: i64) -> Result<i64> {
        self.users.add_points(user_id, amount)
    }

    pub fn penalize_soundboard(&self, user_id: &str) -> Result<i64> {
        self.users.add_points(user_id, -2)
    }

    pub fn get_user_stats(&self, user_id: &str) -> Result<User> {
        self.users.get_stats(user_id)
    }

    pub fn get_top_points(&self, limit: i64) -> Result<Vec<User>> {
        self.users.top_points(limit)
    }

    pub fn get_all_users(&self) -> Result<Vec<User>> {
        self.users.list_all()
    }

    pub fn ensure_user(&self, user_id: &str) -> Result<()> {
        self.users.ensure_user(user_id)
    }

}
