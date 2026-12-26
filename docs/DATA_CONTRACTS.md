# ORIN Data Contracts

**Status:** Contract principles and initial shape. Exact field schemas will be finalized alongside collector implementation and covered by tests.

## Why contracts come first

The UI, collectors, SQLite storage, historical analysis, and future intelligence features must agree on what a measurement means. Stable contracts prevent platform-specific details from leaking throughout the application.

## Contract requirements

Every telemetry record should make the following explicit where applicable:

- **Timestamp:** UTC timestamp for when the measurement was observed or the interval it represents.
- **Metric identity:** a stable name and schema version.
- **Value and unit:** numeric value with an unambiguous unit.
- **Availability:** distinguish available, unavailable, unsupported, stale, and error states.
- **Source/context:** identify the collector or entity that produced the measurement.
- **Quality:** expose sampling interval, precision, and relevant limitations when needed.

Do not use a numeric zero to mean missing data.

## Initial metric families

| Family | Examples | Unit guidance |
|---|---|---|
| CPU | total usage, per-core usage | percent, 0–100 |
| Memory | total, used, available | bytes; derived percentage |
| Disk | read/write throughput, capacity | bytes/s and bytes |
| Network | received/sent throughput | bytes/s |
| Process | PID, name, CPU, memory | percent, bytes, identifiers |
| System | OS/build, processor and device information | typed descriptive fields |

Percentages must define their denominator and measurement semantics. For example, process CPU usage must document whether values can exceed 100% on multi-core systems.

## Illustrative snapshot

The following is conceptual JSON to communicate units and structure. It is not yet the final serialized contract.

```json
{
  "schema_version": 1,
  "observed_at": "2026-12-26T00:00:00Z",
  "cpu": {
    "usage_percent": 12.5
  },
  "memory": {
    "total_bytes": 17179869184,
    "used_bytes": 8589934592,
    "usage_percent": 50.0
  },
  "disk": {
    "read_bytes_per_sec": 102400,
    "write_bytes_per_sec": 204800
  },
  "network": {
    "received_bytes_per_sec": 51200,
    "sent_bytes_per_sec": 25600
  }
}
```

## Missing and failed measurements

Represent missing measurements explicitly. The final implementation should use typed Rust enums/results and equivalent frontend types rather than relying on magic values.

At minimum, distinguish:

- unavailable: the collector cannot currently provide a value;
- unsupported: the metric is not supported on this system;
- stale: the last known value is older than the allowed freshness window;
- error: collection was attempted but failed.

Preserve a useful error category and diagnostic context without exposing sensitive data.

## Time and sampling

- Store timestamps in UTC.
- Document whether a value is instantaneous, averaged over an interval, or a cumulative counter.
- Throughput values require a defined interval and counter-delta behavior.
- Adaptive sampling means intervals can vary; each sample must carry enough timing information for correct charting and analysis.
- Do not interpolate missing samples as if they were measured facts.

## Process identity

A PID is not a permanent process identity because operating systems can reuse PIDs. Historical process records should include a process start time or another stable session-scoped identity in addition to PID.

Avoid treating a process name or parent PID alone as a globally unique identifier.

## Persistence and migrations

- Use explicit SQLite migrations.
- Store timestamps in a consistent UTC representation.
- Add indexes for common time-range and entity queries.
- Define retention and cleanup behavior before collecting high-frequency history indefinitely.
- Keep schema evolution backward-aware; never silently reinterpret old records.

## Compatibility

Contracts shared between Rust and TypeScript should have one authoritative definition or a tested generation/validation path. Avoid maintaining subtly different hand-written copies.

Any breaking contract change should update its schema version, migration strategy, tests, and documentation together.
