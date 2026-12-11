/** Which UI this webview shows: the app, or only the Browse pop-up (`?view=toast`). */
export type EntryView = "app" | "toast";

export function entryView(search: string): EntryView {
  return new URLSearchParams(search).get("view") === "toast" ? "toast" : "app";
}
