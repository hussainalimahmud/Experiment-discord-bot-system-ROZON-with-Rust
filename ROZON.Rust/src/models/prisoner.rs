#[derive(Debug, Clone)]
pub struct Prisoner {
    pub user_id: String,
    pub saved_roles: String,
    pub jailed_by: String,
    pub jailed_at: i64,
    pub release_at: Option<i64>,
}

impl Prisoner {
    pub fn new(
        user_id: impl Into<String>,
        saved_roles: impl Into<String>,
        jailed_by: impl Into<String>,
        jailed_at: i64,
        release_at: Option<i64>,
    ) -> Self {
        Self {
            user_id: user_id.into(),
            saved_roles: saved_roles.into(),
            jailed_by: jailed_by.into(),
            jailed_at,
            release_at,
        }
    }

    pub fn saved_role_ids(&self) -> Vec<&str> {
        if self.saved_roles.is_empty() {
            Vec::new()
        } else {
            self.saved_roles.split(',').collect()
        }
    }

    pub fn is_infinite(&self) -> bool {
        self.release_at.is_none()
    }
}
