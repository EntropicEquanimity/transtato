import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface AppError {
  kind: string;
  message: string;
}

export function isTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

/** Subscribes to a Tauri event; a no-op outside the app. */
export async function on<T>(event: string, cb: (payload: T) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<T>(event, (ev) => cb(ev.payload));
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

export type Lang = "zh" | "zhHant" | "ja" | "ko" | "en";
export type ChapterStatus = "raw" | "drafted" | "edited" | "proofread" | "ready";

export type NovelStatus = "preview" | "inProgress" | "complete" | "inactive";

export interface Novel {
  id: number;
  titleSrc: string;
  titleEn: string;
  sourceLang: Lang;
  site: string;
  bookUrlPrefix: string | null;
  updatedAt: string;
  status: NovelStatus;
  acronym: string;
  wpCategory: string;
  wpTags: string[];
  chapterType: string;
}
export interface NovelSummary extends Novel {
  chaptersTotal: number;
  chaptersDone: number;
}
export interface NewNovel {
  titleSrc: string;
  titleEn: string;
  sourceLang: Lang;
  site: string;
  bookUrlPrefix: string | null;
}
export type ChapterKind = "chapter" | "summary";
export interface Chapter {
  id: number;
  novelId: number;
  number: number;
  titleSrc: string;
  titleEn: string;
  url: string | null;
  status: ChapterStatus;
  rawVersion: number;
  updatedAt: string;
  part: number | null;
  kind: ChapterKind;
}
export interface ChapterRow extends Chapter {
  novelTitle: string;
}
export interface Paragraph {
  id: number;
  chapterId: number;
  rawVersion: number;
  idx: number;
  text: string;
  draft: string | null;
  staleDraft: boolean;
}
export interface ChapterDetail {
  chapter: Chapter;
  paragraphs: Paragraph[];
}
export interface DraftInput {
  paragraphId: number;
  text: string;
  sourceEngine: string | null;
}

export function listNovels(): Promise<NovelSummary[]> {
  return invoke("list_novels");
}
export function createNovel(novel: NewNovel): Promise<Novel> {
  return invoke("create_novel", { novel });
}
export function listChapters(
  novelId?: number | null,
  status?: ChapterStatus | null
): Promise<ChapterRow[]> {
  return invoke("list_chapters", {
    novelId: novelId ?? null,
    status: status ?? null,
  });
}
export function getNovel(id: number): Promise<Novel> {
  return invoke("get_novel", { id });
}
export function saveSummary(
  novelId: number,
  titleSrc: string,
  paragraphs: string[]
): Promise<Chapter> {
  return invoke("save_summary", { novelId, titleSrc, paragraphs });
}
export function getSummary(novelId: number): Promise<Chapter | null> {
  return invoke("get_summary", { novelId });
}
export function getChapter(id: number): Promise<ChapterDetail> {
  return invoke("get_chapter", { id });
}
/** Saves a chapter, splitting it into parts when it is longer than the Settings limit. */
export function saveRawChapterSplit(
  novelId: number,
  number: number,
  titleSrc: string,
  url: string | null,
  paragraphs: string[]
): Promise<Chapter[]> {
  return invoke("save_raw_chapter_split", { novelId, number, titleSrc, url, paragraphs });
}
export interface NovelPatch {
  titleEn?: string;
  status?: NovelStatus;
  acronym?: string;
  wpCategory?: string;
  wpTags?: string[];
  chapterType?: string;
}
export function updateNovel(id: number, patch: NovelPatch): Promise<Novel> {
  return invoke("update_novel", { id, patch });
}
export function deleteNovel(id: number): Promise<void> {
  return invoke("delete_novel", { id });
}
export function deleteChapter(id: number): Promise<void> {
  return invoke("delete_chapter", { id });
}
/** `part: null` clears the part; leaving `part` out keeps it. */
export function updateChapterMeta(
  id: number,
  patch: { titleEn?: string; number?: number; part?: number | null }
): Promise<Chapter> {
  return invoke("update_chapter_meta", { id, patch });
}
/** `onlyEmpty` skips paragraphs that already have a draft, so typed text is never overwritten. */
export function saveDrafts(drafts: DraftInput[], onlyEmpty = false): Promise<void> {
  return invoke("save_drafts", { drafts, onlyEmpty });
}
export function setChapterStatus(id: number, status: ChapterStatus): Promise<void> {
  return invoke("set_chapter_status", { id, status });
}
export function nextChapterNumber(novelId: number): Promise<number> {
  return invoke("next_chapter_number", { novelId });
}

// ---- Engines and translation ----
export interface EngineInfo {
  id: string;
  name: string;
  needsKey: boolean;
  hasKey: boolean;
  enabled: boolean;
  order: number;
  color: string;
  freeNote: string | null;
}
export type TranslationErrorKind =
  | "badKey"
  | "quotaExceeded"
  | "rateLimited"
  | "blocked"
  | "network"
  | "badResponse";
export interface TranslationEvent {
  engineId: string;
  paragraphId: number;
  text?: string;
  error?: { kind: TranslationErrorKind; message: string };
  /** Glossary source terms in this paragraph that the engine ignored. */
  glossaryMisses?: string[];
  /** English targets swapped into the source that appear in the output. */
  glossaryUsed?: string[];
}

export type GlossaryScope = "global" | "novel";
export type SwapMode = "auto" | "on" | "off";
export type GlossaryTerm = {
  id: number;
  scope: GlossaryScope;
  novelId: number | null;
  category: string;
  source: string;
  aliases: string[];
  target: string;
  otherTargets: string[];
  /** Every spelling plus its Simplified form, longest first. Use these for highlighting. */
  forms: string[];
  notes: string;
  details: string;
  chapters: string;
  gender: string;
  swap: SwapMode;
  swapsNow: boolean;
  checks: string[];
  overridesGlobal: boolean;
  overridden: boolean;
};
export type GlossaryInfo = {
  novelId: number | null;
  terms: GlossaryTerm[];
  globalTerms: GlossaryTerm[];
};
/** `source` and `target` may hold " / "-separated alternatives. */
export type NewTerm = {
  category: string;
  source: string;
  target: string;
  notes: string;
  details: string;
  chapters: string;
  gender: string;
};

/** `novelId: null` is the global glossary. */
export function getGlossary(novelId: number | null): Promise<GlossaryInfo> {
  return invoke("get_glossary", { novelId });
}
export function addGlossaryTerm(novelId: number | null, term: NewTerm): Promise<GlossaryTerm> {
  return invoke("add_glossary_term", { novelId, term });
}
/** Google's Chinese for `english`, only if it occurs in `sourceText`; null otherwise. Never rejects. */
export function guessTermSource(english: string, sourceText: string): Promise<string | null> {
  return invoke<string | null>("guess_term_source", { english, sourceText }).catch(() => null);
}
export function updateGlossaryTerm(id: number, term: NewTerm): Promise<GlossaryTerm> {
  return invoke("update_glossary_term", { id, term });
}
export function deleteGlossaryTerm(id: number): Promise<void> {
  return invoke("delete_glossary_term", { id });
}
export function setTermSwap(id: number, swap: SwapMode): Promise<GlossaryTerm> {
  return invoke("set_term_swap", { id, swap });
}
/** `novelId: null` makes the term global. */
export function moveGlossaryTerm(id: number, novelId: number | null): Promise<GlossaryTerm> {
  return invoke("move_glossary_term", { id, novelId });
}
/** Bulk actions: each runs in one transaction and resolves to the number of rows changed. */
export function deleteGlossaryTerms(ids: number[]): Promise<number> {
  return invoke("delete_glossary_terms", { ids });
}
/** Sets the category and/or swap on every listed term; leave a field null to keep it. */
export function updateGlossaryTerms(
  ids: number[],
  changes: { category?: string | null; swap?: SwapMode | null },
): Promise<number> {
  return invoke("update_glossary_terms", { ids, category: changes.category ?? null, swap: changes.swap ?? null });
}
/** `novelId: null` makes the terms global. */
export function moveGlossaryTerms(ids: number[], novelId: number | null): Promise<number> {
  return invoke("move_glossary_terms", { ids, novelId });
}
export type GlossaryImportResult = {
  added: number;
  updated: number;
  skipped: number;
  layout: "standard" | "flat" | "sectioned" | "columns";
};
/** Merges CSV or tab-separated text into the glossary; `novelId: null` is the global one. */
export function importGlossaryText(novelId: number | null, text: string): Promise<GlossaryImportResult> {
  return invoke("import_glossary_text", { novelId, text });
}
export function importGlossaryFile(novelId: number | null, path: string): Promise<GlossaryImportResult> {
  return invoke("import_glossary_file", { novelId, path });
}
/** Writes the glossary as CSV; resolves to the number of terms written. */
export function exportGlossaryFile(novelId: number | null, path: string): Promise<number> {
  return invoke("export_glossary_file", { novelId, path });
}

export function listEngines(): Promise<EngineInfo[]> {
  return invoke("list_engines");
}
export function translate(paragraphIds: number[], engineIds: string[]): Promise<void> {
  return invoke("translate", { paragraphIds, engineIds });
}
export const onTranslation = (cb: (e: TranslationEvent) => void) =>
  on<TranslationEvent>("translation", cb);

// ---- Import and export ----
export interface ImportedChapter {
  title: string;
  paragraphs: string[];
}
export interface ImportResult {
  title: string | null;
  chapters: ImportedChapter[];
}
export type ExportMode = "oneFile" | "split";
export type ExportFormat = "docx" | "txt" | "md";

export function importFile(path: string): Promise<ImportResult> {
  return invoke("import_file", { path });
}
export function exportChapter(
  chapterId: number,
  mode: ExportMode,
  format: ExportFormat,
  dir: string
): Promise<string[]> {
  return invoke("export_chapter", { chapterId, mode, format, dir });
}
export function chapterAsText(chapterId: number): Promise<string> {
  return invoke("chapter_as_text", { chapterId });
}

// ---- File pickers ----
export async function pickFolder(defaultPath?: string | null): Promise<string | null> {
  const r = await open({ directory: true, defaultPath: defaultPath ?? undefined });
  return typeof r === "string" ? r : null;
}
export async function pickImportFile(): Promise<string | null> {
  const r = await open({
    filters: [{ name: "Text, Word or EPUB", extensions: ["txt", "docx", "epub"] }],
  });
  return typeof r === "string" ? r : null;
}

export async function pickGlossaryFile(): Promise<string | null> {
  const r = await open({ filters: [{ name: "Glossary table (CSV, TSV or text)", extensions: ["csv", "tsv", "txt"] }] });
  return typeof r === "string" ? r : null;
}
export async function pickGlossarySavePath(defaultName: string): Promise<string | null> {
  return (await save({ defaultPath: defaultName, filters: [{ name: "CSV", extensions: ["csv"] }] })) ?? null;
}

// ---- Settings: engines, usage, browser, about ----
export interface EngineConfig {
  baseUrl?: string;
  model?: string;
  region?: string;
}
export interface UsageRow {
  engineId: string;
  month: string;
  chars: number;
  freeLimit: number | null;
}

export function setEngineKey(engineId: string, key: string): Promise<{ saved: boolean }> {
  return invoke("set_engine_key", { engineId, key });
}
export function testEngine(engineId: string): Promise<unknown> {
  return invoke("test_engine", { engineId });
}
export function setEngineEnabled(engineId: string, enabled: boolean): Promise<void> {
  return invoke("set_engine_enabled", { engineId, enabled });
}
export function setEngineOrder(ids: string[]): Promise<void> {
  return invoke("set_engine_order", { ids });
}
export function setEngineConfig(engineId: string, config: EngineConfig): Promise<void> {
  return invoke("set_engine_config", { engineId, config });
}
export function getUsage(): Promise<UsageRow[]> {
  return invoke("get_usage");
}
export function openUrl(url: string): Promise<void> {
  return invoke("open_url", { url });
}
export function showView(view: "browse" | "app"): Promise<void> {
  return invoke("show_view", { view });
}
export function forgetLogins(): Promise<void> {
  return invoke("forget_logins");
}
export async function appVersion(): Promise<string> {
  try {
    const { getVersion } = await import("@tauri-apps/api/app");
    return await getVersion();
  } catch {
    return "0.1.0";
  }
}
/** Opens a link in the user's normal web browser. */
export async function openExternal(url: string): Promise<void> {
  try {
    const { openUrl: open } = await import("@tauri-apps/plugin-opener");
    await open(url);
  } catch {
    window.open(url, "_blank", "noopener");
  }
}

// ---- Built-in browser and grabbing ----
// (openUrl, showView and forgetLogins are above, with the settings wrappers.)
export interface BrowserPage {
  url: string;
  title: string;
}
export type GarbleVerdict = { kind: "ok" } | { kind: "garbled"; reason: string };
export interface GrabResult {
  url: string;
  title: string;
  paragraphs: string[];
  nextUrl: string | null;
}
export interface GrabDone {
  result: GrabResult;
  verdict: GarbleVerdict;
  novelId: number | null;
  novelTitle: string | null;
  /** Set when the chapter was saved. */
  chapter: Chapter | null;
  /** The chapter's length in characters. */
  charCount: number;
  /** Parts the chapter would split into, when it is over the split limit. Then it is not saved yet. */
  splitParts: number | null;
}
export type BatchStopReason = "noNextUrl" | "garbled" | "loginWall" | "error" | "stopped";
export interface BatchProgress {
  done: number;
  total: number;
  stoppedReason?: BatchStopReason;
  message?: string;
  finished: boolean;
}

export function browserNav(action: "back" | "forward" | "reload"): Promise<void> {
  return invoke("browser_nav", { action });
}
export function browserCurrent(): Promise<BrowserPage | null> {
  return invoke("browser_current");
}
/** Where the browser starts: below the toolbar (`top`) and right of the sidebar (`left`). */
export function setBrowserTop(top: number, left: number): Promise<void> {
  return invoke("set_browser_top", { top, left });
}

// ---- Browse pop-up (its own small webview over the page; see src-tauri/src/browser/toast.rs) ----

/** What the pop-up webview renders: the pop-up itself (a GrabToast `ToastState`) and the theme. */
export interface ToastPayload<T = unknown> {
  toast: T;
  theme: string;
  /** The Button colour override (CSS variable name to value), if one is set. */
  accent?: Record<string, string>;
}
/** A button pressed in the pop-up webview, passed back to the Browse page. */
export type ToastAction = { kind: "close" } | { kind: "translate"; chapterId: number };

/** Main UI: show or replace the pop-up over the page. */
export function toastShow(payload: ToastPayload): Promise<void> {
  if (!isTauri()) return Promise.resolve();
  return invoke("toast_show", { payload });
}
/** Main UI: hide the pop-up. */
export function toastHide(): Promise<void> {
  if (!isTauri()) return Promise.resolve();
  return invoke("toast_hide");
}
/** Pop-up webview: the pop-up to show now. */
export function toastCurrent<T = unknown>(): Promise<ToastPayload<T> | null> {
  return invoke("toast_current");
}
/** Pop-up webview: its card's size in CSS px. */
export function toastResize(width: number, height: number): Promise<void> {
  return invoke("toast_resize", { width, height });
}
/** Pop-up webview: a button was pressed. */
export function toastAction(action: ToastAction): Promise<void> {
  return invoke("toast_action", { action });
}
export interface TabInfo {
  id: number;
  url: string;
  title: string;
  active: boolean;
  /** Whether the tab's page view exists yet (tabs from the last session load when first opened). */
  loaded: boolean;
}
export function tabList(): Promise<TabInfo[]> {
  return invoke("tab_list");
}
export function tabNew(url: string | null, background: boolean): Promise<TabInfo> {
  return invoke("tab_new", { url, background });
}
export function tabClose(id: number): Promise<TabInfo[]> {
  return invoke("tab_close", { id });
}
export function tabActivate(id: number): Promise<void> {
  return invoke("tab_activate", { id });
}
export function tabMove(id: number, index: number): Promise<TabInfo[]> {
  return invoke("tab_move", { id, index });
}
export function tabReopenClosed(): Promise<TabInfo | null> {
  return invoke("tab_reopen_closed");
}
/** `asSummary` grabs the page as the novel's summary: nothing is saved until `saveGrabSummary`. */
export function grab(asSummary = false): Promise<GrabDone> {
  return invoke("grab", { asSummary });
}
/** Saves a grab as the novel's one summary page (replaces the text of an existing one). */
export function saveGrabSummary(
  novelId: number,
  result: GrabResult,
  bookUrlPrefix: string | null
): Promise<Chapter> {
  return invoke("save_grab_summary", { novelId, result, bookUrlPrefix });
}
/** Saves a grab into a picked or new novel; `bookUrlPrefix` lets later grabs find the novel. */
export function saveGrab(
  novelId: number,
  result: GrabResult,
  bookUrlPrefix: string | null,
  /** False keeps a long chapter whole instead of splitting it into parts. */
  split = true
): Promise<Chapter> {
  return invoke("save_grab", { novelId, result, bookUrlPrefix, split });
}
export function grabNext(n: number, split = true): Promise<void> {
  return invoke("grab_next", { n, split });
}
export function stopGrab(): Promise<void> {
  return invoke("stop_grab");
}
export const onBrowserUrl = (cb: (url: string) => void) => on<string>("browser-url", cb);
export const onBrowserTitle = (cb: (title: string) => void) => on<string>("browser-title", cb);
export const onTabsChanged = (cb: (tabs: TabInfo[]) => void) =>
  on<TabInfo[]>("tabs-changed", cb);
export type TabShortcut = "new" | "close" | "next" | "prev" | "reopen";
export const onTabShortcut = (cb: (a: TabShortcut) => void) => on<TabShortcut>("tab-shortcut", cb);
export const onBatchProgress = (cb: (p: BatchProgress) => void) =>
  on<BatchProgress>("batch-progress", cb);
/** Pop-up webview: the pop-up changed (null when hidden). */
export const onToastState = <T = unknown>(cb: (p: ToastPayload<T> | null) => void) =>
  on<ToastPayload<T> | null>("toast-state", cb);
/** Main UI: a button was pressed in the pop-up webview. */
export const onToastAction = (cb: (a: ToastAction) => void) => on<ToastAction>("toast-action", cb);

// ---- Bookmarks ----
export interface Bookmark {
  id: number;
  parentId: number | null;
  kind: "link" | "folder";
  title: string;
  url: string | null;
  position: number;
}
export function listBookmarks(): Promise<Bookmark[]> {
  return invoke("list_bookmarks");
}
export function addBookmark(title: string, url: string, parentId?: number | null): Promise<Bookmark> {
  return invoke("add_bookmark", { title, url, parentId: parentId ?? null });
}
export function renameBookmark(id: number, title: string): Promise<void> {
  return invoke("rename_bookmark", { id, title });
}
export function deleteBookmark(id: number): Promise<void> {
  return invoke("delete_bookmark", { id });
}
export function moveBookmark(id: number, parentId: number | null, position: number): Promise<void> {
  return invoke("move_bookmark", { id, parentId, position });
}
export function makeFolderFromDrop(draggedId: number, targetId: number): Promise<number> {
  return invoke("make_folder_from_drop", { draggedId, targetId });
}

export interface UpdateInfo {
  version: string;
  current: string;
  notes: string;
}
export function checkUpdate(force: boolean): Promise<UpdateInfo | null> {
  return invoke("check_update", { force });
}
export function installUpdate(): Promise<void> {
  return invoke("install_update");
}
export function goBack(): Promise<string> {
  return invoke("go_back");
}
export const onUpdateReady = (cb: (u: UpdateInfo) => void) => on<UpdateInfo>("update-ready", cb);

// ---- Downloadable narration voices ----
export interface NarrationVoice {
  id: string;
  name: string;
  languages: Lang[];
  sizeBytes: number;
  installed: boolean;
  licence: string;
  licenceNote: string;
}
export interface NarrationStatus {
  runtimeInstalled: boolean;
  runtimeSizeBytes: number;
  voices: NarrationVoice[];
}
export interface NarrationProgress {
  id: string;
  done: number;
  total: number;
}
export function narrationStatus(): Promise<NarrationStatus> {
  return invoke("narration_status");
}
export function narrationDownload(id: string): Promise<void> {
  return invoke("narration_download", { id });
}
export function narrationRemove(id: string): Promise<void> {
  return invoke("narration_remove", { id });
}
/** WAV audio for `text` read by a downloaded voice, base64 encoded. */
export function narrate(text: string, voiceId: string, lang: Lang): Promise<string> {
  return invoke<string>("narrate", { text, voiceId, lang });
}
export const onNarrationProgress = (cb: (p: NarrationProgress) => void) =>
  on<NarrationProgress>("narration-progress", cb);
