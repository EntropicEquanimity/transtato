import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { PostPlan } from "./post";

export interface FillResult {
  filled: string[];
  missing: string[];
  loginNeeded: boolean;
}

export function wpCreatePost(plan: PostPlan): Promise<void> {
  return invoke("wp_create_post", { plan });
}

export function onWpFillResult(cb: (r: FillResult) => void): Promise<() => void> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<FillResult>("wp-fill-result", (ev) => cb(ev.payload));
}

/** The notice shown after a fill: what went in and what didn't. */
export function fillNotice(r: FillResult): { ok: boolean; heading: string; detail: string } {
  if (r.loginNeeded) {
    return {
      ok: false,
      heading: "Log in to WordPress",
      detail: "Log in to WordPress in this tab, then press Create new post again.",
    };
  }
  const parts: string[] = [];
  if (r.filled.length) parts.push(`Filled in: ${r.filled.join(", ")}.`);
  if (r.missing.length) parts.push(`Couldn't fill: ${r.missing.join("; ")}.`);
  return {
    ok: r.filled.length > 0 && r.missing.length === 0,
    heading: r.filled.length > 0 ? "Post started" : "Couldn't fill the post",
    detail: parts.join(" ") || "Nothing to fill in.",
  };
}
