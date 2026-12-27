use rusqlite::{params, Connection, OptionalExtension, Result};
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
CREATE INDEX IF NOT EXISTS idx_telemetry_observed_at ON telemetry_samples(observed_at);
CREATE TABLE IF NOT EXISTS intelligence_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    occurred_at TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    detail TEXT NOT NULL,
    process_pid INTEGER,
    process_started_at INTEGER,
    severity TEXT NOT NULL DEFAULT 'info'
);
CREATE INDEX IF NOT EXISTS idx_intelligence_events_time ON intelligence_events(occurred_at DESC);
CREATE TABLE IF NOT EXISTS collector_state (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS active_processes (
    pid INTEGER NOT NULL,
    started_at INTEGER NOT NULL,
    name TEXT NOT NULL,
    parent_pid INTEGER,
    PRIMARY KEY(pid, started_at)
);
INSERT OR IGNORE INTO schema_migrations(version) VALUES (1);
INSERT OR IGNORE INTO schema_migrations(version) VALUES (2);
";

pub fn initialize(path: &Path) -> Result<Connection> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute_batch(INITIAL_SCHEMA)?;
    Ok(connection)
}

pub fn record_snapshot(
    connection: &Connection,
    observed_at: &str,
    cpu: Option<f64>,
    memory_total: u64,
    memory_used: u64,
    memory_percent: Option<f64>,
    process_count: u64,
) -> Result<()> {
    connection.execute(
        "INSERT INTO telemetry_samples(observed_at, schema_version, cpu_usage_percent, memory_total_bytes, memory_used_bytes, memory_usage_percent, process_count) VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6)",
        params![observed_at, cpu, memory_total, memory_used, memory_percent, process_count],
    )?;
    let previous: Option<(Option<f64>, Option<f64>)> = connection
        .query_row(
            "SELECT cpu_usage_percent, memory_usage_percent FROM telemetry_samples WHERE id < last_insert_rowid() ORDER BY id DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((old_cpu, old_memory)) = previous {
        if let Some(current) = cpu {
            if current >= 80.0 && old_cpu.unwrap_or(0.0) < 80.0 {
                connection.execute(
                    "INSERT INTO intelligence_events(occurred_at,kind,title,detail,severity) VALUES (?1,'cpu_spike','CPU usage climbed sharply','Processor usage crossed 80%. ORIN recorded the change; check nearby process activity for context.','warning')",
                    [observed_at],
                )?;
            }
        }
        if let Some(current) = memory_percent {
            if current >= 90.0 && old_memory.unwrap_or(0.0) < 90.0 {
                connection.execute(
                    "INSERT INTO intelligence_events(occurred_at,kind,title,detail,severity) VALUES (?1,'memory_pressure','Memory pressure is elevated','Memory usage crossed 90%. This can make switching between apps or loading data feel slower.','warning')",
                    [observed_at],
                )?;
            }
        }
    }
    connection.execute(
        "DELETE FROM telemetry_samples WHERE id < (SELECT MAX(id) - 86400 FROM telemetry_samples)",
        [],
    )?;
    connection.execute(
        "DELETE FROM intelligence_events WHERE id < (SELECT MAX(id) - 2000 FROM intelligence_events)",
        [],
    )?;
    Ok(())
}

