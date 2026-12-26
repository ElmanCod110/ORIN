import { invoke } from "@tauri-apps/api/core";
import type { ProcessInfo,SystemSnapshot } from "../types/system";
const isTauri=()=> "__TAURI_INTERNALS__" in window;
export async function getSystemSnapshot(){if(!isTauri())throw new Error("System telemetry is available in the ORIN Windows desktop build.");return invoke<SystemSnapshot>("get_system_snapshot");}
export async function getProcesses(){if(!isTauri())throw new Error("Process telemetry is available in the ORIN Windows desktop build.");return invoke<ProcessInfo[]>("get_processes");}