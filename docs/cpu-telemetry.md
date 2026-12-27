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
