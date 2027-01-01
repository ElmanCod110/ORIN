use crate::{
    domain::{metrics::SystemSnapshot, process::ProcessSnapshot},
    platform::windows,
    AppState,
};
use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct DashboardData {
    pub snapshot: SystemSnapshot,
}

#[derive(Debug, Serialize)]
pub struct SystemDetails {
    pub collected_at: String,
    pub os: OsDetails,
    pub cpu: CpuDetails,
    pub memory: MemoryDetails,
    pub disks: Vec<DiskDetails>,
    pub networks: Vec<NetworkDetails>,
    pub sensors: Vec<SensorDetails>,
    pub wmi: WmiHardwareDetails,
}

#[derive(Debug, Serialize)]
pub struct OsDetails {
    pub name: String,
    pub version: String,
    pub kernel: String,
    pub host_name: String,
    pub architecture: String,
}

#[derive(Debug, Serialize)]
pub struct CpuDetails {
    pub brand: String,
    pub vendor_id: String,
    pub logical_processors: usize,
    pub physical_cores: Option<usize>,
    pub frequency_mhz: u64,
    pub usage_percent: Option<f64>,
    pub cores: Vec<CpuCoreDetails>,
}

#[derive(Debug, Serialize)]
pub struct CpuCoreDetails {
    pub name: String,
    pub brand: String,
    pub vendor_id: String,
    pub frequency_mhz: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Serialize)]
