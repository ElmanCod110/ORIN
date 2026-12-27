# ORIN

**ORIN** is an open-source, Windows-first system intelligence platform built with Rust, Tauri 2, React, and SQLite.

> Your PC has a story. Understand it.

ORIN is designed to move beyond isolated resource numbers. It records notable changes, reveals process relationships, and looks for evidence-backed connections that help people understand what their computer is doing.

## Project status

**0.3.0 development — first intelligence layer.** The current development branch introduces a local event timeline, process hierarchy, and an initial event-correlation model. The release is not considered validated until CI and real Windows installation/runtime checks are complete.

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
- **Event Correlation:** identify process starts that precede CPU spikes, show supporting timestamps, and communicate uncertainty rather than claiming causation.
- **Human-readable Insights:** concise explanations of what happened and what may be connected.

Process start/stop events are currently observed while the Processes page is active. The first correlation rule is intentionally narrow; it is not a full diagnostic engine. See [the roadmap](docs/ROADMAP.md) for limitations and next steps.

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
