# ORIN Architecture

**Status:** Initial architecture direction for the 0.1.0 foundation. This document is a guide, not a claim that the described modules already exist.

## Product boundary

ORIN is a Windows-first desktop system intelligence platform. The 0.1.0 release establishes reliable monitoring, process visibility, adaptive collection, local persistence, and a maintainable desktop application foundation.

Advanced diagnosis, behavioral learning, replay, and automated resource control remain future work. The 0.3.0 intelligence slice adds local event history, process relationships, and cautious time-based correlation.

## Technology choices

| Area | Decision |
|---|---|
| Initial platform | Windows |
| Native core | Rust |
| Desktop shell | Tauri 2 |
| UI | React + TypeScript |
| Frontend tooling | Vite |
| Local persistence | SQLite |
| Collection strategy | Adaptive sampling |
| Architecture | Modular monolith |
| CI and release builds | GitHub Actions |

These choices are the current project baseline. Revisit them through documented decisions when evidence justifies a change.

## High-level layers

```text
React UI
   │
   ├── Tauri Commands  ── request/response operations
   └── Tauri Events    ── streamed updates and state notifications
             │
       Application Layer
             │
   ┌─────────┼──────────┐
   │         │          │
Domain   Sampling   Storage
   │      Engine       │
   │         │       SQLite
   │    Collectors
   │         │
   └── Windows Platform Adapters
```

### Frontend

Organize the React application by feature rather than by a large collection of unrelated screens. Keep reusable UI primitives, charts, layout, and design tokens separate from feature-specific state and presentation.

The frontend should consume typed application contracts. It should not directly access operating-system APIs or SQLite.

### Tauri boundary

Use Tauri Commands for discrete operations such as reading settings or requesting a process snapshot. Use Tauri Events for ongoing telemetry updates and asynchronous status notifications.

Keep command payloads and event payloads typed, versioned where appropriate, and independent of internal collector implementation details.

Apply least privilege to Tauri capabilities. Do not expose broad filesystem, shell, or process permissions to the frontend without a concrete requirement.

### Application and domain layers

The application layer coordinates use cases: starting and stopping collection, obtaining snapshots, managing settings, and persisting records.

The domain layer defines stable concepts and contracts such as metric samples, process snapshots, collection status, and data quality. It should not depend on React, Tauri UI code, or Windows-specific implementation details.

### Collectors and platform adapters

Put Windows API calls behind isolated collector interfaces. A collector should report measurement timestamps, units, availability, and errors rather than silently substituting fabricated values.

A failure in one collector must not crash the entire application or prevent unrelated collectors from continuing.

### Sampling engine

The adaptive sampling engine owns collection cadence and scheduling policy. It should balance UI responsiveness, data usefulness, and ORIN's own CPU/memory overhead.

Sampling policy must be measurable and testable. Avoid hidden or unbounded background loops.

### Storage

SQLite is the local persistence layer. Use schema migrations, UTC timestamps, indexes for time-range queries, and a documented retention policy.

WAL mode may be used where appropriate, with safe connection ownership and shutdown behavior. Storage failures should be surfaced as application status/errors, not silently discarded.

## Initial module boundaries

Start as a modular monolith. Suggested Rust module boundaries:

- `commands`: Tauri command handlers and DTO mapping.
- `application`: use cases and orchestration.
- `domain`: core types, invariants, and contracts.
- `collectors`: collector interfaces and orchestration.
- `platform/windows`: Windows-specific system and process data collection.
- `sampling`: adaptive cadence and scheduling.
- `storage`: SQLite repositories and migrations.
- `config`: settings and configuration.
- `errors`: typed errors and diagnostics.

Do not split these into separate Cargo crates until dependency boundaries or build needs justify it.

## Reliability and data quality

- Distinguish zero from unavailable, unsupported, stale, and failed measurements.
- Attach timestamps and units to measurements.
- Keep collector errors isolated and observable.
- Avoid blocking the UI thread with collection or database work.
- Bound in-memory history and define database retention.
- Measure ORIN's own resource use during performance testing.

## Privacy and safety

The initial product is local-first. Do not upload telemetry by default.

Future recommendations must distinguish observed evidence from inferred causes. Any action that can disrupt a user's work or change system state must be explicit, explain its impact, and require user approval.

## Windows-first, portable core

Windows is the first supported platform. Keep OS-specific code in platform adapters; do not prematurely promise Linux or macOS support.

## Build strategy

- Lightweight checks and tests may run on pushes and pull requests.
- Manual Windows test builds should be available through `workflow_dispatch`.
- Release builds should run when a GitHub Release is published and attach the resulting Windows artifacts.
- Contributors should not need a local Rust installation merely to download a published Windows build.

Detailed workflow files will be introduced with the application bootstrap.
