import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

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

export type Lang = "zh" | "zhHant" | "ja" | "ko" | "en";
export type ChapterStatus = "raw" | "drafted" | "edited" | "proofread" | "ready";

export interface Novel {
  id: number;
  titleSrc: string;
  titleEn: string;
  sourceLang: Lang;
  site: string;
  bookUrlPrefix: string | null;
  updatedAt: string;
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
export function getChapter(id: number): Promise<ChapterDetail> {
  return invoke("get_chapter", { id });
}
export function saveRawChapter(
  novelId: number,
  number: number,
  titleSrc: string,
  url: string | null,
  paragraphs: string[]
): Promise<Chapter> {
  return invoke("save_raw_chapter", { novelId, number, titleSrc, url, paragraphs });
}
export function saveDrafts(drafts: DraftInput[]): Promise<void> {
  return invoke("save_drafts", { drafts });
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
}

export function listEngines(): Promise<EngineInfo[]> {
  return invoke("list_engines");
}
export function translate(paragraphIds: number[], engineIds: string[]): Promise<void> {
  return invoke("translate", { paragraphIds, engineIds });
}
export async function onTranslation(
  cb: (e: TranslationEvent) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<TranslationEvent>("translation", (ev) => cb(ev.payload));
}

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
