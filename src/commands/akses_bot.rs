pub const NAME: &str = "akses_bot";

pub fn name() -> &'static str {
    NAME
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Give,
    Remove,
    List,
}

pub fn parse_action(value: &str) -> Option<Action> {
    match value {
        "beri" => Some(Action::Give),
        "cabut" => Some(Action::Remove),
        "list" => Some(Action::List),
        _ => None,
    }
}

pub const MEMBER_OPTION_NAMES: &[&str] = &[
    "member_1",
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
