export interface MetricValue { value: number | null; unit: string; status: "available" | "unavailable" | "unsupported" | "stale" | "error" }
export interface SystemSnapshot {
  schema_version: 1;
  observed_at: string;
  cpu_usage_percent: MetricValue;
  memory_total_bytes: number;
  memory_used_bytes: number;
  memory_usage_percent: MetricValue;
  process_count: number;
}
export interface ProcessInfo {
  pid: number;
  name: string;
  cpu_usage_percent: number;
  memory_bytes: number;
  started_at_epoch_seconds: number;
}
export interface DashboardData {
  snapshot: SystemSnapshot;
  processes: ProcessInfo[];
}