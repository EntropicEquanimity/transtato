import { invoke } from "@tauri-apps/api/core";

export interface AppError {
  kind: string;
  message: string;
}

export function isTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function getSetting<T>(key: string, fallback: T): Promise<T> {
  if (!isTauri()) {
    const raw = localStorage.getItem(`tt:${key}`);
    if (raw === null) return fallback;
    try {
      return JSON.parse(raw) as T;
    } catch {
      return fallback;
    }
  }
  try {
    const result = await invoke<T | null>("get_setting", { key });
    return result === null ? fallback : result;
  } catch (e) {
    console.warn(`getSetting("${key}") failed`, e);
    return fallback;
  }
}

export async function setSetting<T>(key: string, value: T): Promise<void> {
  if (!isTauri()) {
    localStorage.setItem(`tt:${key}`, JSON.stringify(value));
    return;
  }
  await invoke("set_setting", { key, value });
}
