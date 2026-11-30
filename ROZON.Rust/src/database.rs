use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, Result};

pub struct Database {
    path: PathBuf,
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &str) -> Result<Self> {
        let connection = Connection::open(path)?;

        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -2048;
             PRAGMA busy_timeout = 5000;
             PRAGMA foreign_keys = ON;",
        )?;

        let database = Self {
            path: PathBuf::from(path),
            connection: Mutex::new(connection),
        };

        database.initialize_schema()?;
        Ok(database)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn connection(&self) -> Result<MutexGuard<'_, Connection>> {
        self.connection
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)
    }

    fn initialize_schema(&self) -> Result<()> {
        let connection = self.connection()?;

        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS users (
                user_id INTEGER PRIMARY KEY,
                msg_count INTEGER DEFAULT 0,
                points INTEGER DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS deadlines (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id TEXT,
                channel_id TEXT,
                tugas TEXT,
                waktu DATETIME,
                is_public BOOLEAN DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS penjara (
                user_id TEXT PRIMARY KEY,
                saved_roles TEXT NOT NULL DEFAULT '',
                jailed_by TEXT NOT NULL DEFAULT '',
                jailed_at DATETIME NOT NULL,
                release_at DATETIME
            );

            DROP TABLE IF EXISTS bot_access;",
        )?;

        self.ensure_column(&connection, "deadlines", "is_public", "BOOLEAN DEFAULT 0")?;

        Ok(())
    }

    fn ensure_column(
        &self,
        connection: &Connection,
        table: &str,
        column: &str,
        definition: &str,
    ) -> Result<()> {
        let query = format!(
            "SELECT COUNT(*) FROM pragma_table_info('{}') WHERE name = ?1",
            table
        );
        let exists: i64 = connection.query_row(&query, [column], |row| row.get(0))?;

        if exists == 0 {
            let statement = format!("ALTER TABLE {table} ADD COLUMN {column} {definition}");
            connection.execute(&statement, [])?;
        }

        Ok(())
    }
}