pub struct MemoryDetails {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct DiskDetails {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub removable: bool,
}

#[derive(Debug, Serialize)]
pub struct NetworkDetails {
    pub name: String,
    pub received_bytes: u64,
    pub transmitted_bytes: u64,
    pub total_received_bytes: u64,
    pub total_transmitted_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct SensorDetails {
    pub label: String,
    pub temperature_celsius: Option<f32>,
    pub max_temperature_celsius: Option<f32>,
}

#[derive(Debug, Default, Serialize)]
pub struct WmiHardwareDetails {
    pub status: String,
    pub computer: Option<ComputerDetails>,
    pub motherboard: Option<MotherboardDetails>,
    pub bios: Option<BiosDetails>,
    pub processors: Vec<ProcessorPackageDetails>,
    pub graphics: Vec<GraphicsDetails>,
    pub memory_modules: Vec<MemoryModuleDetails>,
    pub disk_devices: Vec<PhysicalDiskDetails>,
}

#[derive(Debug, Serialize)]
pub struct ComputerDetails {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub system_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MotherboardDetails {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BiosDetails {
    pub manufacturer: Option<String>,
    pub version: Option<String>,
    pub release_date: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProcessorPackageDetails {
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub socket: Option<String>,
    pub cores: Option<u32>,
    pub logical_processors: Option<u32>,
    pub max_clock_mhz: Option<u32>,
    pub current_clock_mhz: Option<u32>,
    pub l2_cache_kb: Option<u32>,
    pub l3_cache_kb: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct GraphicsDetails {
    pub name: Option<String>,
    pub video_processor: Option<String>,
    pub driver_version: Option<String>,
    pub adapter_memory_bytes: Option<u64>,
    pub resolution: Option<String>,
    pub refresh_rate_hz: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct PhysicalDiskDetails {
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub interface_type: Option<String>,
    pub media_type: Option<String>,
    pub firmware_revision: Option<String>,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct MemoryModuleDetails {
    pub capacity_bytes: Option<u64>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub device_locator: Option<String>,
    pub bank_label: Option<String>,
    pub speed_mhz: Option<u32>,
    pub configured_speed_mhz: Option<u32>,
    pub form_factor: Option<u16>,
}

#[tauri::command]
pub fn get_dashboard_data(state: State<'_, AppState>) -> Result<DashboardData, String> {
    let mut system = windows::lock_system(&state)?;
    let mut cpu_tracker = state
        .cpu
        .lock()
        .map_err(|_| "CPU collector is unavailable".to_string())?;
    let snapshot = windows::collect_snapshot(&mut system, &mut cpu_tracker);
    let database = state
        .database
        .lock()
        .map_err(|_| "Intelligence database is unavailable".to_string())?;
    crate::storage::record_snapshot(
        &database,
        &snapshot.observed_at,
        snapshot.cpu_usage_percent.value,
        snapshot.memory_total_bytes,
        snapshot.memory_used_bytes,
        snapshot.memory_usage_percent.value,
        snapshot.process_count as u64,
    )
    .map_err(|error| format!("Unable to store system event: {error}"))?;
    Ok(DashboardData { snapshot })
}

#[tauri::command]
pub fn get_process_list(state: State<'_, AppState>) -> Result<ProcessSnapshot, String> {
    let mut system = windows::lock_system(&state)?;
    let mut sampling = state
        .process_sampling
        .lock()
        .map_err(|_| "Process sampling state is unavailable".to_string())?;
    let snapshot = windows::collect_all_processes(&mut system, &mut sampling);
    drop(system);
    let database = state
        .database
        .lock()
        .map_err(|_| "Intelligence database is unavailable".to_string())?;
    crate::storage::record_process_snapshot(&database, &snapshot.observed_at, &snapshot)
        .map_err(|error| format!("Unable to record process activity: {error}"))?;
    Ok(snapshot)
}

#[tauri::command]
pub fn get_system_details(state: State<'_, AppState>) -> Result<SystemDetails, String> {
    let mut system = windows::lock_system(&state)?;
    let mut cpu_tracker = state
        .cpu
        .lock()
        .map_err(|_| "CPU collector is unavailable".to_string())?;
    Ok(windows::collect_system_details(
        &mut system,
        &mut cpu_tracker,
    ))
}

#[derive(Debug, Serialize)]
pub struct IntelligenceEvent {
    pub id: i64,
    pub occurred_at: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub process_pid: Option<u32>,
    pub severity: String,
}

#[derive(Debug, Serialize)]
pub struct CorrelationInsight {
    pub id: String,
    pub occurred_at: String,
    pub title: String,
    pub explanation: String,
    pub confidence: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct IntelligenceFeed {
    pub diagnostics_status: String,
    pub events: Vec<IntelligenceEvent>,
    pub correlations: Vec<CorrelationInsight>,
    pub process_intelligence: ProcessIntelligence,
}

#[derive(Debug, Serialize)]
pub struct ProcessBehaviorSummary {
    pub pid: u32,
    pub process_started_at: u64,
    pub name: String,
    pub sample_count: u32,
    pub cpu_sample_count: u32,
    pub first_observed_at: String,
    pub last_observed_at: String,
    pub observation_span_seconds: f64,
    pub cpu_average_percent: Option<f64>,
    pub cpu_peak_percent: Option<f64>,
    pub memory_average_bytes: u64,
    pub memory_peak_bytes: u64,
    pub coverage: String,
    pub findings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProcessIntelligence {
    pub window_minutes: u32,
    pub process_count: usize,
    pub summaries: Vec<ProcessBehaviorSummary>,
}

#[tauri::command]
pub fn get_intelligence_feed(state: State<'_, AppState>) -> Result<IntelligenceFeed, String> {
    let diagnostics_status = {
        let mut diagnostics_state = state
            .diagnostics
            .lock()
            .map_err(|_| "Windows diagnostics collector is unavailable".to_string())?;
        if diagnostics_state.should_collect() {
            match crate::storage::open_existing(&state.database_path) {
                Ok(diagnostics_database) => {
                    windows::diagnostics::collect(&diagnostics_database, &mut diagnostics_state)
                }
                Err(_) => diagnostics_state.report_unavailable(),
            }
        } else {
            diagnostics_state.status()
        }
    };
    let database = state
        .database
        .lock()
        .map_err(|_| "Intelligence database is unavailable".to_string())?;
    let mut statement = database.prepare(
        "SELECT id, occurred_at, kind, title, detail, process_pid, severity FROM intelligence_events ORDER BY id DESC LIMIT 100"
    )
    .map_err(|error| error.to_string())?;
    let mut events = statement
        .query_map([], |row| {
            Ok(IntelligenceEvent {
                id: row.get(0)?,
                occurred_at: row.get(1)?,
                kind: row.get(2)?,
                title: row.get(3)?,
                detail: row.get(4)?,
                process_pid: row.get(5)?,
                severity: row.get(6)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    drop(statement);

    let mut diagnostic_statement = database
        .prepare(
            "SELECT id, occurred_at, channel, provider, event_id, kind, severity, summary, detail
             FROM windows_diagnostic_events
             ORDER BY id DESC
             LIMIT 100",
        )
        .map_err(|error| error.to_string())?;
    let diagnostic_rows = diagnostic_statement
        .query_map([], |row| {
            Ok(IntelligenceEvent {
                id: -row.get::<_, i64>(0)?,
                occurred_at: row.get(1)?,
                kind: format!("windows_{}", row.get::<_, String>(5)?),
                title: row.get(7)?,
                detail: format!(
                    "{} · {} · Event {}. {}",
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, u32>(4)?,
                    row.get::<_, String>(8)?
                ),
                process_pid: None,
                severity: row.get(6)?,
            })
        })
        .map_err(|error| error.to_string())?;
    events.extend(
        diagnostic_rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?,
    );
    events.sort_by(|left, right| right.occurred_at.cmp(&left.occurred_at));
    events.truncate(100);

    let correlations = build_correlations(&database)?;
    let process_intelligence = build_process_intelligence(&database)?;
    Ok(IntelligenceFeed {
        diagnostics_status,
        events,
        correlations,
        process_intelligence,
    })
}

fn build_process_intelligence(database: &Connection) -> Result<ProcessIntelligence, String> {
    use chrono::{Duration as ChronoDuration, SecondsFormat, Utc};

    const WINDOW_MINUTES: i64 = 15;
    const LARGE_MEMORY_BYTES: u64 = 512 * 1024 * 1024;

    let cutoff = (Utc::now() - ChronoDuration::minutes(WINDOW_MINUTES))
        .to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut statement = database
        .prepare(
            "WITH recent_samples AS (
                 SELECT * FROM process_telemetry_samples
                 WHERE julianday(observed_at) >= julianday(?1)
             ),
             process_aggregates AS (
                 SELECT pid, process_started_at,
                        COUNT(*) AS sample_count,
                        SUM(CASE WHEN cpu_usage_percent IS NOT NULL THEN 1 ELSE 0 END) AS cpu_sample_count,
                        AVG(cpu_usage_percent) AS cpu_average,
                        MAX(cpu_usage_percent) AS cpu_peak,
                        AVG(memory_bytes) AS memory_average,
                        MAX(memory_bytes) AS memory_peak,
                        MIN(observed_at) AS first_observed,
                        MAX(observed_at) AS last_observed,
                        MAX(0.0, (julianday(MAX(observed_at)) - julianday(MIN(observed_at))) * 86400.0) AS span_seconds
                 FROM recent_samples
                 GROUP BY pid, process_started_at
             ),
             selected_processes AS (
                 SELECT pid, process_started_at FROM (
                     SELECT pid, process_started_at
                     FROM process_aggregates
                     ORDER BY COALESCE(cpu_peak, 0.0) DESC
                     LIMIT 8
                 )
                 UNION
                 SELECT pid, process_started_at FROM (
                     SELECT pid, process_started_at
                     FROM process_aggregates
                     ORDER BY memory_peak DESC
                     LIMIT 8
                 )
             )
             SELECT aggregate.pid, aggregate.process_started_at, latest.process_name,
                    aggregate.sample_count, aggregate.cpu_sample_count,
                    aggregate.cpu_average, aggregate.cpu_peak,
                    aggregate.memory_average, aggregate.memory_peak,
                    aggregate.first_observed, aggregate.last_observed,
                    aggregate.span_seconds
             FROM process_aggregates AS aggregate
             JOIN selected_processes AS selected
               ON selected.pid = aggregate.pid
              AND selected.process_started_at = aggregate.process_started_at
             JOIN recent_samples AS latest
               ON latest.id = (
                   SELECT MAX(candidate.id)
                   FROM recent_samples AS candidate
                   WHERE candidate.pid = aggregate.pid
                     AND candidate.process_started_at = aggregate.process_started_at
               )
             ORDER BY aggregate.memory_peak DESC,
                      COALESCE(aggregate.cpu_peak, 0.0) DESC",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([cutoff], |row| {
            let sample_count = row.get::<_, u32>(3)?;
            let cpu_sample_count = row.get::<_, u32>(4)?;
            let cpu_average_percent = row.get::<_, Option<f64>>(5)?;
            let cpu_peak_percent = row.get::<_, Option<f64>>(6)?;
            let memory_average_bytes = row.get::<_, f64>(7)?.max(0.0) as u64;
            let memory_peak_bytes = row.get::<_, u64>(8)?;
            let first_observed_at = row.get::<_, String>(9)?;
            let last_observed_at = row.get::<_, String>(10)?;
            let observation_span_seconds = row.get::<_, f64>(11)?.max(0.0);

            let coverage = if sample_count >= 10 && observation_span_seconds >= 30.0 {
                "strong"
            } else if sample_count >= 3 && observation_span_seconds >= 10.0 {
                "developing"
            } else {
                "limited"
            };

            let mut findings = Vec::new();
            if sample_count < 3 || observation_span_seconds < 10.0 {
                findings.push(
                    "Collecting more observations; no behavior pattern is inferred yet."
                        .to_string(),
                );
            } else {
                if cpu_sample_count >= 3
                    && cpu_average_percent.is_some_and(|average| average >= 10.0)
                {
                    findings.push("Repeated CPU contribution".to_string());
                } else if cpu_sample_count >= 3
                    && cpu_average_percent.is_some_and(|average| average < 10.0)
                    && cpu_peak_percent.is_some_and(|peak| peak >= 30.0)
                {
                    findings.push("Intermittent CPU bursts".to_string());
                }

                if memory_average_bytes >= LARGE_MEMORY_BYTES {
                    findings.push("Large memory footprint".to_string());
                }

                if findings.is_empty() {
                    findings.push(
                        "No repeated high-CPU or large-memory pattern in the available samples."
                            .to_string(),
                    );
                }
            }

            Ok(ProcessBehaviorSummary {
                pid: row.get(0)?,
                process_started_at: row.get(1)?,
                name: row.get(2)?,
                sample_count,
                cpu_sample_count,
                first_observed_at,
                last_observed_at,
                observation_span_seconds,
                cpu_average_percent,
                cpu_peak_percent,
                memory_average_bytes,
                memory_peak_bytes,
                coverage: coverage.to_string(),
                findings,
            })
        })
        .map_err(|error| error.to_string())?;

    let summaries = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    drop(statement);

    Ok(ProcessIntelligence {
        window_minutes: WINDOW_MINUTES as u32,
        process_count: summaries.len(),
        summaries,
    })
}

fn build_correlations(database: &Connection) -> Result<Vec<CorrelationInsight>, String> {
    let mut episodes = database
        .prepare(
            "SELECT id, occurred_at, title, detail
             FROM intelligence_events
             WHERE kind='cpu_pressure'
             ORDER BY id DESC
             LIMIT 10",
        )
        .map_err(|error| error.to_string())?;
    let episode_rows = episodes
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    drop(episodes);

    let mut correlations = Vec::new();
    for (episode_id, episode_at, episode_title, episode_detail) in episode_rows {
        let mut samples = database
            .prepare(
                "SELECT sample.pid, sample.process_started_at, sample.process_name,
                        sample.cpu_usage_percent, sample.observed_at,
                        sample.sample_interval_ms,
                        (julianday(?1) - julianday(sample.observed_at)) * 86400.0 AS age_seconds
                 FROM process_telemetry_samples AS sample
                 JOIN (
                     SELECT pid, process_started_at, MAX(id) AS latest_id
                     FROM process_telemetry_samples
                     WHERE cpu_usage_percent IS NOT NULL
                       AND julianday(observed_at)
                         BETWEEN julianday(?1) - (5.0 / 86400.0) AND julianday(?1)
                     GROUP BY pid, process_started_at
                 ) AS latest ON latest.latest_id = sample.id
                 ORDER BY sample.cpu_usage_percent DESC
                 LIMIT 3",
            )
            .map_err(|error| error.to_string())?;
        let rows = samples
            .query_map([&episode_at], |row| {
                Ok((
                    row.get::<_, u32>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, f64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, u64>(5)?,
                    row.get::<_, f64>(6)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        let process_evidence = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        drop(samples);
        if !process_evidence.is_empty() {
            let evidence = process_evidence
                .iter()
                .map(|(pid, _, name, cpu, _, _, age)| {
                    format!(
                        "Process evidence: {name} (PID {pid}) reported {cpu:.1}% CPU about {age:.0}s before the pressure event."
                    )
                })
                .collect::<Vec<_>>();
            correlations.push(CorrelationInsight {
                id: format!("cpu-pressure-{episode_id}"),
                occurred_at: episode_at,
                title: format!("{} — process activity nearby", episode_title),
                explanation: format!(
                    "{} Process samples were observed near this pressure event; temporal proximity does not establish causation.",
                    episode_detail
                ),
                confidence: "medium".to_string(),
                evidence,
            });
        }
    }

    Ok(correlations)
}

#[cfg(test)]
mod intelligence_correlation_tests {
    use super::{build_correlations, build_process_intelligence};
    use crate::{
        domain::process::{ProcessInfo, ProcessSnapshot},
        storage,
    };
    use rusqlite::Connection;

    fn database_with_cpu_pressure() -> (tempfile::TempDir, Connection) {
        let directory = tempfile::tempdir().expect("temporary directory");
        let connection = storage::initialize(&directory.path().join("correlation-test.sqlite3"))
            .expect("initialize test database");
        for second in 0..5 {
            storage::record_snapshot(
                &connection,
                &format!("2026-12-27T10:00:{second:02}Z"),
                Some(85.0),
                16_000,
                14_000,
                Some(50.0),
                24,
            )
            .expect("record CPU pressure sample");
        }
        (directory, connection)
    }

    fn diagnostic_event(occurred_at: &str) -> crate::domain::diagnostics::WindowsDiagnosticEvent {
        crate::domain::diagnostics::WindowsDiagnosticEvent {
            channel: "System".into(),
            record_id: 42,
            occurred_at: occurred_at.into(),
            provider: "Display".into(),
            event_id: 4101,
            kind: "display_driver_recovery".into(),
            severity: "warning".into(),
            summary: "Windows reported a display driver timeout and recovery".into(),
            detail: "The event is contextual evidence, not proof of cause.".into(),
        }
    }

    #[test]
    fn process_intelligence_reports_repeated_cpu_and_large_memory_patterns() {
        use chrono::{Duration as ChronoDuration, SecondsFormat, Utc};

        let (_directory, connection) = database_with_cpu_pressure();
        let start = Utc::now() - ChronoDuration::seconds(40);
        for index in 0..5 {
            let observed_at = (start + ChronoDuration::seconds(index * 10))
                .to_rfc3339_opts(SecondsFormat::Millis, true);
            connection
                .execute(
                    "INSERT INTO process_telemetry_samples(
                        observed_at,sample_interval_ms,pid,process_started_at,process_name,
                        cpu_usage_percent,memory_bytes
                     ) VALUES (?1,2000,1234,1700000000,'renderer.exe',15.0,629145600)",
                    [&observed_at],
                )
                .expect("insert process evidence");
        }

        let intelligence =
            build_process_intelligence(&connection).expect("build process intelligence");
        assert_eq!(intelligence.process_count, 1);
        let summary = &intelligence.summaries[0];
        assert_eq!(summary.sample_count, 5);
        assert_eq!(summary.cpu_sample_count, 5);
        assert_eq!(summary.coverage, "developing");
        assert!(summary
            .findings
            .iter()
            .any(|finding| finding == "Repeated CPU contribution"));
        assert!(summary
            .findings
            .iter()
            .any(|finding| finding == "Large memory footprint"));
    }

    #[test]
    fn process_intelligence_keeps_missing_cpu_separate_from_zero() {
        use chrono::{Duration as ChronoDuration, SecondsFormat, Utc};

        let (_directory, connection) = database_with_cpu_pressure();
        let observed_at =
            (Utc::now() - ChronoDuration::seconds(20)).to_rfc3339_opts(SecondsFormat::Millis, true);
        connection
            .execute(
                "INSERT INTO process_telemetry_samples(
                    observed_at,sample_interval_ms,pid,process_started_at,process_name,
                    cpu_usage_percent,memory_bytes
                 ) VALUES (?1,2000,4321,1700000001,'memory-heavy.exe',NULL,700000000)",
                [&observed_at],
            )
            .expect("insert memory-only process evidence");

        let intelligence =
            build_process_intelligence(&connection).expect("build process intelligence");
        let summary = intelligence
            .summaries
            .iter()
            .find(|item| item.pid == 4321)
            .expect("memory-only summary");
        assert_eq!(summary.cpu_sample_count, 0);
        assert_eq!(summary.cpu_average_percent, None);
        assert_eq!(summary.memory_peak_bytes, 700000000);
        assert_eq!(summary.coverage, "limited");
        assert!(summary.findings[0].contains("no behavior pattern"));
    }

    #[test]
    fn groups_process_and_windows_evidence_into_one_pressure_episode() {
        let (_directory, connection) = database_with_cpu_pressure();
        let process = ProcessInfo {
            pid: 1234,
            parent_pid: Some(100),
            name: "renderer.exe".into(),
            cpu_usage_percent: Some(40.0),
            memory_bytes: 64 * 1024 * 1024,
            started_at_epoch_seconds: 1_700_000_000,
        };
        let snapshot = ProcessSnapshot::complete(vec![process])
            .with_sampling("2026-12-27T10:00:02Z".into(), Some(2_000));
        storage::record_process_snapshot(&connection, &snapshot.observed_at, &snapshot)
            .expect("record process sample");
        storage::record_windows_diagnostics(
            &connection,
            "System",
            &[diagnostic_event("2026-12-27T10:00:05Z")],
            42,
        )
        .expect("record diagnostic event");

        let correlations = build_correlations(&connection).expect("build correlations");
        assert_eq!(correlations.len(), 1);
        assert_eq!(correlations[0].confidence, "high");
        assert!(correlations[0]
            .evidence
            .iter()
            .any(|item| item.contains("Process evidence")));
        assert!(correlations[0]
            .evidence
            .iter()
            .any(|item| item.contains("Windows diagnostic context")));
        assert!(correlations[0].explanation.contains("not proof"));
    }

    #[test]
    fn windows_diagnostic_context_is_useful_without_process_attribution() {
        let (_directory, connection) = database_with_cpu_pressure();
        storage::record_windows_diagnostics(
            &connection,
            "System",
            &[diagnostic_event("2026-12-27T10:00:06Z")],
            42,
        )
        .expect("record diagnostic event");

        let correlations = build_correlations(&connection).expect("build correlations");
        assert_eq!(correlations.len(), 1);
        assert_eq!(correlations[0].confidence, "low");
        assert!(correlations[0].title.contains("Windows diagnostic"));
        assert!(!correlations[0]
            .evidence
            .iter()
            .any(|item| item.contains("Process evidence")));
    }

    #[test]
    fn unrelated_distant_windows_events_do_not_create_a_correlation() {
        let (_directory, connection) = database_with_cpu_pressure();
        storage::record_windows_diagnostics(
            &connection,
            "System",
            &[diagnostic_event("2026-12-27T09:56:00Z")],
            42,
        )
        .expect("record distant diagnostic event");

        let correlations = build_correlations(&connection).expect("build correlations");
        assert!(correlations.is_empty());
    }
}
