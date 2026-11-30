pub const NAME: &str = "admin_role";

pub fn name() -> &'static str {
    NAME
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Add,
    Remove,
    List,
}

pub fn parse_action(value: &str) -> Option<Action> {
    match value {
        "tambah" => Some(Action::Add),
        "cabut" => Some(Action::Remove),
        "lihat" => Some(Action::List),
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

pub const ROLE_OPTION_NAMES: &[&str] = &[
    "role_1",
    "role_2",
    "role_3",
    "role_4",
    "role_5",
    "role_6",
    "role_7",
    "role_8",
    "role_9",
    "role_10",
];


