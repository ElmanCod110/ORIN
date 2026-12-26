export interface MetricValue { value: number | null; unit: string; status: "available" | "unavailable" | "unsupported" | "stale" | "error" }
export interface SystemSnapshot { schema_version: 1; observed_at: string; cpu_usage_percent: MetricValue; memory_total_bytes: number; memory_used_bytes: number; memory_usage_percent: MetricValue; process_count: number }
export interface ProcessInfo { pid: number; name: string; cpu_usage_percent: number; memory_bytes: number; started_at_epoch_seconds: number }
export interface DashboardData { snapshot: SystemSnapshot; processes: ProcessInfo[] }
export interface CpuCoreInfo { name: string; brand: string; vendor_id: string; frequency_mhz: number; usage_percent: number }
export interface DiskInfo { name: string; mount_point: string; file_system: string; total_bytes: number; available_bytes: number; removable: boolean }
export interface NetworkInfo { name: string; received_bytes: number; transmitted_bytes: number; total_received_bytes: number; total_transmitted_bytes: number }
export interface SensorInfo { label: string; temperature_celsius: number | null; max_temperature_celsius: number | null }
export interface SystemDetails {
 collected_at: string;
 os: { name: string; version: string; kernel: string; host_name: string; architecture: string };
 cpu: { brand: string; vendor_id: string; logical_processors: number; physical_cores: number | null; frequency_mhz: number; usage_percent: number; cores: CpuCoreInfo[] };
 memory: { total_bytes: number; used_bytes: number; available_bytes: number; swap_total_bytes: number; swap_used_bytes: number };
 disks: DiskInfo[]; networks: NetworkInfo[]; sensors: SensorInfo[];
}