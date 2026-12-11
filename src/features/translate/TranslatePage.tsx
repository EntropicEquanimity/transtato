import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import {
  chapterAsText,
  exportChapter,
  getChapter,
  getSetting,
  listNovels,
  pickFolder,
  setChapterStatus,
  setSetting,
  type Chapter,
  type ChapterDetail,
  type ChapterStatus,
  type ExportFormat,
  type ExportMode,
  type Lang,
} from "@/lib/ipc";
import { statusLabels } from "@/features/library/ChapterTable";
import ChapterView from "./ChapterView";
import TranslatePanel from "./TranslatePanel";
import PostPreviewDialog from "@/features/wordpress/PostPreviewDialog";
import { buildPostPlan, type PostPlan } from "@/features/wordpress/post";
import QuickTranslate from "./QuickTranslateButton";
import { selectionReducer } from "./selection";

const statuses: ChapterStatus[] = ["raw", "drafted", "edited", "proofread", "ready"];
const outline =
  "px-[14px] py-[9px] rounded-[8px] border border-[var(--tt-border)] text-[14px] text-[var(--tt-text)]";

export default function TranslatePage() {
  const { chapterId } = useParams();
  const id = chapterId ? Number(chapterId) : null;
  const [detail, setDetail] = useState<ChapterDetail | null>(null);
  const [failed, setFailed] = useState(false);
  const [selected, dispatch] = useReducer(selectionReducer, [] as number[]);
  const [showDrafts, setShowDrafts] = useState(true);
  const [showRaws, setShowRaws] = useState(true);
  const [panelOpen, setPanelOpen] = useState(false);
  const [panelRun, setPanelRun] = useState(0);
  const [notice, setNotice] = useState<string | null>(null);
  const [sourceLang, setSourceLang] = useState<Lang>("zh");
  const [postPlan, setPostPlan] = useState<PostPlan | null>(null);
  const [resolving, setResolving] = useState(id === null);
  const navigate = useNavigate();
  const pendingSave = useRef<Promise<void> | null>(null);
  const novelId = detail?.chapter.novelId;

  // The novel's language picks the narration voice.
  useEffect(() => {
    if (novelId === undefined) return;
    let live = true;
    (async () => {
      try {
        const found = (await listNovels()).find((n) => n.id === novelId);
        if (live && found) setSourceLang(found.sourceLang);
      } catch {
        /* keep the default */
      }
    })();
    return () => {
      live = false;
    };
  }, [novelId]);

  // No chapter in the address: reopen the last one, if the user wants that.
  useEffect(() => {
    if (id !== null && !Number.isNaN(id)) return;
    let live = true;
    setResolving(true);
    (async () => {
      const reopen = await getSetting<boolean>("reopenLastChapter", true);
      const last = await getSetting<number | null>("lastChapterId", null);
      if (reopen && last !== null) {
        try {
          await getChapter(last);
          if (live) navigate(`/translate/${last}`, { replace: true });
          return;
        } catch {
          await setSetting("lastChapterId", null).catch(() => {});
        }
      }
      if (live) setResolving(false);
    })();
    return () => {
      live = false;
    };
  }, [id, navigate]);

  const load = useCallback(async () => {
    if (id === null || Number.isNaN(id)) return;
    try {
      setDetail(await getChapter(id));
      setFailed(false);
      setSetting("lastChapterId", id).catch(() => {});
    } catch {
      setFailed(true);
    }
  }, [id]);

  useEffect(() => {
    setDetail(null);
    setPanelOpen(false);
    setNotice(null);
    void load();
  }, [load]);

  if (id === null || Number.isNaN(id)) {
    if (resolving) {
      return <main className="flex-1 px-[32px] py-[28px] text-[var(--tt-muted)]">Opening chapter…</main>;
    }
    return (
      <main className="flex-1 min-w-0 px-[32px] py-[28px] flex flex-col gap-[12px]">
        <h1 className="text-[26px] font-semibold tracking-tight">Translate</h1>
        <p className="text-[var(--tt-muted)]">
          Pick a chapter to translate. Open the{" "}
          <Link to="/library" className="underline text-[var(--tt-ink)]">
            Library
          </Link>{" "}
          and choose one.
        </p>
      </main>
    );
  }
  if (failed) {
    return (
      <main className="flex-1 min-w-0 px-[32px] py-[28px] flex flex-col gap-[12px]">
        <h1 className="text-[26px] font-semibold tracking-tight">Translate</h1>
        <p role="alert" className="text-[var(--tt-muted)]">
          Couldn't open this chapter. Go back to the{" "}
          <Link to="/library" className="underline text-[var(--tt-ink)]">
            Library
          </Link>{" "}
          and try again.
        </p>
      </main>
    );
  }
  if (!detail) {
    return <main className="flex-1 px-[32px] py-[28px] text-[var(--tt-muted)]">Opening chapter…</main>;
  }

  const { chapter, paragraphs } = detail;
  const drafted = paragraphs.filter((p) => !!p.draft).length;
  const selectedParagraphs = selected.map((i) => paragraphs[i]).filter(Boolean);

  async function doExport() {
    setNotice(null);
    try {
      const mode = await getSetting<ExportMode>("exportMode", "oneFile");
      const format = await getSetting<ExportFormat>("exportFormat", "docx");
      const last = await getSetting<string | null>("lastExportDir", null);
      const dir = await pickFolder(last);
      if (!dir) return;
      const files = await exportChapter(chapter.id, mode, format, dir);
      await setSetting("lastExportDir", dir);
      setNotice(
        `Saved ${files.length === 1 ? "1 file" : `${files.length} files`} to ${dir}`
      );
    } catch {
      setNotice("Couldn't export this chapter. Check that the folder can be written to.");
    }
  }

  async function copyDraft() {
    setNotice(null);
    try {
      await navigator.clipboard.writeText(await chapterAsText(chapter.id));
      setNotice("Draft copied to the clipboard.");
    } catch {
      setNotice("Couldn't copy the draft.");
    }
  }

  async function openPostPreview() {
    setNotice(null);
    try {
      // A title edit may still be saving (it saves when the field loses focus): wait, then read fresh.
      await pendingSave.current;
      const fresh = await getChapter(chapter.id);
      setDetail(fresh);
      const novel = (await listNovels()).find((n) => n.id === fresh.chapter.novelId);
      if (!novel) throw new Error("novel missing");
      setPostPlan(buildPostPlan(novel, fresh.chapter, fresh.paragraphs));
    } catch {
      setNotice("Couldn't load this novel's details for the post.");
    }
  }

  async function changeStatus(status: ChapterStatus) {
    try {
      await setChapterStatus(chapter.id, status);
      setDetail({ ...detail!, chapter: { ...chapter, status } });
    } catch {
      setNotice("Couldn't change the status.");
    }
  }

  return (
    <main className="flex-1 min-w-0 h-full flex">
      <div className="flex-1 min-w-0 flex flex-col">
        <header className="flex flex-wrap items-center gap-[10px] px-[28px] py-[16px] border-b border-[var(--tt-border)]">
          <h1 className="sr-only">Chapter {chapter.number}</h1>
          <span
            className="mr-auto px-[10px] py-[5px] rounded-full text-[12px] font-medium"
            style={{ background: "var(--tt-panel)", color: "var(--tt-ink)" }}
          >
            {drafted} of {paragraphs.length} paragraphs drafted
          </span>
          <label className="flex items-center gap-[6px] text-[13px] text-[var(--tt-muted)]">
            Status
            <select
              value={chapter.status}
              onChange={(e) => changeStatus(e.target.value as ChapterStatus)}
              className="px-[8px] py-[6px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]"
            >
              {statuses.map((s) => (
                <option key={s} value={s}>
                  {statusLabels[s]}
                </option>
              ))}
            </select>
          </label>
          <button type="button" className={outline} onClick={copyDraft}>
            Copy draft
          </button>
          <button
            type="button"
            className={`${outline} disabled:opacity-50`}
            disabled={drafted === 0}
            title={drafted === 0 ? "Translate or write some drafts first" : "Fill in a new WordPress post"}
            onClick={openPostPreview}
          >
            Create new post
          </button>
          <button type="button" data-tour="export-button" className={outline} onClick={doExport}>
            Export
          </button>
        </header>
        <div className="flex flex-wrap items-center gap-[10px] px-[28px] py-[10px] border-b border-[var(--tt-border)]">
          <span className="text-[13px] text-[var(--tt-muted)] mr-auto">
            {notice ??
              "Click a paragraph to select it, Shift-click to select several, then press Translate selection."}
          </span>
          <button
            type="button"
            onClick={() => {
              setShowDrafts((v) => !v);
              setShowRaws(true);
            }}
            className="px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px]"
          >
            {showDrafts ? "Hide drafts" : "Show drafts"}
          </button>
          <button
            type="button"
            onClick={() => {
              setShowRaws((v) => !v);
              setShowDrafts(true);
            }}
            className="px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px]"
          >
            {showRaws ? "Hide raws" : "Show raws"}
          </button>
          <QuickTranslate
            chapter={chapter}
            paragraphs={paragraphs}
            onNotice={setNotice}
            onDone={() => void load()}
          />
          <button
            type="button"
            data-tour="translate-selection"
            disabled={selected.length === 0}
            onClick={() => {
              setPanelRun((r) => r + 1);
              setPanelOpen(true);
            }}
            className="px-[16px] py-[8px] rounded-[8px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold disabled:opacity-50"
          >
            Translate selection
          </button>
        </div>
        <div data-tour="chapter-text" className="flex-1 min-h-0">
          <ChapterView
            chapter={chapter}
            pendingSave={pendingSave}
            onChapterChange={(c: Chapter) => setDetail((d) => (d ? { ...d, chapter: c } : d))}
            paragraphs={paragraphs}
            selected={selected}
            showDrafts={showDrafts}
            showRaws={showRaws}
            sourceLang={sourceLang}
            onSelect={(index, shift) =>
              dispatch({ type: shift ? "shiftClick" : "click", index })
            }
          />
        </div>
      </div>
      {panelOpen && selectedParagraphs.length > 0 && (
        <TranslatePanel
          key={panelRun}
          chapter={chapter}
          selected={selectedParagraphs}
          onInserted={() => void load()}
          onClose={() => setPanelOpen(false)}
        />
      )}
      {postPlan && <PostPreviewDialog plan={postPlan} onCancel={() => setPostPlan(null)} />}
    </main>
  );
}
