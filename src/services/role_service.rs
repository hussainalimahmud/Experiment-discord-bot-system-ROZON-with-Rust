use crate::config::Config;

pub struct RoleService;

impl RoleService {
    pub fn karma_tier_index(points: i64) -> usize {
        match points {
            points if points >= 100 => 0,
            points if points >= 30 => 1,
            points if points >= 0 => 2,
            points if points >= -50 => 3,
            _ => 4,
        }
    }

    pub fn criminal_role_id(config: &Config) -> &'static str {
        config.criminal_role_id
    }

    pub fn karma_role_ids(config: &Config) -> &'static [&'static str] {
        config.karma_role_ids
    }

    pub fn tier_role_ids(config: &Config) -> &'static [&'static str] {
        config.role_tingkatan_ids
    }
}
