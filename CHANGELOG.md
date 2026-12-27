# Changelog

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
