use rusqlite::Result;

use crate::database::Database;
use crate::models::prisoner::Prisoner;

pub struct PrisonerRepository<'a> {
    database: &'a Database,
}

impl<'a> PrisonerRepository<'a> {
    pub fn new(database: &'a Database) -> Self {
        Self { database }
    }

    pub fn insert(&self, prisoner: &Prisoner) -> Result<()> {
        let connection = self.database.connection()?;

        connection.execute(
            "INSERT OR IGNORE INTO penjara (user_id, saved_roles, jailed_by, jailed_at, release_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                &prisoner.user_id,
                &prisoner.saved_roles,
                &prisoner.jailed_by,
                prisoner.jailed_at,
                prisoner.release_at,
            ),
        )?;

        Ok(())
    }

    pub fn exists(&self, user_id: &str) -> Result<bool> {
        let connection = self.database.connection()?;
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM penjara WHERE user_id = ?1",
            [user_id],
            |row| row.get(0),
        )?;

        Ok(count > 0)
    }

    pub fn get(&self, user_id: &str) -> Result<Option<Prisoner>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT user_id, saved_roles, jailed_by, jailed_at, release_at
             FROM penjara WHERE user_id = ?1",
        )?;

        let mut rows = statement.query_map([user_id], |row| {
            Ok(Prisoner {
                user_id: row.get(0)?,
                saved_roles: row.get(1)?,
                jailed_by: row.get(2)?,
                jailed_at: row.get(3)?,
                release_at: row.get(4)?,
            })
        })?;

        match rows.next() {
            Some(Ok(prisoner)) => Ok(Some(prisoner)),
            _ => Ok(None),
        }
    }

    pub fn list_all(&self) -> Result<Vec<Prisoner>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT user_id, saved_roles, jailed_by, jailed_at, release_at
             FROM penjara ORDER BY jailed_at ASC",
        )?;

        let prisoners = statement
            .query_map([], |row| {
                Ok(Prisoner {
                    user_id: row.get(0)?,
                    saved_roles: row.get(1)?,
                    jailed_by: row.get(2)?,
                    jailed_at: row.get(3)?,
                    release_at: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        Ok(prisoners)
    }

    pub fn list_due(&self, now: i64) -> Result<Vec<Prisoner>> {
        let connection = self.database.connection()?;
        let mut statement = connection.prepare(
            "SELECT user_id, saved_roles, jailed_by, jailed_at, release_at
             FROM penjara
             WHERE release_at IS NOT NULL AND release_at <= ?1
             ORDER BY release_at ASC",
        )?;

        let prisoners = statement
            .query_map([now], |row| {
                Ok(Prisoner {
                    user_id: row.get(0)?,
                    saved_roles: row.get(1)?,
                    jailed_by: row.get(2)?,
                    jailed_at: row.get(3)?,
                    release_at: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;

        Ok(prisoners)
    }

    pub fn delete(&self, user_id: &str) -> Result<bool> {
        let connection = self.database.connection()?;
        let changed = connection.execute("DELETE FROM penjara WHERE user_id = ?1", [user_id])?;

        Ok(changed > 0)
    }
}
