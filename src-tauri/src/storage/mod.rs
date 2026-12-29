use crate::domain::diagnostics::WindowsDiagnosticEvent;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Result, Transaction};
use std::{collections::HashMap, path::Path, time::Duration};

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
CREATE TABLE IF NOT EXISTS process_telemetry_samples (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    observed_at TEXT NOT NULL,
    sample_interval_ms INTEGER NOT NULL,
    pid INTEGER NOT NULL,
    process_started_at INTEGER NOT NULL,
    process_name TEXT NOT NULL,
    cpu_usage_percent REAL,
    memory_bytes INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS windows_diagnostic_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel TEXT NOT NULL,
    record_id INTEGER NOT NULL,
    occurred_at TEXT NOT NULL,
    provider TEXT NOT NULL,
    event_id INTEGER NOT NULL,
    kind TEXT NOT NULL,
    severity TEXT NOT NULL,
    summary TEXT NOT NULL,
    detail TEXT NOT NULL,
    UNIQUE(channel, record_id)
);
INSERT OR IGNORE INTO schema_migrations(version) VALUES (1);
INSERT OR IGNORE INTO schema_migrations(version) VALUES (2);
";

pub fn initialize(path: &Path) -> Result<Connection> {
    let mut connection = Connection::open(path)?;
    connection.busy_timeout(Duration::from_secs(3))?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", 1_i64)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.execute_batch(INITIAL_SCHEMA)?;
    apply_migrations(&mut connection)?;
    Ok(connection)
}

pub fn open_existing(path: &Path) -> Result<Connection> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.busy_timeout(Duration::from_secs(3))?;
    connection.pragma_update(None, "synchronous", 1_i64)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(connection)
}

fn apply_migrations(connection: &mut Connection) -> Result<()> {
    let current_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version < 3 {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_intelligence_events_kind_time
             ON intelligence_events(kind, occurred_at DESC);",
        )?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (3)", [])?;
        tx.commit()?;
    }
    let current_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version < 4 {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS process_telemetry_samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                observed_at TEXT NOT NULL,
                sample_interval_ms INTEGER NOT NULL,
                pid INTEGER NOT NULL,
                process_started_at INTEGER NOT NULL,
                process_name TEXT NOT NULL,
                cpu_usage_percent REAL,
                memory_bytes INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_process_samples_time_cpu
                ON process_telemetry_samples(observed_at DESC, cpu_usage_percent DESC);
            CREATE INDEX IF NOT EXISTS idx_process_samples_identity_time
                ON process_telemetry_samples(pid, process_started_at, observed_at DESC);",
        )?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (4)", [])?;
        tx.commit()?;
    }
    let current_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version < 5 {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_windows_diagnostics_time
                ON windows_diagnostic_events(occurred_at DESC);
             CREATE INDEX IF NOT EXISTS idx_windows_diagnostics_kind_time
                ON windows_diagnostic_events(kind, occurred_at DESC);",
        )?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (5)", [])?;
        tx.commit()?;
    }
    let current_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version < 6 {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "ALTER TABLE active_processes ADD COLUMN last_cpu_usage_percent REAL;
             ALTER TABLE active_processes ADD COLUMN memory_bytes INTEGER NOT NULL DEFAULT 0;",
        )?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (6)", [])?;
        tx.commit()?;
    }
    let current_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version < 7 {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "CREATE TABLE windows_diagnostic_events_v7 (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                channel TEXT NOT NULL,
                record_id INTEGER NOT NULL,
                occurred_at TEXT NOT NULL,
                provider TEXT NOT NULL,
                event_id INTEGER NOT NULL,
                kind TEXT NOT NULL,
                severity TEXT NOT NULL,
                summary TEXT NOT NULL,
                detail TEXT NOT NULL,
                UNIQUE(channel, record_id, occurred_at)
            );
            INSERT INTO windows_diagnostic_events_v7(
                id,channel,record_id,occurred_at,provider,event_id,kind,severity,summary,detail
            )
            SELECT id,channel,record_id,occurred_at,provider,event_id,kind,severity,summary,detail
            FROM windows_diagnostic_events;
            DROP TABLE windows_diagnostic_events;
            ALTER TABLE windows_diagnostic_events_v7 RENAME TO windows_diagnostic_events;
            CREATE INDEX idx_windows_diagnostics_time
                ON windows_diagnostic_events(occurred_at DESC);
            CREATE INDEX idx_windows_diagnostics_kind_time
                ON windows_diagnostic_events(kind, occurred_at DESC);",
        )?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (7)", [])?;
        tx.commit()?;
    }
    let current_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version < 8 {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "ALTER TABLE active_processes ADD COLUMN missing_count INTEGER NOT NULL DEFAULT 0;
             DELETE FROM active_processes;
             DELETE FROM collector_state WHERE key='process_snapshot_initialized';",
        )?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (8)", [])?;
        tx.commit()?;
    }
    let current_version: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version < 9 {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "DROP INDEX IF EXISTS idx_process_samples_time_cpu;
             DROP INDEX IF EXISTS idx_process_samples_identity_time;
             ALTER TABLE process_telemetry_samples RENAME TO process_telemetry_samples_v8;
             CREATE TABLE process_telemetry_samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                observed_at TEXT NOT NULL,
                sample_interval_ms INTEGER NOT NULL,
                pid INTEGER NOT NULL,
                process_started_at INTEGER NOT NULL,
                process_name TEXT NOT NULL,
                cpu_usage_percent REAL,
                memory_bytes INTEGER NOT NULL
             );
             INSERT INTO process_telemetry_samples(
                id, observed_at, sample_interval_ms, pid, process_started_at,
                process_name, cpu_usage_percent, memory_bytes
             )
             SELECT id, observed_at, sample_interval_ms, pid, process_started_at,
                    process_name, cpu_usage_percent, memory_bytes
             FROM process_telemetry_samples_v8;
             DROP TABLE process_telemetry_samples_v8;
             CREATE INDEX idx_process_samples_time_cpu
                ON process_telemetry_samples(observed_at DESC, cpu_usage_percent DESC);
             CREATE INDEX idx_process_samples_identity_time
                ON process_telemetry_samples(pid, process_started_at, observed_at DESC);",
        )?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (9)", [])?;
        tx.commit()?;
    }
    Ok(())
}

