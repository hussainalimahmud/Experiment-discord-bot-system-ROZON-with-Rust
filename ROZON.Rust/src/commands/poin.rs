pub const NAME: &str = "poin";

pub fn name() -> &'static str {
    NAME
}

use rusqlite::Result;

use crate::models::user::User;
use crate::services::point_service::PointService;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Check,
    Top,
}

pub fn parse_action(value: &str) -> Option<Action> {
    match value {
        "cek" => Some(Action::Check),
        "top" => Some(Action::Top),
        _ => None,
    }
}

pub fn check(service: &PointService<'_>, user_id: &str) -> Result<User> {
    service.get_user_stats(user_id)
}

pub fn top(service: &PointService<'_>, limit: i64) -> Result<Vec<User>> {
    service.get_top_points(limit)
}
