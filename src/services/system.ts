import { invoke } from "@tauri-apps/api/core";
import type { DashboardData, ProcessInfo, SystemDetails, IntelligenceFeed } from "../types/system";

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
export async function getProcessList(): Promise<ProcessInfo[]> {
  requireDesktop();
  return invoke<ProcessInfo[]>("get_process_list");
}

export async function getIntelligenceFeed(): Promise<IntelligenceFeed> {
  requireDesktop();
  return invoke<IntelligenceFeed>("get_intelligence_feed");
}
