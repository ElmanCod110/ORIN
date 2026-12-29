#[cfg(target_os = "windows")]
use crate::domain::diagnostics::WindowsDiagnosticEvent;
use rusqlite::Connection;
#[cfg(target_os = "windows")]
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
const COLLECTION_INTERVAL: Duration = Duration::from_secs(120);
#[cfg(target_os = "windows")]
const LOOKBACK_MS: u64 = 24 * 60 * 60 * 1000;
#[cfg(target_os = "windows")]
const PAGE_SIZE: usize = 100;
#[cfg(target_os = "windows")]
const MAX_PAGES_PER_CHANNEL: usize = 5;

#[derive(Debug, Default)]
pub struct DiagnosticsCollectorState {
    #[cfg(target_os = "windows")]
    last_attempt: Option<Instant>,
    #[cfg(target_os = "windows")]
    last_status: String,
}

impl DiagnosticsCollectorState {
    pub fn should_collect(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            self.last_attempt
                .is_none_or(|last| last.elapsed() >= COLLECTION_INTERVAL)
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }

    pub fn status(&self) -> String {
        #[cfg(target_os = "windows")]
        {
            if self.last_status.is_empty() {
                "Windows diagnostics have not been collected yet.".to_string()
            } else {
                self.last_status.clone()
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            "Windows Event Log diagnostics are unsupported on this platform.".to_string()
        }
    }

    pub fn report_unavailable(&mut self) -> String {
        #[cfg(target_os = "windows")]
        {
            self.last_attempt = Some(Instant::now());
            self.last_status =
                "Windows diagnostics unavailable (local database is busy or inaccessible)."
                    .to_string();
            self.last_status.clone()
        }
        #[cfg(not(target_os = "windows"))]
        {
            "Windows Event Log diagnostics are unsupported on this platform.".to_string()
        }
    }
}

#[cfg(target_os = "windows")]
#[derive(Debug, Default)]
struct ParsedBatch {
    events: Vec<WindowsDiagnosticEvent>,
    max_record_id: Option<u64>,
    record_count: usize,
}

#[cfg(target_os = "windows")]
pub fn collect(connection: &Connection, state: &mut DiagnosticsCollectorState) -> String {
    if !state.should_collect() {
        return state.status();
    }
    state.last_attempt = Some(Instant::now());
    let system = collect_channel(connection, "System", "windows_diagnostics_system_cursor");
    let application = collect_channel(
        connection,
        "Application",
        "windows_diagnostics_application_cursor",
    );
    state.last_status = format!(
        "Windows diagnostics · System: {} · Application: {}",
        format_channel_status(system),
        format_channel_status(application)
    );
    state.last_status.clone()
}

#[cfg(not(target_os = "windows"))]
pub fn collect(_connection: &Connection, _state: &mut DiagnosticsCollectorState) -> String {
    "Windows Event Log diagnostics are unsupported on this platform.".to_string()
}

#[cfg(target_os = "windows")]
fn format_channel_status(result: Result<usize, String>) -> String {
    match result {
        Ok(count) => format!("{count} relevant events"),
        Err(error) => format!("unavailable ({error})"),
    }
}

#[cfg(target_os = "windows")]
fn collect_channel(
    connection: &Connection,
    channel: &str,
    cursor_key: &str,
) -> Result<usize, String> {
    let stored_cursor = crate::storage::read_collector_cursor(connection, cursor_key)
        .map_err(|_| "Unable to read the Windows diagnostics cursor".to_string())?;
    let latest_record_id = read_latest_record_id(channel)?;
    let mut cursor = if latest_record_id < stored_cursor {
        0
    } else {
        stored_cursor
    };
    let mut events = Vec::new();
    let mut completed_backlog = false;

    for _ in 0..MAX_PAGES_PER_CHANNEL {
        let query = build_query(channel, cursor);
        let xml = run_wevtutil_query(channel, &query)?;
        let batch = parse_event_xml(channel, &xml)?;
        if batch.record_count == 0 {
            completed_backlog = true;
            break;
        }
        if let Some(max_record_id) = batch.max_record_id {
            if max_record_id <= cursor {
                return Err("Windows Event Log record cursor did not advance".to_string());
            }
            cursor = max_record_id;
        }
        let count = batch.record_count;
        events.extend(batch.events);
        if count < PAGE_SIZE {
            completed_backlog = true;
            break;
        }
    }
    if completed_backlog {
        cursor = latest_record_id;
    }

    crate::storage::record_windows_diagnostics(connection, channel, &events, cursor)
        .map_err(|_| "Unable to persist Windows diagnostic events".to_string())?;
    Ok(events.len())
}

#[cfg(target_os = "windows")]
fn build_query(channel: &str, cursor: u64) -> String {
    let event_ids = match channel {
        "System" => "EventID=41 or EventID=109 or EventID=4101 or EventID=1 or EventID=17 or EventID=18 or EventID=19 or EventID=20 or EventID=47 or EventID=7000 or EventID=7001 or EventID=7023 or EventID=7024 or EventID=7031 or EventID=7034",
        _ => "EventID=1000 or EventID=1001 or EventID=1002",
    };
    let cursor_filter = if cursor == 0 {
        String::new()
    } else {
        format!(" and EventRecordID > {cursor}")
    };
    // Keep the 24-hour boundary on incremental pages too. Without it, a large
    // initial backlog could cause later pages to ingest arbitrarily old events.
    format!(
        "*[System[({event_ids}){cursor_filter} and TimeCreated[timediff(@SystemTime) <= {LOOKBACK_MS}]]]"
    )
}

#[cfg(target_os = "windows")]
fn run_wevtutil_query(channel: &str, query: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("wevtutil.exe")
        .args([
            "qe",
            channel,
            &format!("/q:{query}"),
            "/f:xml",
            &format!("/c:{PAGE_SIZE}"),
            "/rd:false",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|_| "Windows Event Log utility could not be started".to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stdout.to_ascii_lowercase().contains("no events were found")
        || stderr.to_ascii_lowercase().contains("no events were found")
    {
        return Ok(String::new());
    }
    if !output.status.success() {
        let detail = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
        let detail = if detail.is_empty() {
            "Windows denied or failed the Event Log query".to_string()
        } else {
            detail.chars().take(180).collect::<String>()
        };
        return Err(format!("query failed: {detail}"));
    }
    Ok(stdout.into_owned())
}

#[cfg(target_os = "windows")]
fn read_latest_record_id(channel: &str) -> Result<u64, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("wevtutil.exe")
        .args(["qe", channel, "/c:1", "/rd:true", "/f:xml"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|_| "Windows Event Log utility could not be started".to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let no_events = stdout.to_ascii_lowercase().contains("no events were found")
        || stderr.to_ascii_lowercase().contains("no events were found");
    if (no_events || stdout.trim().is_empty()) && (output.status.success() || no_events) {
        return Ok(0);
    }
    if !output.status.success() {
        let detail = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
        let detail = if detail.is_empty() {
            "Windows denied or failed the Event Log record lookup".to_string()
        } else {
            detail.chars().take(180).collect::<String>()
        };
        return Err(format!("latest record lookup failed: {detail}"));
    }
    let xml = stdout;
    let document = roxmltree::Document::parse(&xml)
        .map_err(|_| "Windows returned invalid Event Log XML".to_string())?;
    document
        .descendants()
        .find(|node| node.has_tag_name("EventRecordID"))
        .and_then(|node| node.text())
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| "Latest Windows Event Log record ID was unavailable".to_string())
}

#[cfg(target_os = "windows")]
fn parse_event_xml(channel: &str, xml: &str) -> Result<ParsedBatch, String> {
    if xml.trim().is_empty() {
        return Ok(ParsedBatch::default());
    }
    let document = roxmltree::Document::parse(xml)
        .map_err(|_| "Windows returned malformed Event Log XML".to_string())?;
    let mut batch = ParsedBatch::default();

    for event in document
        .descendants()
        .filter(|node| node.has_tag_name("Event"))
    {
        let system = event
            .children()
            .find(|node| node.has_tag_name("System"))
            .ok_or_else(|| "Event Log record had no System section".to_string())?;
        let record_id = system
            .children()
            .find(|node| node.has_tag_name("EventRecordID"))
            .and_then(|node| node.text())
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| "Event Log record had no valid record ID".to_string())?;
        batch.record_count += 1;
        batch.max_record_id = Some(
            batch
                .max_record_id
                .map_or(record_id, |current| current.max(record_id)),
        );

        let event_id = system
            .children()
            .find(|node| node.has_tag_name("EventID"))
            .and_then(|node| node.text())
            .and_then(|value| value.parse::<u32>().ok())
            .ok_or_else(|| "Event Log record had no valid event ID".to_string())?;
        let provider = system
            .children()
            .find(|node| node.has_tag_name("Provider"))
            .and_then(|node| node.attribute("Name"))
            .unwrap_or("Unknown provider");
        let occurred_at = system
            .children()
            .find(|node| node.has_tag_name("TimeCreated"))
            .and_then(|node| node.attribute("SystemTime"))
            .ok_or_else(|| "Event Log record had no timestamp".to_string())?
            .to_string();
        chrono::DateTime::parse_from_rfc3339(&occurred_at)
            .map_err(|_| "Event Log record had an invalid timestamp".to_string())?;

        let data = event
            .descendants()
            .filter(|node| node.has_tag_name("Data"))
            .filter_map(|node| {
                let name = node.attribute("Name")?;
                Some((
                    name.to_string(),
                    node.text().unwrap_or("").trim().to_string(),
                ))
            })
            .collect::<std::collections::BTreeMap<_, _>>();

        if let Some((kind, severity, summary, detail)) = classify_event(provider, event_id, &data) {
            batch.events.push(WindowsDiagnosticEvent {
                channel: channel.to_string(),
                record_id,
                occurred_at,
                provider: provider.to_string(),
                event_id,
                kind,
                severity,
                summary,
                detail,
            });
        }
    }
    Ok(batch)
}

#[cfg(target_os = "windows")]
fn safe_component_name(value: &str, fallback: &str) -> String {
    let name = value
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(value)
        .trim()
        .trim_matches('"');
    if name.is_empty() {
        fallback.to_string()
    } else {
        name.to_string()
    }
}

#[cfg(target_os = "windows")]
fn classify_event(
    provider: &str,
    event_id: u32,
    data: &std::collections::BTreeMap<String, String>,
) -> Option<(String, String, String, String)> {
    let provider_lower = provider.to_ascii_lowercase();
    let result = if event_id == 4101 && provider_lower.contains("display") {
        ("display_driver_recovery", "warning", "Windows reported a display driver timeout and recovery",
         "Event 4101 is relevant evidence for graphics or desktop instability, but does not by itself establish the cause of a black window or visual glitch.".to_string())
    } else if event_id == 41 && provider_lower.contains("kernel-power") {
        ("unexpected_shutdown", "critical", "Windows recorded an unexpected shutdown",
         "Kernel-Power Event 41 indicates that Windows restarted without a clean shutdown. It does not identify the underlying cause.".to_string())
    } else if event_id == 109 && provider_lower.contains("kernel-power") {
        ("power_transition", "info", "Windows recorded a power transition",
         "Kernel-Power Event 109 records a shutdown transition and is retained as supporting context.".to_string())
    } else if [1, 17, 18, 19, 20, 47].contains(&event_id) && provider_lower.contains("whea") {
        let severity = if event_id == 18 {
            "critical"
        } else {
            "warning"
        };
        let component = data
            .get("Component")
            .or_else(|| data.get("ErrorType"))
            .map(String::as_str)
            .unwrap_or("component not reported");
        ("hardware_error", severity, "Windows Hardware Error Architecture reported a hardware error",
         format!("WHEA Event {event_id}; reported component: {component}. The event is evidence of a hardware-reported error, not a complete diagnosis."))
    } else if event_id == 1000 && provider_lower.contains("application error") {
        let app = data
            .get("AppName")
            .or_else(|| data.get("FaultingApplicationName"))
            .map(|value| safe_component_name(value, "unknown application"))
            .unwrap_or_else(|| "unknown application".to_string());
        let module = data
            .get("ModuleName")
            .or_else(|| data.get("FaultingModuleName"))
            .map(|value| safe_component_name(value, "unknown module"))
            .unwrap_or_else(|| "unknown module".to_string());
        ("application_crash", "warning", "Windows reported an application crash",
         format!("Application: {app}; faulting module: {module}. File paths and unrelated event payloads are intentionally not retained."))
    } else if event_id == 1002 && provider_lower.contains("application hang") {
        let app = data
            .get("AppName")
            .map(|value| safe_component_name(value, "unknown application"))
            .unwrap_or_else(|| "unknown application".to_string());
        (
            "application_hang",
            "warning",
            "Windows reported an application hang",
            format!("Application: {app}. This confirms a reported hang event, not its root cause."),
        )
    } else if event_id == 1001
        && (provider_lower.contains("windows error reporting")
            || provider_lower.contains("wer-systemerrorreporting"))
    {
        let event_name = data
            .get("EventName")
            .map(String::as_str)
            .unwrap_or("Windows Error Reporting");
        if event_name.eq_ignore_ascii_case("LiveKernelEvent") {
            let code = data.get("P1").map(|value| value.trim()).unwrap_or("");
            let normalized = code
                .trim_start_matches("0x")
                .trim_start_matches("0X")
                .to_ascii_uppercase();
            if ["141", "117", "116", "193", "1A1"].contains(&normalized.as_str()) {
                ("graphics_live_kernel_event", "warning", "Windows reported a graphics-related LiveKernelEvent",
                 format!("LiveKernelEvent code {normalized} was reported. This is relevant graphics/driver evidence, but it does not prove that the event caused a visible UI failure."))
            } else {
                ("windows_error_report", "info", "Windows Error Reporting recorded a LiveKernelEvent",
                 "The event is retained as diagnostic context; its code was not in ORIN's exact graphics-related allowlist.".to_string())
            }
        } else {
            ("windows_error_report", "info", "Windows Error Reporting recorded an application or system report",
             format!("Reported event type: {event_name}. Unrelated WER payload fields are not stored."))
        }
    } else if [7000, 7001, 7023, 7024, 7031, 7034].contains(&event_id)
        && provider_lower.contains("service control manager")
    {
        ("service_failure", "warning", "Windows reported a service failure",
         format!("Service Control Manager Event {event_id}. A service failure may be transient and is not automatically treated as a system-wide failure."))
    } else {
        return None;
    };
    Some((
        result.0.to_string(),
        result.1.to_string(),
        result.2.to_string(),
        result.3,
    ))
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn data(values: &[(&str, &str)]) -> BTreeMap<String, String> {
        values
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn classifies_display_driver_recovery_without_claiming_root_cause() {
        let classified = classify_event("Display", 4101, &BTreeMap::new())
            .expect("display event should be classified");
        assert_eq!(classified.0, "display_driver_recovery");
        assert!(classified
            .3
            .contains("does not by itself establish the cause"));
    }

    #[test]
    fn recognizes_only_exact_graphics_live_kernel_event_codes() {
        let graphics = classify_event(
            "Windows Error Reporting",
            1001,
            &data(&[("EventName", "LiveKernelEvent"), ("P1", "0x141")]),
        )
        .expect("known graphics event");
        assert_eq!(graphics.0, "graphics_live_kernel_event");

        let near_match = classify_event(
            "Windows Error Reporting",
            1001,
            &data(&[("EventName", "LiveKernelEvent"), ("P1", "1141")]),
        )
        .expect("unknown LiveKernelEvent remains contextual");
        assert_eq!(near_match.0, "windows_error_report");
    }

    #[test]
    fn classifies_whea_component_and_critical_severity() {
        let classified = classify_event(
            "Microsoft-Windows-WHEA-Logger",
            18,
            &data(&[("ErrorType", "Cache Hierarchy Error")]),
        )
        .expect("WHEA event");
        assert_eq!(classified.0, "hardware_error");
        assert_eq!(classified.1, "critical");
        assert!(classified.3.contains("Cache Hierarchy Error"));
    }

    #[test]
    fn parser_advances_over_unclassified_records_but_stores_only_relevant_events() {
        let xml = r#"<Events>
            <Event><System>
                <Provider Name="Unrelated Provider"/>
                <EventID>9999</EventID>
                <EventRecordID>100</EventRecordID>
                <TimeCreated SystemTime="2026-12-27T10:00:00.000Z"/>
            </System></Event>
            <Event><System>
                <Provider Name="Display"/>
                <EventID>4101</EventID>
                <EventRecordID>101</EventRecordID>
                <TimeCreated SystemTime="2026-12-27T10:00:01.000Z"/>
            </System></Event>
        </Events>"#;

        let batch = parse_event_xml("System", xml).expect("parse event batch");
        assert_eq!(batch.record_count, 2);
        assert_eq!(batch.max_record_id, Some(101));
        assert_eq!(batch.events.len(), 1);
        assert_eq!(batch.events[0].channel, "System");
        assert_eq!(batch.events[0].record_id, 101);
    }

    #[test]
    fn records_without_timestamps_are_rejected_before_cursor_advancement() {
        let xml = r#"<Event><System>
            <Provider Name="Display"/>
            <EventID>4101</EventID>
            <EventRecordID>102</EventRecordID>
        </System></Event>"#;
        assert!(parse_event_xml("System", xml).is_err());
    }

    #[test]
    fn malformed_event_xml_is_rejected_so_the_cursor_cannot_advance() {
        assert!(parse_event_xml("System", "<Events><Event>").is_err());
    }

    #[test]
    fn event_query_uses_independent_channel_and_record_cursor() {
        let system_query = build_query("System", 123);
        assert!(system_query.contains("EventRecordID > 123"));
        assert!(system_query.contains("EventID=4101"));

        let application_query = build_query("Application", 0);
        assert!(application_query.contains("EventID=1000"));
        assert!(application_query.contains("TimeCreated"));
        assert!(!application_query.contains("EventRecordID >"));

        let incremental_query = build_query("Application", 456);
        assert!(incremental_query.contains("EventRecordID > 456"));
        assert!(incremental_query.contains("TimeCreated"));
    }

    #[test]
    fn local_database_failure_is_reported_and_throttled() {
        let mut state = DiagnosticsCollectorState::default();
        assert!(state.should_collect());

        let status = state.report_unavailable();
        assert!(status.contains("unavailable"));
        assert!(!state.should_collect());
        assert_eq!(state.status(), status);
    }

    #[test]
    fn application_crash_summary_omits_file_paths_and_unrelated_payloads() {
        let classified = classify_event(
            "Application Error",
            1000,
            &data(&[
                ("AppName", "C:\\Users\\Example\\game.exe"),
                ("ModuleName", "C:\\Windows\\System32\\graphics.dll"),
                ("AppPath", "C:\\Users\\Example\\game.exe"),
            ]),
        )
        .expect("application crash");
        assert_eq!(classified.0, "application_crash");
        assert!(classified.3.contains("game.exe"));
        assert!(classified.3.contains("graphics.dll"));
        assert!(!classified.3.contains("C:\\Users"));
        assert!(!classified.3.contains("C:\\Windows"));
    }
}