pub fn record_process_snapshot(
    connection: &Connection,
    observed_at: &str,
    snapshot: &crate::domain::process::ProcessSnapshot,
) -> Result<bool> {
    // A partial enumeration is evidence of uncertainty, not evidence that missing processes exited.
    if !snapshot.is_complete() {
        return Ok(false);
    }

    let tx = connection.unchecked_transaction()?;
    let initialized: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM collector_state WHERE key='process_snapshot_initialized')",
        [],
        |row| row.get(0),
    )?;
    let mut statement = tx.prepare("SELECT pid, started_at, name FROM active_processes")?;
    let previous = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, u32>(0)?,
                row.get::<_, u64>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>>>()?;
    drop(statement);

    for process in &snapshot.processes {
        let same_identity = previous.iter().any(|(pid, started_at, _)| {
            *pid == process.pid && *started_at == process.started_at_epoch_seconds
        });
        if same_identity || !initialized {
            continue;
        }

        if let Some((_, old_started_at, old_name)) =
            previous.iter().find(|(pid, _, _)| *pid == process.pid)
        {
            tx.execute(
                "INSERT INTO intelligence_events(occurred_at,kind,title,detail,process_pid,process_started_at,severity) VALUES (?1,'process_pid_reused',?2,?3,?4,?5,'info')",
                params![
                    observed_at,
                    format!("Process identity changed for PID {}", process.pid),
                    format!(
                        "PID {} previously belonged to {} (start time {}). It now belongs to {} (start time {}). The old and new processes are treated as different identities.",
                        process.pid, old_name, old_started_at, process.name, process.started_at_epoch_seconds
                    ),
                    process.pid,
                    process.started_at_epoch_seconds
                ],
            )?;
        } else {
            tx.execute(
                "INSERT INTO intelligence_events(occurred_at,kind,title,detail,process_pid,process_started_at,severity) VALUES (?1,'process_started',?2,?3,?4,?5,'info')",
                params![
                    observed_at,
                    format!("{} started", process.name),
                    format!("{} (PID {}) appeared in a complete process snapshot.", process.name, process.pid),
                    process.pid,
                    process.started_at_epoch_seconds
                ],
            )?;
        }
    }

    for (pid, started_at, name) in &previous {
        let current_pid = snapshot.processes.iter().find(|process| process.pid == *pid);
        if current_pid.is_none() && initialized {
            tx.execute(
                "INSERT INTO intelligence_events(occurred_at,kind,title,detail,process_pid,process_started_at,severity) VALUES (?1,'process_stopped',?2,?3,?4,?5,'info')",
                params![
                    observed_at,
                    format!("{} stopped", name),
                    format!("{} (PID {}) was absent from a complete Windows process snapshot.", name, pid),
                    pid,
                    started_at
                ],
            )?;
        }
    }

    tx.execute("DELETE FROM active_processes", [])?;
    for process in &snapshot.processes {
        tx.execute(
            "INSERT OR REPLACE INTO active_processes(pid,started_at,name,parent_pid) VALUES (?1,?2,?3,?4)",
            params![
                process.pid,
                process.started_at_epoch_seconds,
                process.name,
                process.parent_pid
            ],
        )?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO collector_state(key,value) VALUES ('process_snapshot_initialized','true')",
        [],
    )?;
    tx.execute(
        "DELETE FROM intelligence_events WHERE id < (SELECT MAX(id) - 2000 FROM intelligence_events)",
        [],
    )?;
    tx.commit()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::{ProcessInfo, ProcessSnapshot};
    use tempfile::tempdir;

    fn process(pid: u32, name: &str) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid: None,
            name: name.into(),
            cpu_usage_percent: Some(0.0),
            memory_bytes: 1024,
            started_at_epoch_seconds: 1000 + pid as u64,
        }
    }

    #[test]
    fn schema_initialization_is_idempotent_and_versioned() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("test.sqlite3");
        drop(initialize(&path).expect("first initialization"));
        drop(initialize(&path).expect("second initialization"));
        let connection = Connection::open(path).expect("open database");
        let version: i64 = connection
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("read migration version");
        assert_eq!(version, 2);
    }

    #[test]
    fn records_threshold_crossings_once_per_transition() {
        let connection = Connection::open_in_memory().expect("database");
        connection.execute_batch(INITIAL_SCHEMA).expect("schema");
        record_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            Some(40.0),
            16000,
            8000,
            Some(50.0),
            20,
        )
        .expect("baseline");
        record_snapshot(
            &connection,
            "2026-12-27T10:00:01Z",
            Some(85.0),
            16000,
            14500,
            Some(91.0),
            20,
        )
        .expect("cross threshold");
        record_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            Some(88.0),
            16000,
            14600,
            Some(92.0),
            20,
        )
        .expect("remain elevated");
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM intelligence_events", [], |row| {
                row.get(0)
            })
            .expect("count events");
        assert_eq!(count, 2);
    }

    #[test]
    fn incomplete_snapshot_never_changes_the_lifecycle_baseline() {
        let connection = Connection::open_in_memory().expect("database");
        connection.execute_batch(INITIAL_SCHEMA).expect("schema");
        let partial = ProcessSnapshot::incomplete(vec![process(10, "shell.exe")], "enumeration raced");
        assert!(!record_process_snapshot(&connection, "2026-12-27T10:00:00Z", &partial)
            .expect("ignore partial snapshot"));
        let active_before: i64 = connection
            .query_row("SELECT COUNT(*) FROM active_processes", [], |row| row.get(0))
            .expect("active count");
        assert_eq!(active_before, 0);

        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(vec![process(10, "shell.exe")]),
        )
        .expect("complete baseline");
        let partial_empty = ProcessSnapshot::incomplete(Vec::new(), "collector interrupted");
        assert!(!record_process_snapshot(&connection, "2026-12-27T10:00:04Z", &partial_empty)
            .expect("ignore interrupted snapshot"));

        let stopped: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stopped count");
        let active_after: i64 = connection
            .query_row("SELECT COUNT(*) FROM active_processes", [], |row| row.get(0))
            .expect("active count");
        assert_eq!(stopped, 0);
        assert_eq!(active_after, 1);
    }

    #[test]
    fn pid_reuse_is_a_single_identity_transition_not_start_plus_stop() {
        let connection = Connection::open_in_memory().expect("database");
        connection.execute_batch(INITIAL_SCHEMA).expect("schema");
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(vec![process(10, "old.exe")]),
        )
        .expect("baseline");

        let mut replacement = process(10, "new.exe");
        replacement.started_at_epoch_seconds += 10;
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(vec![replacement]),
        )
        .expect("PID reuse");

        let reused: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_pid_reused'",
                [],
                |row| row.get(0),
            )
            .expect("reuse count");
        let starts: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_started'",
                [],
                |row| row.get(0),
            )
            .expect("start count");
        let stops: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stop count");
        assert_eq!(reused, 1);
        assert_eq!(starts, 0);
        assert_eq!(stops, 0);
    }

    #[test]
    fn first_process_scan_is_a_baseline_not_a_flood_of_start_events() {
        let connection = Connection::open_in_memory().expect("database");
        connection.execute_batch(INITIAL_SCHEMA).expect("schema");
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(vec![process(10, "shell.exe")]),
        )
        .expect("baseline");
        let initial: i64 = connection
            .query_row("SELECT COUNT(*) FROM intelligence_events", [], |row| {
                row.get(0)
            })
            .expect("initial count");
        assert_eq!(initial, 0);
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(vec![process(10, "shell.exe"), process(11, "editor.exe")]),
        )
        .expect("new process");
        let started: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_started'",
                [],
                |row| row.get(0),
            )
            .expect("start count");
        assert_eq!(started, 1);
    }
}
