import { invoke } from "@tauri-apps/api/core";
import type { DashboardData } from "../types/system";

const isTauri = () => "__TAURI_INTERNALS__" in window;

export async function getDashboardData(): Promise<DashboardData> {
  if (!isTauri()) {
    throw new Error("System telemetry is available in the ORIN Windows desktop build.");
  }
  return invoke<DashboardData>("get_dashboard_data");
}