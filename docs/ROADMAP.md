# ORIN Roadmap

This roadmap distinguishes shipped foundations, the first intelligence layer, and longer-term research. A checked item means implemented in the repository; CI and real-device validation are tracked separately.

## 0.1.0 — Monitoring foundation

- [x] Tauri 2 + React + TypeScript application bootstrap.
- [x] Windows system information and metric collectors.
- [x] Live CPU and memory overview.
- [x] Basic process list with PID, CPU, and memory usage.
- [x] SQLite persistence foundation.
- [x] Automated checks and Windows installer pipeline.

## 0.2.0 — Hardware visibility

- [x] Dedicated Overview, Processes and Details pages.
- [x] On-demand Windows hardware inventory through sysinfo and WMI.
- [x] Collector safeguards and process refresh isolation.
- [x] Windows x64 NSIS installer build.

## 0.3.0 — First intelligence layer

**Goal:** make ORIN explain the recent story of a system instead of presenting isolated numbers.

- [x] **System Timeline:** locally record CPU threshold crossings, memory pressure transitions, and observed process starts/stops.
- [x] **Process Intelligence:** expose parent process identity and render a hierarchy-oriented process view.
- [x] **Event Correlation:** connect a process start that precedes a CPU spike within a short time window; show evidence and confidence without asserting causation.
- [x] **Human-readable Insights:** explain events in plain language and distinguish observation from inference.

### 0.3.0 limitations and next increments

- Process start/stop tracking currently updates while the Processes page is active. Always-on process tracking requires a separately designed low-overhead collector and user-visible collection controls.
- Correlation currently covers process-start-to-CPU-spike timing only. Additional disk, network, temperature and memory relationships require independent validation.
- The first version uses fixed thresholds. Personal baselines, anomaly learning, deeper diagnosis, recommendations and system replay remain future work.
- Test on real Windows machines with different CPU, memory, process and driver configurations before treating the release as broadly validated.

## Later intelligence roadmap

### Personal Baseline
Learn normal behavior for an individual device and compare current activity with its own historical patterns rather than relying only on universal thresholds.

### Smart Diagnosis
Separate confirmed observations, likely explanations and uncertain hypotheses. Include supporting evidence and explain what ORIN cannot know.

### Evidence-based Recommendations
Offer relevant recommendations with expected benefit, confidence, and risk context. Do not silently change system state.

### System Replay
Let users inspect historical metrics and process changes around a selected event, with clear gaps where data was not collected.

### Explain & Act
Explain a proposed action and its impact. Require explicit user approval before any disruptive or system-changing action.

### Before/After Verification
Measure relevant metrics before and after a user-approved change to determine whether it actually helped.

## Later concept — Adaptive Resource Control / Smart Saver

**Tentative target: around 2.0.0.** Exploratory only; not part of the current implementation.

- Never assume an idle process is unnecessary.
- Protect Windows and security-critical processes.
- Explain impact and reversibility.
- Ask before stopping, limiting, or changing user applications and services.
- Do not promise exact CPU usage targets.

## Product loop

`Observe → Understand → Diagnose → Recommend → Verify → Learn`
