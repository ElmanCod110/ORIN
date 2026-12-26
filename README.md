# ORIN

**ORIN** is an open-source, Windows-first system intelligence platform built with Rust, Tauri, and React.

> Your PC has a story. Understand it.

ORIN is being designed to go beyond displaying isolated CPU, memory, disk, and network numbers. Its long-term direction is to help users understand system behavior, connect events, investigate slowdowns, and verify whether recommended changes actually helped.

The first release focuses on a reliable, lightweight monitoring foundation. Advanced intelligence features are planned for later releases and are documented in the roadmap.

## Project status

**Early planning and foundation stage.** The repository is being prepared for the 0.1.0 development cycle. Features described as planned are not implemented yet.

## 0.1.0 goals

- Live system overview: CPU, memory, disk, and network activity.
- Basic process monitor with search, sorting, and resource usage.
- Adaptive sampling designed to balance responsiveness and low overhead.
- SQLite-backed local persistence and application settings.
- A polished, responsive desktop interface.
- Reproducible Windows builds through GitHub Actions.

The 0.1.0 release is a monitoring foundation, not a full diagnostic or AI product.

## Product direction

ORIN's planned differentiators include:

- **System Intelligence:** correlate resource changes and system events instead of presenting unrelated metrics.
- **Process Intelligence:** explore process relationships, origins, behavior, and resource attribution.
- **System Replay:** reconstruct what happened around a slowdown using historical metrics and events.
- **Personal Baseline:** learn a device's normal behavior and compare current activity against it.
- **Smart Diagnosis:** identify plausible causes and clearly communicate uncertainty.
- **Evidence-based Recommendations:** provide explainable recommendations with confidence and risk context.
- **Explain & Act:** explain a problem and offer safe, user-approved actions.
- **Before/After Verification:** measure whether a suggested change improved the situation.

These capabilities are planned incrementally after 0.1.0. See [the roadmap](docs/ROADMAP.md).

## Technology direction

- Rust for the native core and Windows system integration.
- Tauri 2 for the desktop shell.
- React + TypeScript + Vite for the user interface.
- SQLite for local storage.
- Adaptive sampling for resource-conscious data collection.
- GitHub Actions for automated checks and Windows release builds.

The initial architecture is a **modular monolith**. Module boundaries should remain clear without introducing microservices or unnecessary crate fragmentation.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Roadmap](docs/ROADMAP.md)
- [Data contracts](docs/DATA_CONTRACTS.md)
- [Contributing](docs/CONTRIBUTING.md)

## Principles

1. **Accuracy over appearance:** unavailable measurements must never be presented as zero.
2. **Low overhead:** monitoring software must be careful with the resources it consumes.
3. **Explainability:** distinguish observed facts from estimates, hypotheses, and recommendations.
4. **Safety by default:** disruptive actions require clear user consent.
5. **Privacy by design:** system telemetry stays local unless a future feature explicitly explains otherwise and obtains consent.
6. **Incremental delivery:** build and validate the foundation before adding advanced intelligence.

## Platform

The initial target is Windows. Keep platform-specific code behind isolated interfaces so the core domain and data contracts can remain portable where practical.

## License

No license has been selected yet. Until a license is added, do not assume that the repository grants permission to reuse, modify, or redistribute its contents.

## Development status

There are no released binaries yet. Build instructions will be added when the application bootstrap is in place.
