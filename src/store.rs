//! The bot's `SQLite` database: each user's search provider, the spoilers posted through inline mode, and how many
//! generation requests each user made today. The only code that writes it.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, OptionalExtension, params};

use crate::core::settings::Choice;
use crate::core::spoiler::Stored;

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
        created_at INTEGER NOT NULL,
        html INTEGER NOT NULL DEFAULT 0,
        file_id TEXT
    );
    CREATE TABLE IF NOT EXISTS generation_usage (
        user_id INTEGER NOT NULL,
        day INTEGER NOT NULL,
        count INTEGER NOT NULL,
        PRIMARY KEY (user_id, day)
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
        add_spoiler_columns(&db)?;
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
    pub fn add_spoiler(&self, owner: i64, spoiler: &Stored, now_unix: i64) -> rusqlite::Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO spoilers (owner_id, text, created_at, html, file_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![owner, spoiler.text, now_unix, spoiler.html, spoiler.file_id],
        )?;
        Ok(db.last_insert_rowid())
    }

    /// The spoiler stored under `id`.
    pub fn spoiler(&self, id: i64) -> rusqlite::Result<Option<Stored>> {
        self.db()
            .query_row("SELECT text, html, file_id FROM spoilers WHERE id = ?1", params![id], |row| {
                Ok(Stored { text: row.get(0)?, html: row.get(1)?, file_id: row.get(2)? })
            })
            .optional()
    }

    /// Counts one generation request of `user` on `day` when the user made fewer than `limit` that day, and says
    /// whether it was counted. The user's earlier days are dropped.
    pub fn spend_generation(&self, user: i64, day: i64, limit: u32) -> rusqlite::Result<bool> {
        if limit == 0 {
            return Ok(false);
        }
        let db = self.db();
        db.execute("DELETE FROM generation_usage WHERE user_id = ?1 AND day < ?2", params![user, day])?;
        let counted = db.execute(
            "INSERT INTO generation_usage (user_id, day, count) VALUES (?1, ?2, 1)
             ON CONFLICT (user_id, day) DO UPDATE SET count = count + 1 WHERE count < ?3",
            params![user, day, limit],
        )?;
        Ok(counted > 0)
    }
}

/// Gives a spoilers table from before media spoilers its `html` and `file_id` columns.
fn add_spoiler_columns(db: &Connection) -> rusqlite::Result<()> {
    let upgraded = db.prepare("SELECT 1 FROM pragma_table_info('spoilers') WHERE name = 'file_id'")?.exists([])?;
    if upgraded {
        return Ok(());
    }
    db.execute_batch(
        "ALTER TABLE spoilers ADD COLUMN html INTEGER NOT NULL DEFAULT 0;
         ALTER TABLE spoilers ADD COLUMN file_id TEXT;",
    )
}
