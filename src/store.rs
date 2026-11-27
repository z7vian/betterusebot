//! The bot's `SQLite` database: each user's search provider and the spoilers posted through inline mode. The only
//! code that writes it.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, OptionalExtension, params};

use crate::core::settings::Choice;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS settings (
        user_id INTEGER PRIMARY KEY,
        category INTEGER NOT NULL,
        provider INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS spoilers (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        owner_id INTEGER NOT NULL,
        text TEXT NOT NULL,
        created_at INTEGER NOT NULL
    );
";

pub struct Store {
    db: Mutex<Connection>,
}

impl Store {
    /// Opens the database file, creating it and its tables when missing.
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Store> {
        Store::new(Connection::open(path)?)
    }

    /// A database that lives only in memory.
    pub fn in_memory() -> rusqlite::Result<Store> {
        Store::new(Connection::open_in_memory()?)
    }

    fn new(db: Connection) -> rusqlite::Result<Store> {
        db.execute_batch(SCHEMA)?;
        Ok(Store { db: Mutex::new(db) })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The provider `user` chose, or `None` when they never chose one.
    pub fn choice(&self, user: i64) -> rusqlite::Result<Option<Choice>> {
        self.db()
            .query_row("SELECT category, provider FROM settings WHERE user_id = ?1", params![user], |row| {
                Ok(Choice { category: row.get(0)?, provider: row.get(1)? })
            })
            .optional()
    }

    pub fn set_choice(&self, user: i64, choice: Choice) -> rusqlite::Result<()> {
        self.db().execute(
            "INSERT INTO settings (user_id, category, provider) VALUES (?1, ?2, ?3)
             ON CONFLICT (user_id) DO UPDATE SET category = excluded.category, provider = excluded.provider",
            params![user, choice.category, choice.provider],
        )?;
        Ok(())
    }

    /// Stores a spoiler and returns its id.
    pub fn add_spoiler(&self, owner: i64, text: &str, now_unix: i64) -> rusqlite::Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO spoilers (owner_id, text, created_at) VALUES (?1, ?2, ?3)",
            params![owner, text, now_unix],
        )?;
        Ok(db.last_insert_rowid())
    }

    pub fn spoiler(&self, id: i64) -> rusqlite::Result<Option<String>> {
        self.db().query_row("SELECT text FROM spoilers WHERE id = ?1", params![id], |row| row.get(0)).optional()
    }
}
