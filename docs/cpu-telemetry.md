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

While the Processes page is visible, ORIN also samples system CPU telemetry so the system and process observations overlap in time. Only the eight highest valid process readings at or above 1% of total machine capacity are retained per complete process snapshot, together with the actual process sampling interval and PID/start-time identity. Process evidence is bounded to the latest 20,000 rows.

A CPU-pressure correlation is emitted only when a recent process sample overlaps the five-second window before a sustained system CPU-pressure episode. Confidence is an evidence rubric, not a probability:
- High: at least 35% total-machine CPU contribution, sample no more than 2 seconds old, and interval no longer than 3 seconds.
- Moderate: at least 20% contribution, sample no more than 3 seconds old, and interval no longer than 5 seconds.
- Low: at least 5% contribution and sample no more than 5 seconds old.

The explanation explicitly states that measurable CPU contribution is not proof of causation. If no qualifying process sample exists, ORIN reports insufficient evidence rather than inventing a process association.

## Windows Event Log diagnostics

The Windows diagnostics collector queries only selected event identifiers from the System and Application channels. It runs on demand from the Insights page, is throttled to one collection attempt per channel every 120 seconds, and uses independent EventRecordID cursors. It reads at most five 100-record pages per channel per attempt and retains only classified summaries and a small set of non-path fields. The raw XML and unrelated application payloads are not stored.

The collector tracks log resets by comparing the latest EventRecordID with the saved per-channel cursor. Access failures are reported as unavailable; they do not advance that channel's cursor. A display-driver recovery, WHEA record, LiveKernelEvent, application crash, or service failure is diagnostic evidence, not an automatic root-cause conclusion.
