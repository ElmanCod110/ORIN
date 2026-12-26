use rusqlite::{Connection, Result};
use std::path::Path;

const INITIAL_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY NOT NULL,
    applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE TABLE IF NOT EXISTS telemetry_samples (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    observed_at TEXT NOT NULL,
    schema_version INTEGER NOT NULL,
    cpu_usage_percent REAL,
    memory_total_bytes INTEGER NOT NULL,
    memory_used_bytes INTEGER NOT NULL,
    memory_usage_percent REAL,
    process_count INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_telemetry_observed_at
    ON telemetry_samples(observed_at);
INSERT OR IGNORE INTO schema_migrations(version) VALUES (1);
";

pub fn initialize(path: &Path) -> Result<()> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute_batch(INITIAL_SCHEMA)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn schema_initialization_is_idempotent() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("test.sqlite3");
        initialize(&path).expect("first initialization");
        initialize(&path).expect("second initialization");

        let connection = Connection::open(path).expect("open database");
        let version: i64 = connection
            .query_row(
                "SELECT version FROM schema_migrations ORDER BY version DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .expect("read migration version");

        assert_eq!(version, 1);
    }
}
