# CPU telemetry semantics

ORIN's system-wide CPU reading is derived from the Windows `GetSystemTimes` API, not from a frontend timer or a sum of per-core percentages.

## Measurement

Windows returns cumulative 100-nanosecond counters for idle, kernel, and user time. Kernel time includes idle time. For two successful samples:

```text
delta_total = delta_kernel + delta_user
delta_busy  = delta_total - delta_idle
CPU %       = 100 * delta_busy / delta_total
```

The counters are cumulative across processors on machines with at most 64 active logical processors. Since both busy and total time are aggregated over the same processors, the ratio is already normalized to total machine capacity; ORIN must not divide this system-wide value by the logical processor count again.

The first sample establishes a baseline and is reported as unavailable. Counter rollback, zero elapsed time, zero total delta, impossible idle deltas, or API failures do not become zero-percent readings. The interval is measured with `Instant` and exposed as `cpu_sample_interval_ms`, so scheduling jitter is visible instead of silently assuming an exact one-second interval.

## Platform boundary

Microsoft documents that `GetSystemTimes` aggregates processor time for systems with 64 or fewer processors. On systems with more than 64 active logical processors, it reports only the calling processor group. ORIN therefore reports the system-wide CPU metric as unsupported above that boundary rather than presenting a partial-group value as a machine-wide total.

The per-logical-processor readings in the hardware inventory remain sysinfo-provided values and are not used to calculate the system-wide percentage.

## Why this may differ from Task Manager

A small difference from Task Manager does not by itself mean the GetSystemTimes arithmetic is wrong. ORIN currently measures time-based processor busy time (% Processor Time). On modern Windows versions, Task Manager's overall CPU display is associated with % Processor Utility, which accounts for delivered processor performance relative to its nominal capacity. These are different measurements and can diverge when the CPU changes frequency through boost, power management, or thermal limits.

To identify a real collection bug rather than silently applying a correction factor, compare ORIN against both counters in Performance Monitor for the same workload and sampling window:
- \\Processor Information(_Total)\\% Processor Time
- \\Processor Information(_Total)\\% Processor Utility

If ORIN follows Processor Time while Task Manager follows Processor Utility, the gap is a metric-definition difference. If ORIN differs materially from both counters over the same interval, investigate the counter source and sampling path. ORIN must not subtract a fixed percentage or calibrate itself to a single Task Manager screenshot. Performance counters are suitable at ORIN's one-second cadence, but Microsoft notes they are not intended for high-frequency collection above once per second.

## Windows validation procedure

1. Run ORIN and Windows Task Manager side by side.
2. In Task Manager, use the CPU Performance graph and note its update cadence.
3. Compare over the same sustained 30–60 second workload, not single instantaneous frames.
4. Repeat while idle, under a single-thread load, and under a multi-thread load.
5. Record ORIN's `cpu_sample_interval_ms` and compare the average trend. Small differences are expected because Task Manager's refresh and smoothing semantics can differ.
6. Repeat after sleep/resume and after a long pause; the first valid counter pair after a reset must be treated as a new baseline.

Automated tests cover arithmetic, first-sample behavior, zero elapsed time, counter rollback, impossible deltas, idle/full-load boundaries, and rapid load changes. They do not replace runtime validation on physical Windows hardware.

## Process CPU evidence

Process CPU samples are normalized by the number of logical processors because sysinfo's per-process CPU percentage can exceed 100% on multicore machines. Invalid, non-finite, negative, or out-of-range readings are unavailable and are not persisted as zero.

System CPU and memory telemetry are sampled once per second while the ORIN window is visible, regardless of which main page is open. Sampling pauses while the window is hidden and resumes with a fresh CPU baseline after a long gap. Details and resource-inspector reads reuse a recent dashboard CPU sample; they do not consume or reset the dashboard counter baseline.

Process enumeration runs only while the Processes page is active. Before the first process refresh, ORIN initializes sysinfo's logical-processor list; sysinfo uses that same list to scale per-process CPU values. The reported process percentage is divided by that exact count to obtain total-machine capacity. The first process refresh is a baseline only. Windows' synthetic Idle process is kept visible but excluded from process CPU attribution. The reserved System PID and protected identities such as CSRSS, LSASS, SMSS, Secure System, and Registry may not expose a creation timestamp under normal privileges; those known identities are treated as stable. An unknown process without a reliable identity is omitted from lifecycle tracking individually, but it does not block reconciliation for other verified processes and its presence prevents a false stop event for the same PID. Process CPU is withheld when the refresh interval is shorter than 200 ms, longer than 5 seconds, or follows a retry that may have produced inconsistent per-process baselines.

Only the eight highest valid process readings at or above 1% of total machine capacity are retained per complete process snapshot, together with the actual process sampling interval and PID/start-time identity. Process evidence is bounded to the latest 20,000 rows.

Lifecycle events are quieter than the raw process list. Routine Windows service, shell-helper, and browser child-process churn is suppressed from the event timeline, while the full process inventory remains visible. A normally filtered background process is still reported if its last complete sample showed at least 5% CPU or 256 MiB of working-set memory. Browser root processes remain eligible; low-impact child processes of the same browser family are filtered. The active-process baseline is updated even when an event is suppressed, so filtering does not cause later false stop events.

A CPU-pressure correlation groups evidence around a sustained pressure episode. Process samples are considered only when they are recent (within five seconds before the episode record), complete, finite, and measured over 200 ms to 5 seconds. Evidence strength is a threshold rubric, not a probability or a confidence that a process caused the incident:
- Strong: at least 35% total-machine CPU contribution, sample no more than 2 seconds old, and interval no longer than 3 seconds.
- Moderate: at least 20% contribution, sample no more than 3 seconds old, and interval no longer than 5 seconds.
- Limited: at least 5% contribution and sample no more than 5 seconds old.

Selected Windows diagnostic events within two minutes before or after a pressure record are added as contextual evidence. They do not increase process-attribution strength and are never presented as proof of causation. If neither a qualifying process sample nor a selected diagnostic event exists, ORIN reports insufficient evidence rather than inventing a relationship.

## Windows Event Log diagnostics

The Windows diagnostics collector queries only selected event identifiers from the System and Application channels. It is refreshed from the Insights page but actual collection is throttled to one attempt per channel every 120 seconds. System and Application use independent EventRecordID cursors. Each attempt reads at most five 100-record pages per channel and keeps the 24-hour lookback boundary on both initial and incremental queries. The collector stores classified summaries and a small set of non-path fields; raw XML and unrelated application payloads are not retained.

The collector detects log resets by comparing the latest EventRecordID with the saved per-channel cursor. Malformed XML, missing timestamps, access failures, and Event Log errors do not advance that channel's cursor. EventRecordIDs are unique only within a channel and can restart after a log clear; database identity therefore includes channel, record ID, and event timestamp so a new log generation does not overwrite retained evidence. A display-driver recovery, WHEA record, LiveKernelEvent, application crash, or service failure is diagnostic evidence, not an automatic root-cause conclusion.
