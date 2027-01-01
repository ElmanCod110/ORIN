# Changelog

## 0.3.1 — 2026-12-28 (development)

- Replace the system-wide CPU estimate with Windows `GetSystemTimes` counter-delta measurement, monotonic intervals, processor-group safeguards, and stale-sample rejection.
- Initialize sysinfo's logical-processor list before process refreshes and normalize process CPU using the same processor count sysinfo uses internally.
- Verify process IDs both before and after detail refresh; retry one raced snapshot, withhold process CPU evidence after retries, and never update lifecycle baselines from incomplete snapshots. Treat protected Windows kernel identities with unavailable creation times safely, reconcile other verified processes independently, and never attribute the synthetic Idle process as consuming CPU.
- Track last complete process CPU and memory values to suppress routine Windows service and browser-child start/stop noise while retaining high-impact background process events.
- Group process CPU observations with selected Windows System/Application diagnostic events around sustained CPU-pressure episodes; clarify that evidence strength is not causal confidence.
- Add throttled, incremental Windows Event Log collection with channel-specific EventRecordID cursors, a persistent 24-hour query boundary, bounded pages, malformed-record protection, and path-sanitized crash summaries.
- Use a separate SQLite connection for Event Log collection so external diagnostics do not hold the main telemetry database lock.
- Keep CPU and memory telemetry active while any main page is visible, pause while hidden, and show the actual sample interval in Details.
- Add SQLite schema migrations through version 8 and regression tests for CPU sampling, process lifecycle filtering, boot-session changes, event parsing, channel/log-reset cursor isolation, and grouped evidence.
- Align frontend, Rust, and Tauri application versions at 0.3.1.
- Confirm process exits only after two consecutive complete snapshots; retain the last known identity when Windows temporarily withholds creation time, and reset stale process baselines once when upgrading to the hardened lifecycle schema.
- Detect Windows boot-session changes and record one restart event instead of flooding the timeline with individual process starts and stops.
- Surface the actual Windows Event Log command error per channel instead of collapsing permission, query, and lookup failures into one generic status.
- Correct the ORIN mark contrast in dark mode and ensure the sidebar version label reads 0.3.1.
- Document why Windows Processor Time can differ from Task Manager's Processor Utility; do not apply arbitrary percentage offsets.
- Add a rolling 15-minute Process Intelligence summary from retained process samples, separating CPU and memory evidence and reporting observation coverage.
- Identify repeated CPU contribution, intermittent CPU bursts, and large memory footprints only after minimum sample-count and time-span requirements are met; insufficient observations remain explicitly inconclusive.
- Keep missing CPU readings distinct from zero in process summaries and explain that process sampling occurs while the Processes page is active.

**Validation status:** automated CI and physical Windows comparison are pending. A successful build alone will not be treated as proof that CPU readings match Task Manager.


## 0.3.0 — 2026-12-27 (development)

- Add a persistent, local event timeline for CPU threshold crossings, memory pressure transitions, and process start/stop observations.
- Add process parent PID metadata and a hierarchy-oriented process view.
- Add cautious event correlation: process starts shortly preceding a CPU spike are surfaced as possible relationships, with evidence and low/moderate confidence rather than causal claims.
- Add the Insights page with human-readable explanations, timestamps, severity, evidence, and explicit local-only messaging.
- Introduce SQLite schema version 2 with bounded telemetry and event history, plus first-scan process baselining to avoid false process-start floods.
- Bump the application, Rust package, and Tauri bundle versions to 0.3.0.

### 0.3.0 scope notes

- Process start/stop history is collected while the Processes page is active; continuous background process polling is intentionally avoided in this first intelligence slice.
- Correlation currently covers process-start timing versus CPU spikes only. It is a heuristic association, not proof of causation or a full diagnosis engine.
- Timeline and correlation data remain on the device.

## 0.2.0 — 2026-12-27

- Separate Overview, Processes and Details into dedicated pages.
- Add animated sidebar selection and page transitions, with reduced-motion support.
- Remove chart time-axis labels for a cleaner performance trace.
- Add on-demand hardware inventory through sysinfo and Windows WMI: operating system, CPU packages/cache, per-logical-processor activity, RAM and individual DIMM modules, logical volumes, physical disk models/firmware, GPU adapters/driver details, motherboard, BIOS, network interfaces and exposed thermal sensors.
- Keep process enumeration on the Processes page and detailed hardware inventory on the Details page, outside the one-second CPU/RAM telemetry loop.
- Wait for a second process sample before displaying per-process CPU usage; prevent overlapping collection requests.
- Display the last process scan count and the live telemetry sampling interval without triggering extra process scans.
- Show unavailable values explicitly instead of substituting estimates.
- Refine Windows desktop window title, initial dimensions and release metadata.

## 0.1.0

- Initial ORIN desktop foundation and live system dashboard.
- CPU, memory and process telemetry with local SQLite storage.
