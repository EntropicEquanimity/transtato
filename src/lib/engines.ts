import { listEngines, type EngineInfo } from "@/lib/ipc";

/** The enabled engines. `list_engines` already returns them in the user's order. */
export function enabledEngines(engines: EngineInfo[]): EngineInfo[] {
  return engines.filter((e) => e.enabled);
}

export async function listEnabledEngines(): Promise<EngineInfo[]> {
  return enabledEngines(await listEngines());
}