const CPU_PRESSURE_THRESHOLD_PERCENT: f64 = 80.0;
const CPU_PRESSURE_CONFIRMATION_SAMPLES: u32 = 5;
const MEMORY_PRESSURE_THRESHOLD_PERCENT: f64 = 90.0;
const MEMORY_PRESSURE_CONFIRMATION_SAMPLES: u32 = 3;

pub fn read_collector_cursor(connection: &Connection, key: &str) -> Result<u64> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM collector_state WHERE key=?1",
            [key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0))
}

pub fn record_windows_diagnostics(
    connection: &Connection,
    channel: &str,
    events: &[WindowsDiagnosticEvent],
    cursor: u64,
) -> Result<()> {
    if !matches!(channel, "System" | "Application")
        || events.iter().any(|event| event.channel != channel)
    {
        return Err(rusqlite::Error::InvalidParameterName(
            "Windows diagnostic channel does not match the batch".to_string(),
        ));
    }
    let tx = connection.unchecked_transaction()?;
    for event in events {
        tx.execute(
            "INSERT OR IGNORE INTO windows_diagnostic_events(channel,record_id,occurred_at,provider,event_id,kind,severity,summary,detail) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                event.channel,
                event.record_id,
                event.occurred_at,
                event.provider,
                event.event_id,
                event.kind,
                event.severity,
                event.summary,
                event.detail
            ],
        )?;
    }
    let cursor_key = match channel {
        "System" => "windows_diagnostics_system_cursor",
        "Application" => "windows_diagnostics_application_cursor",
        _ => return Err(rusqlite::Error::InvalidParameterName(channel.to_string())),
    };
    tx.execute(
        "INSERT OR REPLACE INTO collector_state(key,value) VALUES (?1,?2)",
        params![cursor_key, cursor.to_string()],
    )?;
    tx.execute(
        "DELETE FROM windows_diagnostic_events WHERE id < (SELECT MAX(id) - 5000 FROM windows_diagnostic_events)",
        [],
    )?;
    tx.commit()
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
    let tx = connection.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO telemetry_samples(observed_at, schema_version, cpu_usage_percent, memory_total_bytes, memory_used_bytes, memory_usage_percent, process_count) VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6)",
        params![observed_at, cpu, memory_total, memory_used, memory_percent, process_count],
    )?;

    update_pressure_state(
        &tx,
        observed_at,
        cpu,
        &PressureRule {
            resource: "cpu",
            threshold: CPU_PRESSURE_THRESHOLD_PERCENT,
            confirmation_samples: CPU_PRESSURE_CONFIRMATION_SAMPLES,
            event_kind: "cpu_pressure",
            event_title: "Sustained CPU pressure detected",
            event_detail:
                "CPU utilization remained at or above 80% for five consecutive valid samples.",
        },
    )?;
    update_pressure_state(
        &tx,
        observed_at,
        memory_percent,
        &PressureRule {
            resource: "memory",
            threshold: MEMORY_PRESSURE_THRESHOLD_PERCENT,
            confirmation_samples: MEMORY_PRESSURE_CONFIRMATION_SAMPLES,
            event_kind: "memory_pressure",
            event_title: "Sustained memory pressure detected",
            event_detail:
                "Memory utilization remained at or above 90% for three consecutive valid samples.",
        },
    )?;

    tx.execute(
        "DELETE FROM telemetry_samples WHERE id < (SELECT MAX(id) - 86400 FROM telemetry_samples)",
        [],
    )?;
    tx.execute(
        "DELETE FROM intelligence_events WHERE id < (SELECT MAX(id) - 2000 FROM intelligence_events)",
        [],
    )?;
    tx.commit()
}

struct PressureRule<'a> {
    resource: &'a str,
    threshold: f64,
    confirmation_samples: u32,
    event_kind: &'a str,
    event_title: &'a str,
    event_detail: &'a str,
}

