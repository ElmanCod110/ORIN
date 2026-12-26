# ORIN Roadmap

This roadmap separates the first usable release from the longer-term product vision. Planned items are not implemented features or release guarantees.

## 0.1.0 — Monitoring foundation

**Goal:** a reliable, lightweight, polished Windows desktop application that provides trustworthy system and process visibility.

- [ ] Tauri 2 + React + TypeScript application bootstrap.
- [ ] Windows system information and metric collectors.
- [ ] Live CPU and memory overview.
- [ ] Disk and network activity metrics.
- [ ] Basic process list with PID, CPU, and memory usage.
- [ ] Process search, sorting, and basic details.
- [ ] Adaptive sampling engine with bounded overhead.
- [ ] SQLite schema, migrations, and local persistence.
- [ ] Basic settings and application status/error reporting.
- [ ] Responsive dashboard and charts.
- [ ] Automated checks and manual Windows test build.
- [ ] Release workflow and installable Windows artifact.

### 0.1.0 quality gates

- The Windows application runs without requiring the user to install Rust.
- Measurements are accurate, timestamped, and correctly unit-labelled.
- Unavailable values are never misrepresented as zero.
- A collector failure does not crash the whole application.
- ORIN's own resource consumption is measured and kept low.
- The UI remains usable at supported window sizes.
- SQLite migrations and shutdown behavior are reliable.
- The Windows build and release workflow complete successfully.

## After 0.1.0 — Intelligence roadmap

Implement these capabilities incrementally, validating each with real usage and tests. Preserve this roadmap rather than dropping features when sequencing changes.

### System Intelligence

Correlate CPU, memory, disk, network, process, and system events to explain related changes instead of showing isolated alerts.

### Process Intelligence

Provide an interactive parent/child process tree, process origin and relationship context, background behavior, resource attribution, and process history.

A parent-child relationship is evidence of process structure, not proof that one process is definitively required by another.

### System Replay

Build a historical timeline that lets users investigate a slowdown, inspect metric spikes and process changes, and reconstruct what happened around an event.

### Personal Baseline

Learn normal behavior for an individual device and compare current activity with its own historical patterns rather than relying only on universal fixed thresholds.

### Smart Diagnosis

Identify plausible causes of performance or resource problems. Clearly separate confirmed observations, likely explanations, and uncertain hypotheses.

### Evidence-based Recommendations

Offer recommendations backed by relevant observations, with confidence, expected benefit, and risk context.

### Explain & Act

Explain why a problem may be occurring and present safe, understandable actions. Require user approval before disruptive or system-changing actions.

### Before/After Verification

Measure relevant metrics before and after a user-approved change to determine whether it actually helped.

### Intelligence workflow

The long-term product loop is:

```text
Observe → Understand → Diagnose → Recommend → Verify → Learn
```

## Later concept — Adaptive Resource Control / Smart Saver

**Tentative target: around 2.0.0.** This is an exploratory concept, not part of 0.1.0 or an implementation commitment.

Potential modes:

- **Resource Relief:** identify potentially unnecessary background resource consumption and offer safe ways to reduce it.
- **Smart Saver:** help reduce background activity for situations such as travel or battery-conscious use.

Safety requirements:

- Never assume that a process is unnecessary solely because it is idle or uses resources.
- Protect Windows and security-critical processes.
- Explain the impact and reversibility of proposed changes.
- Ask before stopping, limiting, or changing user applications and services.
- Do not promise a fixed CPU usage target; the operating system and workload cannot be controlled to an exact percentage.

## Release sequencing

The 0.1.0 foundation comes first. Advanced intelligence features should be designed and delivered one at a time after the foundation is stable. The order may be adjusted based on feasibility and user feedback, but the capabilities above remain part of the product vision.
