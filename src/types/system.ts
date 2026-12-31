export interface MetricValue { value: number | null; unit: string; status: "available" | "unavailable" | "unsupported" | "stale" | "error" }
export interface SystemSnapshot { schema_version: 1; observed_at: string; cpu_usage_percent: MetricValue; cpu_sample_interval_ms: number | null; memory_total_bytes: number; memory_used_bytes: number; memory_usage_percent: MetricValue; process_count: number }
export interface ProcessInfo { pid: number; parent_pid: number | null; name: string; cpu_usage_percent: number | null; memory_bytes: number; started_at_epoch_seconds: number }
export interface ProcessSnapshot { processes: ProcessInfo[]; status: "complete" | "incomplete" | "failed"; message: string | null; lifecycle_safe: boolean; observed_at: string; sample_interval_ms: number | null; boot_time_epoch_seconds: number | null }
export interface DashboardData { snapshot: SystemSnapshot }
export interface CpuCoreInfo { name: string; brand: string; vendor_id: string; frequency_mhz: number; usage_percent: number }
export interface DiskInfo { name: string; mount_point: string; file_system: string; total_bytes: number; available_bytes: number; removable: boolean }
export interface NetworkInfo { name: string; received_bytes: number; transmitted_bytes: number; total_received_bytes: number; total_transmitted_bytes: number }
export interface SensorInfo { label: string; temperature_celsius: number | null; max_temperature_celsius: number | null }
export interface SystemDetails {
 collected_at: string;
 os: { name: string; version: string; kernel: string; host_name: string; architecture: string };
 cpu: { brand: string; vendor_id: string; logical_processors: number; physical_cores: number | null; frequency_mhz: number; usage_percent: number | null; cores: CpuCoreInfo[] };
 memory: { total_bytes: number; used_bytes: number; available_bytes: number; swap_total_bytes: number; swap_used_bytes: number };
 disks: DiskInfo[]; networks: NetworkInfo[]; sensors: SensorInfo[];
 wmi: { status: string; computer: { manufacturer: string | null; model: string | null; system_type: string | null } | null; motherboard: { manufacturer: string | null; product: string | null; version: string | null } | null; bios: { manufacturer: string | null; version: string | null; release_date: string | null } | null; processors: { name: string | null; manufacturer: string | null; socket: string | null; cores: number | null; logical_processors: number | null; max_clock_mhz: number | null; current_clock_mhz: number | null; l2_cache_kb: number | null; l3_cache_kb: number | null }[]; graphics: { name: string | null; video_processor: string | null; driver_version: string | null; adapter_memory_bytes: number | null; resolution: string | null; refresh_rate_hz: number | null }[]; memory_modules: { capacity_bytes: number | null; manufacturer: string | null; part_number: string | null; device_locator: string | null; bank_label: string | null; speed_mhz: number | null; configured_speed_mhz: number | null; form_factor: number | null }[]; disk_devices: { model: string | null; manufacturer: string | null; interface_type: string | null; media_type: string | null; firmware_revision: string | null; size_bytes: number | null }[] };
}
export interface IntelligenceEvent { id: number; occurred_at: string; kind: string; title: string; detail: string; process_pid: number | null; severity: string }
export interface CorrelationInsight { id: string; occurred_at: string; title: string; explanation: string; confidence: "low" | "moderate" | "high"; evidence: string[] }
export interface ProcessBehaviorSummary {
 pid: number;
 process_started_at: number;
 name: string;
 sample_count: number;
 cpu_sample_count: number;
 first_observed_at: string;
 last_observed_at: string;
 observation_span_seconds: number;
 cpu_average_percent: number | null;
 cpu_peak_percent: number | null;
 memory_average_bytes: number;
 memory_peak_bytes: number;
 coverage: "limited" | "developing" | "strong";
 findings: string[];
}
export interface ProcessIntelligence {
 window_minutes: number;
 process_count: number;
 summaries: ProcessBehaviorSummary[];
}
export interface IntelligenceFeed { diagnostics_status: string; events: IntelligenceEvent[]; correlations: CorrelationInsight[]; process_intelligence: ProcessIntelligence }

export type ResourceId = "cpu" | "memory" | "storage" | "network" | "gpu";
export interface ResourceMetric { label: string; value: string; detail?: string | null }
export interface ResourceItem { title: string; subtitle?: string | null; metrics: ResourceMetric[] }
export interface ResourceInspection {
 id: ResourceId;
 title: string;
 summary: string;
 collected_at: string;
 status: "available" | "partial" | "unavailable";
 metrics: ResourceMetric[];
 items: ResourceItem[];
 note?: string | null;
}
export interface TerminatedProcess { pid: number; name: string }