fn update_pressure_state(
    tx: &Transaction<'_>,
    observed_at: &str,
    current_value: Option<f64>,
    rule: &PressureRule<'_>,
) -> Result<()> {
    let resource = rule.resource;
    let streak_key = format!("{resource}_pressure_streak");
    let active_key = format!("{resource}_pressure_active");

    let previous_streak: u32 = tx
        .query_row(
            "SELECT value FROM collector_state WHERE key=?1",
            [&streak_key],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let active: bool = tx
        .query_row(
            "SELECT value FROM collector_state WHERE key=?1",
            [&active_key],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .as_deref()
        == Some("true");

    match current_value.filter(|value| value.is_finite()) {
        Some(value) if value >= rule.threshold => {
            let streak = previous_streak.saturating_add(1);
            tx.execute(
                "INSERT OR REPLACE INTO collector_state(key,value) VALUES (?1,?2)",
                params![streak_key, streak.to_string()],
            )?;
            if !active && streak >= rule.confirmation_samples {
                tx.execute(
                    "INSERT INTO intelligence_events(occurred_at,kind,title,detail,severity) VALUES (?1,?2,?3,?4,'warning')",
                    params![observed_at, rule.event_kind, rule.event_title, rule.event_detail],
                )?;
                tx.execute(
                    "INSERT OR REPLACE INTO collector_state(key,value) VALUES (?1,'true')",
                    [&active_key],
                )?;
            }
        }
        Some(_) => {
            tx.execute(
                "INSERT OR REPLACE INTO collector_state(key,value) VALUES (?1,'0')",
                [&streak_key],
            )?;
            if active {
                tx.execute(
                    "INSERT INTO intelligence_events(occurred_at,kind,title,detail,severity) VALUES (?1,?2,?3,?4,'info')",
                    params![
                        observed_at,
                        format!("{}_resolved", rule.event_kind),
                        format!("{resource} pressure returned below threshold"),
                        format!("The {resource} pressure condition is no longer present in the latest valid sample.")
                    ],
                )?;
                tx.execute(
                    "INSERT OR REPLACE INTO collector_state(key,value) VALUES (?1,'false')",
                    [&active_key],
                )?;
            }
        }
        None => {
            // Missing telemetry breaks the confirmation streak but cannot prove recovery.
            tx.execute(
                "INSERT OR REPLACE INTO collector_state(key,value) VALUES (?1,'0')",
                [&streak_key],
            )?;
        }
    }

    Ok(())
}

const LIFECYCLE_HIGH_CPU_PERCENT: f32 = 5.0;
const LIFECYCLE_HIGH_MEMORY_BYTES: u64 = 256 * 1024 * 1024;

fn is_background_process_name(name: &str) -> bool {
    [
        "svchost.exe",
        "searchprotocolhost.exe",
        "searchfilterhost.exe",
        "searchindexer.exe",
        "wudfhost.exe",
        "runtimebroker.exe",
        "backgroundtaskhost.exe",
        "dllhost.exe",
        "conhost.exe",
        "fontdrvhost.exe",
        "taskhostw.exe",
        "sihost.exe",
        "ctfmon.exe",
        "shellexperiencehost.exe",
        "startmenuexperiencehost.exe",
        "textinputhost.exe",
        "wmiprvse.exe",
        "audiodg.exe",
        "spoolsv.exe",
        "services.exe",
        "lsass.exe",
        "smss.exe",
        "wininit.exe",
        "winlogon.exe",
        "csrss.exe",
        "smss.exe",
        "dwm.exe",
        "registry",
        "system",
        "memory compression",
        "memcompression",
        "secure system",
        "system idle process",
    ]
    .iter()
    .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

fn is_browser_process_name(name: &str) -> bool {
    [
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "brave.exe",
        "opera.exe",
        "vivaldi.exe",
    ]
    .iter()
    .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

fn is_lifecycle_event_relevant(
    name: &str,
    parent_pid: Option<u32>,
    cpu_usage_percent: Option<f32>,
    memory_bytes: u64,
    process_names: &HashMap<u32, String>,
) -> bool {
    let is_browser_child = is_browser_process_name(name)
        && parent_pid
            .and_then(|pid| process_names.get(&pid))
            .is_some_and(|parent_name| parent_name.eq_ignore_ascii_case(name));
    let is_background = is_background_process_name(name) || is_browser_child;
    let is_high_impact = cpu_usage_percent
        .is_some_and(|usage| usage.is_finite() && usage >= LIFECYCLE_HIGH_CPU_PERCENT)
        || memory_bytes >= LIFECYCLE_HIGH_MEMORY_BYTES;

    !is_background || is_high_impact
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

    const CONFIRMED_ABSENCE_SAMPLES: i64 = 2;
    let tx = connection.unchecked_transaction()?;
    let lifecycle_safe = snapshot.can_reconcile_lifecycle();

    if lifecycle_safe {
        if let Some(current_boot_time) = snapshot.boot_time_epoch_seconds {
            let previous_boot_time: Option<String> = tx
                .query_row(
                    "SELECT value FROM collector_state WHERE key='process_boot_time_epoch_seconds'",
                    [],
                    |row| row.get(0),
                )
                .optional()?;
            let boot_changed = previous_boot_time
                .and_then(|value| value.parse::<u64>().ok())
                .is_some_and(|previous| previous.abs_diff(current_boot_time) > 30);

            if boot_changed {
                tx.execute("DELETE FROM active_processes", [])?;
                tx.execute(
                    "DELETE FROM collector_state WHERE key='process_snapshot_initialized'",
                    [],
                )?;
                tx.execute(
                    "INSERT INTO intelligence_events(occurred_at,kind,title,detail,severity)
                     VALUES (?1,'system_boot_detected','Windows restarted','The Windows boot time changed. ORIN started a fresh process baseline instead of reporting every process from the previous boot as an individual stop or start.','info')",
                    [observed_at],
                )?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO collector_state(key,value) VALUES ('process_boot_time_epoch_seconds',?1)",
                [current_boot_time.to_string()],
            )?;
        }

        let initialized: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM collector_state WHERE key='process_snapshot_initialized')",
            [],
            |row| row.get(0),
        )?;
        let mut statement = tx.prepare(
            "SELECT pid, started_at, name, parent_pid, last_cpu_usage_percent, memory_bytes, missing_count
             FROM active_processes",
        )?;
        let previous = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, u32>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<u32>>(3)?,
                    row.get::<_, Option<f32>>(4)?,
                    row.get::<_, u64>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })?
            .collect::<Result<Vec<_>>>()?;
        drop(statement);

        let previous_names = previous
            .iter()
            .map(|(pid, _, name, _, _, _, _)| (*pid, name.clone()))
            .collect::<HashMap<_, _>>();
        let current_names = snapshot
            .processes
            .iter()
            .map(|process| (process.pid, process.name.clone()))
            .collect::<HashMap<_, _>>();
        let current_by_pid = snapshot
            .processes
            .iter()
            .map(|process| (process.pid, process))
            .collect::<HashMap<_, _>>();

        for process in snapshot
            .processes
            .iter()
            .filter(|process| process.has_stable_identity())
        {
            let same_identity = previous.iter().any(|(pid, started_at, _, _, _, _, _)| {
                *pid == process.pid && *started_at == process.started_at_epoch_seconds
            });
            if same_identity || !initialized {
                continue;
            }

            if let Some((_, old_started_at, old_name, old_parent_pid, old_cpu, old_memory, _)) =
                previous
                    .iter()
                    .find(|(pid, _, _, _, _, _, _)| *pid == process.pid)
            {
                let old_is_relevant = is_lifecycle_event_relevant(
                    old_name,
                    *old_parent_pid,
                    *old_cpu,
                    *old_memory,
                    &previous_names,
                );
                let new_is_relevant = is_lifecycle_event_relevant(
                    &process.name,
                    process.parent_pid,
                    process.cpu_usage_percent,
                    process.memory_bytes,
                    &current_names,
                );
                if old_is_relevant || new_is_relevant {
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
                }
            } else if is_lifecycle_event_relevant(
                &process.name,
                process.parent_pid,
                process.cpu_usage_percent,
                process.memory_bytes,
                &current_names,
            ) {
                tx.execute(
                    "INSERT INTO intelligence_events(occurred_at,kind,title,detail,process_pid,process_started_at,severity) VALUES (?1,'process_started',?2,?3,?4,?5,'info')",
                    params![
                        observed_at,
                        format!("{} started", process.name),
                        format!("{} (PID {}) appeared in a complete Windows process snapshot.", process.name, process.pid),
                        process.pid,
                        process.started_at_epoch_seconds
                    ],
                )?;
            }
        }

        // A single missing sample is not enough to call a process stopped. Windows process
        // enumeration and detail collection are separate operations and can race with exits.
        let mut retained_previous = Vec::new();
        for (pid, started_at, name, parent_pid, cpu_usage_percent, memory_bytes, missing_count) in
            &previous
        {
            match current_by_pid.get(pid) {
                Some(current) if !current.has_stable_identity() => {
                    // Preserve the last known identity while Windows temporarily withholds
                    // creation time. This prevents a false stop/start when access is denied.
                    retained_previous.push((
                        *pid,
                        *started_at,
                        name.clone(),
                        *parent_pid,
                        *cpu_usage_percent,
                        *memory_bytes,
                        0_i64,
                    ));
                }
                Some(_) => {
                    // A stable current identity is inserted below. A different start time
                    // represents PID reuse and must replace the old row.
                }
                None => {
                    let next_missing_count = missing_count.saturating_add(1);
                    if next_missing_count < CONFIRMED_ABSENCE_SAMPLES {
                        retained_previous.push((
                            *pid,
                            *started_at,
                            name.clone(),
                            *parent_pid,
                            *cpu_usage_percent,
                            *memory_bytes,
                            next_missing_count,
                        ));
                    } else if initialized
                        && is_lifecycle_event_relevant(
                            name,
                            *parent_pid,
                            *cpu_usage_percent,
                            *memory_bytes,
                            &previous_names,
                        )
                    {
                        tx.execute(
                            "INSERT INTO intelligence_events(occurred_at,kind,title,detail,process_pid,process_started_at,severity) VALUES (?1,'process_stopped',?2,?3,?4,?5,'info')",
                            params![
                                observed_at,
                                format!("{} stopped", name),
                                format!("{} (PID {}) was absent from {CONFIRMED_ABSENCE_SAMPLES} consecutive complete Windows process snapshots.", name, pid),
                                pid,
                                started_at
                            ],
                        )?;
                    }
                }
            }
        }

        tx.execute("DELETE FROM active_processes", [])?;
        for process in snapshot
            .processes
            .iter()
            .filter(|process| process.has_stable_identity())
        {
            tx.execute(
                "INSERT OR REPLACE INTO active_processes(pid,started_at,name,parent_pid,last_cpu_usage_percent,memory_bytes,missing_count) VALUES (?1,?2,?3,?4,?5,?6,0)",
                params![
                    process.pid,
                    process.started_at_epoch_seconds,
                    process.name,
                    process.parent_pid,
                    process.cpu_usage_percent,
                    process.memory_bytes
                ],
            )?;
        }
        for (pid, started_at, name, parent_pid, cpu_usage_percent, memory_bytes, missing_count) in
            retained_previous
        {
            tx.execute(
                "INSERT OR REPLACE INTO active_processes(pid,started_at,name,parent_pid,last_cpu_usage_percent,memory_bytes,missing_count) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![pid, started_at, name, parent_pid, cpu_usage_percent, memory_bytes, missing_count],
            )?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO collector_state(key,value) VALUES ('process_snapshot_initialized','true')",
            [],
        )?;
    }

    // Keep a bounded union of CPU-heavy and memory-heavy processes. A process
    // selected for memory use can legitimately have no valid CPU reading.
    if let Some(sample_interval_ms) = snapshot.sample_interval_ms {
        for process in crate::domain::process::telemetry_candidates(&snapshot.processes) {
            tx.execute(
                "INSERT INTO process_telemetry_samples(observed_at,sample_interval_ms,pid,process_started_at,process_name,cpu_usage_percent,memory_bytes) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    observed_at,
                    sample_interval_ms,
                    process.pid,
                    process.started_at_epoch_seconds,
                    process.name,
                    process.cpu_usage_percent,
                    process.memory_bytes
                ],
            )?;
        }
    }

    tx.execute(
        "DELETE FROM process_telemetry_samples WHERE id < (SELECT MAX(id) - 20000 FROM process_telemetry_samples)",
        [],
    )?;
    tx.execute(
        "DELETE FROM intelligence_events WHERE id < (SELECT MAX(id) - 2000 FROM intelligence_events)",
        [],
    )?;
    tx.commit()?;
    Ok(lifecycle_safe)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::{ProcessInfo, ProcessSnapshot};
    use tempfile::tempdir;

    fn test_connection() -> Connection {
        let mut connection = Connection::open_in_memory().expect("database");
        connection.execute_batch(INITIAL_SCHEMA).expect("schema");
        apply_migrations(&mut connection).expect("apply test migrations");
        connection
    }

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
    fn diagnostics_connection_can_read_and_write_alongside_primary_connection() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("shared.sqlite3");
        let primary = initialize(&path).expect("initialize primary connection");
        let diagnostics = open_existing(&path).expect("open diagnostics connection");

        record_snapshot(
            &primary,
            "2026-12-27T10:00:00Z",
            Some(42.0),
            16_000,
            8_000,
            Some(50.0),
            24,
        )
        .expect("write from primary connection");
        let count: i64 = diagnostics
            .query_row("SELECT COUNT(*) FROM telemetry_samples", [], |row| {
                row.get(0)
            })
            .expect("read from diagnostics connection");
        assert_eq!(count, 1);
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
        assert_eq!(version, 9);
    }

    #[test]
    fn migration_nine_preserves_existing_samples_and_allows_missing_cpu() {
        let mut connection = Connection::open_in_memory().expect("database");
        connection
            .execute_batch(
                "CREATE TABLE schema_migrations (
                    version INTEGER PRIMARY KEY NOT NULL,
                    applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                 );
                 INSERT INTO schema_migrations(version)
                 SELECT value FROM (SELECT 1 AS value UNION ALL SELECT 2 UNION ALL SELECT 3
                    UNION ALL SELECT 4 UNION ALL SELECT 5 UNION ALL SELECT 6
                    UNION ALL SELECT 7 UNION ALL SELECT 8);
                 CREATE TABLE process_telemetry_samples (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    observed_at TEXT NOT NULL,
                    sample_interval_ms INTEGER NOT NULL,
                    pid INTEGER NOT NULL,
                    process_started_at INTEGER NOT NULL,
                    process_name TEXT NOT NULL,
                    cpu_usage_percent REAL NOT NULL,
                    memory_bytes INTEGER NOT NULL
                 );
                 CREATE INDEX idx_process_samples_time_cpu
                    ON process_telemetry_samples(observed_at DESC, cpu_usage_percent DESC);
                 CREATE INDEX idx_process_samples_identity_time
                    ON process_telemetry_samples(pid, process_started_at, observed_at DESC);
                 INSERT INTO process_telemetry_samples(
                    id, observed_at, sample_interval_ms, pid, process_started_at,
                    process_name, cpu_usage_percent, memory_bytes
                 ) VALUES (42, '2026-12-28T10:00:00Z', 2000, 77, 1077,
                           'legacy-worker.exe', 23.5, 320000000);",
            )
            .expect("create version 8 database");

        apply_migrations(&mut connection).expect("apply migration 9");

        let (cpu, memory): (f64, u64) = connection
            .query_row(
                "SELECT cpu_usage_percent, memory_bytes
                 FROM process_telemetry_samples WHERE id=42",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("read preserved legacy sample");
        assert_eq!(cpu, 23.5);
        assert_eq!(memory, 320_000_000);

        connection
            .execute(
                "INSERT INTO process_telemetry_samples(
                    observed_at, sample_interval_ms, pid, process_started_at,
                    process_name, cpu_usage_percent, memory_bytes
                 ) VALUES ('2026-12-28T10:00:02Z', 2000, 78, 1078,
                           'memory-only.exe', NULL, 64000000)",
                [],
            )
            .expect("store sample with unavailable CPU");

        let missing_cpu: Option<f64> = connection
            .query_row(
                "SELECT cpu_usage_percent FROM process_telemetry_samples WHERE pid=78",
                [],
                |row| row.get(0),
            )
            .expect("read sample with unavailable CPU");
        assert_eq!(missing_cpu, None);
    }

    #[test]
    fn stores_memory_samples_without_fabricating_cpu_values() {
        let connection = test_connection();
        let mut memory_heavy = process(77, "memory-worker.exe");
        memory_heavy.cpu_usage_percent = None;
        memory_heavy.memory_bytes = 320 * 1024 * 1024;
        let snapshot = ProcessSnapshot::complete(vec![memory_heavy])
            .with_sampling("2026-12-29T10:00:00Z".into(), Some(2_000));

        assert!(
            record_process_snapshot(&connection, &snapshot.observed_at, &snapshot)
                .expect("record memory-focused process sample")
        );

        let (cpu, memory): (Option<f64>, u64) = connection
            .query_row(
                "SELECT cpu_usage_percent, memory_bytes FROM process_telemetry_samples WHERE pid=77",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("read memory-focused process sample");
        assert_eq!(cpu, None);
        assert_eq!(memory, 320 * 1024 * 1024);
    }

    #[test]
    fn records_pressure_only_after_sustained_samples_and_once_per_episode() {
        let connection = test_connection();
        for index in 0..4 {
            record_snapshot(
                &connection,
                &format!("2026-12-27T10:00:{:02}Z", index),
                Some(85.0),
                16000,
                14500,
                Some(91.0),
                20,
            )
            .expect("elevated sample");
        }
        let cpu_before_confirmation: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='cpu_pressure'",
                [],
                |row| row.get(0),
            )
            .expect("CPU pressure count");
        let memory_after_confirmation: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='memory_pressure'",
                [],
                |row| row.get(0),
            )
            .expect("memory pressure count");
        assert_eq!(cpu_before_confirmation, 0);
        assert_eq!(memory_after_confirmation, 1);

        record_snapshot(
            &connection,
            "2026-12-27T10:00:05Z",
            Some(85.0),
            16000,
            14500,
            Some(91.0),
            20,
        )
        .expect("CPU confirmation");
        record_snapshot(
            &connection,
            "2026-12-27T10:00:06Z",
            Some(88.0),
            16000,
            14600,
            Some(92.0),
            20,
        )
        .expect("continued pressure");
        let cpu_events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='cpu_pressure'",
                [],
                |row| row.get(0),
            )
            .expect("CPU pressure count");
        let memory_events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='memory_pressure'",
                [],
                |row| row.get(0),
            )
            .expect("memory pressure count");
        assert_eq!(cpu_events, 1);
        assert_eq!(memory_events, 1);

        record_snapshot(
            &connection,
            "2026-12-27T10:00:07Z",
            Some(35.0),
            16000,
            7000,
            Some(44.0),
            20,
        )
        .expect("pressure resolved");
        let resolved: i64 = connection
            .query_row("SELECT COUNT(*) FROM intelligence_events WHERE kind IN ('cpu_pressure_resolved','memory_pressure_resolved')", [], |row| row.get(0))
            .expect("resolved events");
        assert_eq!(resolved, 2);
    }

    #[test]
    fn unavailable_telemetry_does_not_claim_pressure_recovery() {
        let connection = test_connection();
        for index in 0..3 {
            record_snapshot(
                &connection,
                &format!("2026-12-27T10:00:{:02}Z", index),
                Some(40.0),
                16000,
                15000,
                Some(92.0),
                20,
            )
            .expect("pressure sample");
        }
        record_snapshot(
            &connection,
            "2026-12-27T10:00:04Z",
            None,
            16000,
            15000,
            None,
            20,
        )
        .expect("missing sample");
        let resolved: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='memory_pressure_resolved'",
                [],
                |row| row.get(0),
            )
            .expect("resolved events");
        assert_eq!(resolved, 0);

        record_snapshot(
            &connection,
            "2026-12-27T10:00:05Z",
            Some(40.0),
            16000,
            7000,
            Some(44.0),
            20,
        )
        .expect("valid recovery sample");
        let resolved: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='memory_pressure_resolved'",
                [],
                |row| row.get(0),
            )
            .expect("resolved events");
        assert_eq!(resolved, 1);
    }

    #[test]
    fn stores_only_valid_process_cpu_evidence_with_a_measured_interval() {
        let connection = test_connection();
        let mut active = process(10, "renderer.exe");
        active.cpu_usage_percent = Some(12.5);
        let mut unavailable = process(11, "unknown.exe");
        unavailable.cpu_usage_percent = None;
        let snapshot = ProcessSnapshot::complete(vec![active, unavailable])
            .with_sampling("2026-12-27T10:00:02Z".into(), Some(2000));
        record_process_snapshot(&connection, &snapshot.observed_at, &snapshot)
            .expect("record process sample");

        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM process_telemetry_samples",
                [],
                |row| row.get(0),
            )
            .expect("sample count");
        let interval: i64 = connection
            .query_row(
                "SELECT sample_interval_ms FROM process_telemetry_samples LIMIT 1",
                [],
                |row| row.get(0),
            )
            .expect("sample interval");
        assert_eq!(count, 1);
        assert_eq!(interval, 2000);
    }

    #[test]
    fn first_or_invalid_process_cpu_samples_are_not_stored_as_evidence() {
        let connection = test_connection();
        let mut process = process(10, "renderer.exe");
        process.cpu_usage_percent = Some(88.0);
        let first_sample = ProcessSnapshot::complete(vec![process.clone()]);
        record_process_snapshot(&connection, "2026-12-27T10:00:00Z", &first_sample)
            .expect("record first sample without interval");

        let mut invalid = process;
        invalid.pid = 11;
        invalid.cpu_usage_percent = Some(f32::INFINITY);
        let invalid_sample = ProcessSnapshot::complete(vec![invalid])
            .with_sampling("2026-12-27T10:00:02Z".into(), Some(2_000));
        record_process_snapshot(&connection, &invalid_sample.observed_at, &invalid_sample)
            .expect("record invalid CPU sample");

        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM process_telemetry_samples",
                [],
                |row| row.get(0),
            )
            .expect("sample count");
        assert_eq!(count, 0);
    }

    #[test]
    fn low_signal_background_churn_is_filtered_without_losing_the_baseline() {
        let connection = test_connection();
        let explorer = process(1, "explorer.exe");
        let mut browser = process(10, "chrome.exe");
        browser.parent_pid = Some(1);
        let mut browser_child = process(11, "chrome.exe");
        browser_child.parent_pid = Some(10);
        let background = vec![
            process(12, "svchost.exe"),
            process(13, "SearchProtocolHost.exe"),
            process(14, "WUDFHost.exe"),
        ];
        let mut initial = vec![explorer.clone(), browser.clone(), browser_child];
        initial.extend(background);
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(initial),
        )
        .expect("baseline");

        let mut game = process(20, "game.exe");
        game.parent_pid = Some(1);
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(vec![explorer.clone(), browser.clone(), game.clone()]),
        )
        .expect("reconcile changed process set");
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:04Z",
            &ProcessSnapshot::complete(vec![explorer, browser, game]),
        )
        .expect("confirm background process exits");

        let starts: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_started'",
                [],
                |row| row.get(0),
            )
            .expect("start event count");
        let stops: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stop event count");
        let active: i64 = connection
            .query_row("SELECT COUNT(*) FROM active_processes", [], |row| {
                row.get(0)
            })
            .expect("active process count");
        assert_eq!(starts, 1);
        assert_eq!(stops, 0);
        assert_eq!(active, 3);
    }

    #[test]
    fn unknown_process_identity_does_not_block_other_lifecycle_events() {
        let connection = test_connection();
        let app = process(10, "editor.exe");
        let mut protected_unknown = process(11, "unknown.exe");
        protected_unknown.started_at_epoch_seconds = 0;
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(vec![app.clone(), protected_unknown.clone()]),
        )
        .expect("baseline with one untrackable process");

        let mut app_without_start_time = app;
        app_without_start_time.started_at_epoch_seconds = 0;
        let new_app = process(12, "game.exe");
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(vec![app_without_start_time, protected_unknown, new_app]),
        )
        .expect("reconcile trackable processes");

        let starts: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_started'",
                [],
                |row| row.get(0),
            )
            .expect("start event count");
        let stops: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stop event count");
        let tracked: i64 = connection
            .query_row("SELECT COUNT(*) FROM active_processes", [], |row| {
                row.get(0)
            })
            .expect("tracked process count");
        assert_eq!(starts, 1);
        assert_eq!(stops, 0);
        // The previously tracked editor is retained while its creation time is unavailable,
        // and the newly observed game is tracked. The unknown protected process is not added.
        assert_eq!(tracked, 2);
        let unknown_pid_tracked: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM active_processes WHERE pid=11)",
                [],
                |row| row.get(0),
            )
            .expect("unknown process tracking state");
        assert!(!unknown_pid_tracked);
    }

    #[test]
    fn high_impact_background_processes_are_not_silently_filtered() {
        let connection = test_connection();
        let mut service_host = process(12, "svchost.exe");
        service_host.cpu_usage_percent = Some(35.0);
        service_host.memory_bytes = 300 * 1024 * 1024;
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(vec![service_host]),
        )
        .expect("baseline");

        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(Vec::new()),
        )
        .expect("first missing snapshot");
        let before_confirmation: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped' AND title='svchost.exe stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stop count before confirmation");
        assert_eq!(before_confirmation, 0);

        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:04Z",
            &ProcessSnapshot::complete(Vec::new()),
        )
        .expect("confirm service host exit");

        let stopped: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped' AND title='svchost.exe stopped'",
                [],
                |row| row.get(0),
            )
            .expect("important service stop count");
        assert_eq!(stopped, 1);
    }

    #[test]
    fn restarting_orin_on_the_same_windows_boot_preserves_the_process_baseline() {
        let connection = test_connection();
        let running = vec![process(10, "shell.exe"), process(11, "browser.exe")];
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(running.clone()).with_boot_time(Some(1_800_000_000)),
        )
        .expect("initial ORIN session baseline");

        // A second collector instance represents ORIN being closed and reopened while
        // Windows itself stays up. The persisted baseline must not create lifecycle noise.
        record_process_snapshot(
            &connection,
            "2026-12-27T10:05:00Z",
            &ProcessSnapshot::complete(running).with_boot_time(Some(1_800_000_000)),
        )
        .expect("reopened ORIN session");

        let lifecycle_events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind IN ('process_started','process_stopped','process_pid_reused','system_boot_detected')",
                [],
                |row| row.get(0),
            )
            .expect("lifecycle event count");
        assert_eq!(lifecycle_events, 0);
    }

    #[test]
    fn a_new_windows_boot_resets_process_baseline_without_a_lifecycle_flood() {
        let connection = test_connection();
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(vec![process(10, "old-shell.exe")])
                .with_boot_time(Some(1_800_000_000)),
        )
        .expect("first boot baseline");

        record_process_snapshot(
            &connection,
            "2026-12-27T11:00:00Z",
            &ProcessSnapshot::complete(vec![process(20, "new-shell.exe")])
                .with_boot_time(Some(1_800_003_600)),
        )
        .expect("new boot baseline");

        let lifecycle_events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind IN ('process_started','process_stopped','process_pid_reused')",
                [],
                |row| row.get(0),
            )
            .expect("process lifecycle event count");
        let reboot_events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='system_boot_detected'",
                [],
                |row| row.get(0),
            )
            .expect("boot event count");
        let active_pid: u32 = connection
            .query_row("SELECT pid FROM active_processes", [], |row| row.get(0))
            .expect("new active process baseline");

        assert_eq!(lifecycle_events, 0);
        assert_eq!(reboot_events, 1);
        assert_eq!(active_pid, 20);
    }

    #[test]
    fn a_single_missing_snapshot_does_not_emit_a_stop_or_drop_the_baseline() {
        let connection = test_connection();
        let original = process(55, "editor.exe");
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(vec![original.clone()]),
        )
        .expect("baseline");

        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(Vec::new()),
        )
        .expect("transiently missing process");

        let stopped: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stop count");
        let missing_count: i64 = connection
            .query_row(
                "SELECT missing_count FROM active_processes WHERE pid=55",
                [],
                |row| row.get(0),
            )
            .expect("retained process baseline");
        assert_eq!(stopped, 0);
        assert_eq!(missing_count, 1);

        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:04Z",
            &ProcessSnapshot::complete(vec![original]),
        )
        .expect("process returns");

        let stopped_after_return: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stop count after return");
        assert_eq!(stopped_after_return, 0);
    }

    #[test]
    fn unknown_creation_time_preserves_the_last_known_process_identity() {
        let connection = test_connection();
        let original = process(56, "editor.exe");
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:00Z",
            &ProcessSnapshot::complete(vec![original.clone()]),
        )
        .expect("baseline");

        let mut unknown = original.clone();
        unknown.started_at_epoch_seconds = 0;
        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(vec![unknown]),
        )
        .expect("creation time temporarily unavailable");

        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:04Z",
            &ProcessSnapshot::complete(vec![original]),
        )
        .expect("creation time available again");

        let lifecycle_events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind IN ('process_started','process_stopped','process_pid_reused')",
                [],
                |row| row.get(0),
            )
            .expect("lifecycle event count");
        assert_eq!(lifecycle_events, 0);
    }

    #[test]
    fn incomplete_snapshot_never_changes_the_lifecycle_baseline() {
        let connection = test_connection();
        let partial =
            ProcessSnapshot::incomplete(vec![process(10, "shell.exe")], "enumeration raced");
        assert!(
            !record_process_snapshot(&connection, "2026-12-27T10:00:00Z", &partial)
                .expect("ignore partial snapshot")
        );
        let active_before: i64 = connection
            .query_row("SELECT COUNT(*) FROM active_processes", [], |row| {
                row.get(0)
            })
            .expect("active count");
        assert_eq!(active_before, 0);

        record_process_snapshot(
            &connection,
            "2026-12-27T10:00:02Z",
            &ProcessSnapshot::complete(vec![process(10, "shell.exe")]),
        )
        .expect("complete baseline");
        let partial_empty = ProcessSnapshot::incomplete(Vec::new(), "collector interrupted");
        assert!(
            !record_process_snapshot(&connection, "2026-12-27T10:00:04Z", &partial_empty)
                .expect("ignore interrupted snapshot")
        );

        let stopped: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM intelligence_events WHERE kind='process_stopped'",
                [],
                |row| row.get(0),
            )
            .expect("stopped count");
        let active_after: i64 = connection
            .query_row("SELECT COUNT(*) FROM active_processes", [], |row| {
                row.get(0)
            })
            .expect("active count");
        assert_eq!(stopped, 0);
        assert_eq!(active_after, 1);
    }

    #[test]
    fn pid_reuse_is_a_single_identity_transition_not_start_plus_stop() {
        let connection = test_connection();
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
        let connection = test_connection();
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
    #[test]
    fn windows_event_record_ids_are_scoped_to_their_channel() {
        let connection = test_connection();

        let system_event = WindowsDiagnosticEvent {
            channel: "System".into(),
            record_id: 77,
            occurred_at: "2026-12-27T10:00:00Z".into(),
            provider: "Display".into(),
            event_id: 4101,
            kind: "display_driver_recovery".into(),
            severity: "warning".into(),
            summary: "Display driver recovery".into(),
            detail: "System channel event".into(),
        };
        let application_event = WindowsDiagnosticEvent {
            channel: "Application".into(),
            record_id: 77,
            occurred_at: "2026-12-27T10:00:01Z".into(),
            provider: "Application Error".into(),
            event_id: 1000,
            kind: "application_crash".into(),
            severity: "warning".into(),
            summary: "Application crash".into(),
            detail: "Application channel event".into(),
        };

        record_windows_diagnostics(&connection, "System", &[system_event], 101)
            .expect("store System event");
        record_windows_diagnostics(&connection, "Application", &[application_event], 202)
            .expect("store Application event");

        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM windows_diagnostic_events",
                [],
                |row| row.get(0),
            )
            .expect("diagnostic count");
        assert_eq!(count, 2);
        assert_eq!(
            read_collector_cursor(&connection, "windows_diagnostics_system_cursor")
                .expect("System cursor"),
            101
        );
        assert_eq!(
            read_collector_cursor(&connection, "windows_diagnostics_application_cursor")
                .expect("Application cursor"),
            202
        );
    }

    #[test]
    fn event_record_ids_can_repeat_after_a_channel_log_reset() {
        let connection = test_connection();
        let first = WindowsDiagnosticEvent {
            channel: "System".into(),
            record_id: 42,
            occurred_at: "2026-12-27T10:00:00Z".into(),
            provider: "Display".into(),
            event_id: 4101,
            kind: "display_driver_recovery".into(),
            severity: "warning".into(),
            summary: "First log generation".into(),
            detail: "Before reset".into(),
        };
        let second = WindowsDiagnosticEvent {
            channel: "System".into(),
            record_id: 42,
            occurred_at: "2026-12-28T10:00:00Z".into(),
            provider: "Display".into(),
            event_id: 4101,
            kind: "display_driver_recovery".into(),
            severity: "warning".into(),
            summary: "Second log generation".into(),
            detail: "After reset".into(),
        };

        record_windows_diagnostics(&connection, "System", &[first], 42)
            .expect("store event before reset");
        record_windows_diagnostics(&connection, "System", &[second], 1)
            .expect("store reused record ID after reset");

        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM windows_diagnostic_events WHERE channel='System' AND record_id=42",
                [],
                |row| row.get(0),
            )
            .expect("reused record ID count");
        assert_eq!(count, 2);
        assert_eq!(
            read_collector_cursor(&connection, "windows_diagnostics_system_cursor")
                .expect("reset System cursor"),
            1
        );
    }

    #[test]
    fn mismatched_event_channel_is_rejected_without_advancing_a_cursor() {
        let connection = test_connection();
        let event = WindowsDiagnosticEvent {
            channel: "Application".into(),
            record_id: 1,
            occurred_at: "2026-12-27T10:00:00Z".into(),
            provider: "Application Error".into(),
            event_id: 1000,
            kind: "application_crash".into(),
            severity: "warning".into(),
            summary: "Application crash".into(),
            detail: "Application channel event".into(),
        };

        assert!(record_windows_diagnostics(&connection, "System", &[event], 99).is_err());
        assert_eq!(
            read_collector_cursor(&connection, "windows_diagnostics_system_cursor")
                .expect("System cursor"),
            0
        );
    }

    #[test]
    fn unknown_diagnostics_channel_is_rejected_without_persisting_events() {
        let connection = test_connection();
        let event = WindowsDiagnosticEvent {
            channel: "Security".into(),
            record_id: 1,
            occurred_at: "2026-12-27T10:00:00Z".into(),
            provider: "Unknown".into(),
            event_id: 1,
            kind: "unknown".into(),
            severity: "info".into(),
            summary: "Unknown".into(),
            detail: "Unknown".into(),
        };

        assert!(record_windows_diagnostics(&connection, "Security", &[event], 1).is_err());
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM windows_diagnostic_events",
                [],
                |row| row.get(0),
            )
            .expect("diagnostic count");
        assert_eq!(count, 0);
    }
}
