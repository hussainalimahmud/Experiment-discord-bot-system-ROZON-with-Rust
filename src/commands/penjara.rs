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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Jail,
    Free,
    List,
}

pub fn parse_action(value: &str) -> Option<Action> {
    match value {
        "penjara" => Some(Action::Jail),
        "bebaskan" => Some(Action::Free),
        "daftar" => Some(Action::List),
        _ => None,
    }
}

pub fn parse_duration(input: &str) -> Option<i64> {
    let input = input.trim().to_lowercase();
    if input == "infinite" || input == "permanen" {
        return None;
    }

    let (number_str, unit) = if input.ends_with("hari") || input.ends_with('d') {
        let num = input.trim_end_matches("hari").trim_end_matches('d').trim();
        (num, "d")
    } else if input.ends_with("jam") || input.ends_with('h') {
        let num = input.trim_end_matches("jam").trim_end_matches('h').trim();
        (num, "h")
    } else if input.ends_with("menit") || input.ends_with('m') {
        let num = input.trim_end_matches("menit").trim_end_matches('m').trim();
        (num, "m")
    } else {
        (input.as_str(), "d")
    };

    let number: i64 = number_str.parse().ok()?;
    if number <= 0 {
        return Some(0);
    }

    let seconds = match unit {
        "d" => number * 86400,
        "h" => number * 3600,
        "m" => number * 60,
        _ => return Some(0),
    };

    Some(seconds)
}
