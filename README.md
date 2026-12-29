# ORIN

**ORIN** is an open-source, Windows-first system intelligence platform built with Rust, Tauri 2, React, and SQLite.

> Your PC has a story. Understand it.

ORIN is designed to move beyond isolated resource numbers. It records notable changes, reveals process relationships, and looks for evidence-backed connections that help people understand what their computer is doing.

## Project status

**0.3.1 development — telemetry reliability and diagnostic evidence.** The current development branch strengthens CPU measurement, process snapshot integrity, lifecycle-event relevance, and Windows diagnostic collection. It remains unvalidated until CI and real Windows installation/runtime checks are complete.

## Current capabilities

### 0.1.0 — Monitoring foundation
- Live CPU and memory overview.
- Basic process monitoring.
- Local SQLite persistence foundation.

### 0.2.0 — Hardware visibility
- Dedicated Overview, Processes, and Details pages.
- On-demand Windows hardware inventory through sysinfo and WMI.
- Collector and sampling safeguards.

### 0.3.0 — First intelligence layer
- **System Timeline:** local history of CPU threshold crossings, memory pressure transitions, and observed process starts/stops.
- **Process Intelligence:** parent PID metadata and a hierarchy-oriented process view.
- **Human-readable Insights:** concise explanations of what happened and what may be connected.

### 0.3.1 — Telemetry reliability and diagnostics (development)
- **System CPU accuracy:** calculate total CPU utilization from Windows cumulative system-time counters and monotonic sample intervals; unsupported processor-group layouts are reported as unavailable.
- **Process snapshot integrity:** independently enumerate Windows PIDs, verify the process set before reconciling lifecycle events, and withhold uncertain process CPU samples.
- **Signal-focused lifecycle history:** suppress routine service and browser-child churn while preserving high-impact background processes.
- **Windows diagnostics:** incrementally collect selected System and Application Event Log records with independent cursors, bounded lookback, throttling, and path-sanitized summaries.
- **Evidence grouping:** combine recent process CPU measurements and nearby Windows diagnostic records around sustained CPU-pressure episodes without presenting timing as proof of causation.
- **Continuous visible-window telemetry:** keep low-cost CPU and memory sampling active across main pages, pause when the window is hidden, and discard stale readings after long gaps.

Process lifecycle history is still collected only while the Processes page is active. Windows diagnostics and correlations are evidence aids, not a complete root-cause engine. See [the roadmap](docs/ROADMAP.md) for remaining limitations and next steps.

## Product principles

1. **Accuracy over appearance:** unavailable measurements are never presented as zero.
2. **Low overhead:** avoid unnecessary background scans and bound local history.
3. **Explainability:** separate observed facts from possible explanations.
4. **Human-centered language:** explain system behavior in plain language without pretending certainty.
5. **Safety by default:** any future disruptive action requires explicit user approval.
6. **Privacy by design:** telemetry and intelligence events remain local by default.

## Technology

- Rust for the native core and Windows system integration.
- Tauri 2 for the desktop shell.
- React + TypeScript + Vite for the user interface.
- SQLite for local storage.
- GitHub Actions for automated checks and Windows installer builds.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Roadmap](docs/ROADMAP.md)
- [Data contracts](docs/DATA_CONTRACTS.md)
- [Changelog](CHANGELOG.md)
- [Contributing](docs/CONTRIBUTING.md)

## Platform

Windows x64 is the initial target. Platform-specific code stays behind native adapters so portable domain logic can be considered for future platforms.

## License

No license has been selected yet. Until a license is added, do not assume that the repository grants permission to reuse, modify, or redistribute its contents.
