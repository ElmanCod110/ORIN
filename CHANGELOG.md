# Changelog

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
