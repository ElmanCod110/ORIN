import { invoke } from "@tauri-apps/api/core";
import type { DashboardData, ProcessInfo, ProcessSnapshot, SystemDetails, IntelligenceFeed, ResourceId, ResourceInspection, TerminatedProcess } from "../types/system";

const isTauri = () => "__TAURI_INTERNALS__" in window;

function requireDesktop() {
  if (!isTauri()) throw new Error("System telemetry is available in the ORIN Windows desktop build.");
}

export async function getDashboardData(): Promise<DashboardData> {
  requireDesktop();
  return invoke<DashboardData>("get_dashboard_data");
}

export async function getSystemDetails(): Promise<SystemDetails> {
  requireDesktop();
  return invoke<SystemDetails>("get_system_details");
}
export async function getProcessList(): Promise<ProcessSnapshot> {
  requireDesktop();
  return invoke<ProcessInfo[]>("get_process_list");
}

export async function getIntelligenceFeed(): Promise<IntelligenceFeed> {
  requireDesktop();
  return invoke<IntelligenceFeed>("get_intelligence_feed");
}

export async function getResourceInspection(resource: ResourceId): Promise<ResourceInspection> {
  requireDesktop();
  return invoke<ResourceInspection>("get_resource_inspection", { resource });
}

export async function terminateProcess(pid: number, startedAtEpochSeconds: number): Promise<TerminatedProcess> {
  requireDesktop();
  return invoke<TerminatedProcess>("terminate_process", { pid, startedAtEpochSeconds });
}
