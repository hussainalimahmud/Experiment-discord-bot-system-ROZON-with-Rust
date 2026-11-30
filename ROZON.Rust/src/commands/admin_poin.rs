pub const NAME: &str = "admin_poin";

pub fn name() -> &'static str {
    NAME
}

use rusqlite::Result;

use crate::services::point_service::PointService;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Give,
    Reduce,
}

pub fn parse_action(value: &str) -> Option<Action> {
    match value {
        "beri" => Some(Action::Give),
        "kurangi" => Some(Action::Reduce),
        _ => None,
    }
}

pub const MEMBER_OPTION_NAMES: &[&str] = &[
    "member",
    "member_2",
    "member_3",
    "member_4",
    "member_5",
    "member_6",
    "member_7",
    "member_8",
    "member_9",
    "member_10",
];

pub fn apply(
    service: &PointService<'_>,
    action: Action,
    user_id: &str,
    amount: i64,
) -> Result<i64> {
    let change = match action {
        Action::Give => amount.abs(),
        Action::Reduce => -amount.abs(),
    };

    service.add_admin_points(user_id, change)
}
