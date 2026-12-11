import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { PostMode, PostPlan } from "./post";

export interface FillResult {
  filled: string[];
  missing: string[];
  loginNeeded: boolean;
  /** The post was saved as a draft (draft modes only). */
  saved?: boolean;
  postId?: number | null;
  /** The saved draft's editor address. */
  editUrl?: string | null;
  /** Where to log in, after a background save hit a login page. */
  loginUrl?: string | null;
  mode?: PostMode;
}

export interface FillNotice {
  ok: boolean;
  heading: string;
  detail: string;
  /** A button for the notice: open this address in a tab. */
  action?: { label: string; url: string };
}

export function wpCreatePost(plan: PostPlan): Promise<void> {
  return invoke("wp_create_post", { plan });
}

export function onWpFillResult(cb: (r: FillResult) => void): Promise<() => void> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<FillResult>("wp-fill-result", (ev) => cb(ev.payload));
}

/** The notice shown after a fill: what went in and what didn't, or whether the draft saved. */
export function fillNotice(r: FillResult): FillNotice {
  const background = r.mode === "draft" || r.mode === "draftOpen";
  if (r.loginNeeded) {
    if (background) {
      return {
        ok: false,
        heading: "Log in to WordPress",
        detail: "The draft wasn't saved. Log in to WordPress, then press Create post again.",
        ...(r.loginUrl ? { action: { label: "Open WordPress to log in", url: r.loginUrl } } : {}),
      };
    }
    return {
      ok: false,
      heading: "Log in to WordPress",
      detail: "Log in to WordPress in this tab, then press Create new post again.",
    };
  }
  if (background) {
    const couldnt = r.missing.length ? `Couldn't fill: ${r.missing.join("; ")}.` : "";
    if (r.saved) {
      return {
        ok: r.missing.length === 0,
        heading: "Draft saved to WordPress",
        detail: couldnt || "Everything was filled in.",
        ...(r.editUrl ? { action: { label: "Open draft", url: r.editUrl } } : {}),
      };
    }
    const reasons = r.missing.filter((m) => !/^Not saved: /.test(m));
    const why = r.missing
      .filter((m) => /^Not saved: /.test(m))
      .map((m) => m.replace(/^Not saved: /, ""));
    const parts: string[] = [];
    if (why.length) parts.push(`${why.join("; ")}.`);
    if (reasons.length) parts.push(`Couldn't fill: ${reasons.join("; ")}.`);
    return {
      ok: false,
      heading: "Couldn't save the draft",
      detail: parts.join(" ") || "WordPress didn't save it.",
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
