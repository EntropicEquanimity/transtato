import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  browserCurrent,
  createNovel,
  grab,
  grabNext,
  listBookmarks,
  onBatchProgress,
  onBrowserTitle,
  onBrowserUrl,
  onTabsChanged,
  onToastAction,
  saveGrab,
  saveGrabSummary,
  setBrowserTop,
  showView,
  stopGrab,
  tabList,
  toastHide,
  toastShow,
  type BatchProgress,
  type Bookmark,
  type GrabDone,
  type TabInfo,
} from "@/lib/ipc";
import AssignNovelDialog, { type AssignChoice } from "./AssignNovelDialog";
import SplitChapterDialog from "./SplitChapterDialog";
import BookmarksBar from "./BookmarksBar";
import { findByUrl, togglePage } from "./bookmarkOps";
import BrowserToolbar from "./BrowserToolbar";
import TabStrip from "./TabStrip";
import { fillNotice, onWpFillResult } from "@/features/wordpress/wpApi";
import type { ToastState } from "./GrabToast";

const errorText = (e: unknown, fallback: string) =>
  (e as { message?: string })?.message ?? (typeof e === "string" ? e : fallback);

/**
 * The Browse page. The web page itself is a separate native view that Rust places
 * below `chrome` (toolbar and notices); everything this page draws must stay inside
 * `chrome`, because the native view covers the rest. Dialogs hide the native view.
 * The pop-up (`toast`) is drawn over the page in its own small native view (ToastView);
 * this page owns its state, and button presses come back as `toast-action` events.
 */
export default function BrowsePage() {
  const [url, setUrl] = useState("");
  const [title, setTitle] = useState("");
  const [grabbing, setGrabbing] = useState(false);
  const [batch, setBatch] = useState<BatchProgress | null>(null);
  const [toast, setToast] = useState<ToastState | null>(null);
  const [assign, setAssign] = useState<GrabDone | null>(null);
  // Whether the page waiting in the assign dialog is a summary rather than a chapter.
  const [assignSummary, setAssignSummary] = useState(false);
  // A long chapter waiting for the split answer; `target` is set once its novel is known.
  const [pendingSplit, setPendingSplit] = useState<{
    done: GrabDone;
    target: { novelId: number; novelTitle: string | null; prefix: string | null };
  } | null>(null);
  const batchRunning = useRef(false);
  const [tabs, setTabs] = useState<TabInfo[]>([]);
  const [marks, setMarks] = useState<Bookmark[]>([]);
  const chrome = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  // Pop-up commands run one after another, so a hide can't overtake the show after it.
  const toastQueue = useRef<Promise<unknown>>(Promise.resolve());
  const sendToast = useCallback((f: () => Promise<void>) => {
    toastQueue.current = toastQueue.current.then(f).catch(() => {});
  }, []);

  const reloadMarks = useCallback(() => {
    listBookmarks().then(setMarks).catch(() => {});
  }, []);
  useEffect(reloadMarks, [reloadMarks]);

  // Show the browser while this page is open; hide it when leaving.
  useEffect(() => {
    showView("browse").catch(() => {});
    browserCurrent()
      .then((page) => {
        if (page) {
          setUrl(page.url);
          setTitle(page.title);
        }
      })
      .catch(() => {});
    tabList().then(setTabs).catch(() => {});
    const unlisten = [
      onTabsChanged((list) => {
        setTabs(list);
        const active = list.find((t) => t.active);
        setUrl(active?.url ?? "");
        setTitle(active?.title ?? "");
      }),
      onBrowserUrl(setUrl),
      onBrowserTitle(setTitle),
      onBatchProgress((p) => {
        setBatch(p);
        if (p.finished) setToast({ kind: "batch", progress: p });
      }),
      onWpFillResult((r) => setToast({ kind: "wp", ...fillNotice(r) })),
      onToastAction((a) => {
        if (a.kind === "translate") navigate(`/translate/${a.chapterId}`);
        else setToast(null);
      }),
    ];
    return () => {
      unlisten.forEach((u) => u.then((f) => f()).catch(() => {}));
      showView("app").catch(() => {});
    };
    // navigate is stable for the life of the router.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Tell Rust where the page view starts: right under the real toolbar height.
  useLayoutEffect(() => {
    const el = chrome.current;
    if (!el) return;
    const report = () => {
      const r = el.getBoundingClientRect();
      setBrowserTop(Math.ceil(r.bottom), Math.floor(r.left)).catch(() => {});
    };
    report();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(report);
    ro.observe(el);
    window.addEventListener("resize", report);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", report);
    };
  }, []);

  // Show the pop-up over the page (its own native view), or hide it.
  useEffect(() => {
    if (toast) {
      const root = document.documentElement;
      const theme = root.dataset.theme ?? "dark";
      const accent: Record<string, string> = {};
      for (const k of ["--tt-accent", "--tt-onAccent", "--tt-ink"]) {
        const v = root.style.getPropertyValue(k);
        if (v) accent[k] = v;
      }
      sendToast(() => toastShow({ toast, theme, accent }));
    } else {
      sendToast(toastHide);
    }
  }, [toast, sendToast]);
  // Leaving Browse takes the pop-up with it.
  useEffect(() => () => sendToast(toastHide), [sendToast]);

  // The assign dialog can't sit under the native page view, so hide it meanwhile.
  const dialogOpen = !!assign || !!pendingSplit;
  useEffect(() => {
    if (!dialogOpen) return;
    showView("app").catch(() => {});
    return () => {
      showView("browse").catch(() => {});
    };
  }, [dialogOpen]);

  // Leaving Browse hides the page view, which would break a running batch: stop it cleanly.
  useEffect(() => {
    batchRunning.current = !!batch && !batch.finished;
  }, [batch]);
  useEffect(
    () => () => {
      if (batchRunning.current) stopGrab().catch(() => {});
    },
    [],
  );

  const doGrab = useCallback(async (kind: "chapter" | "summary") => {
    const asSummary = kind === "summary";
    setGrabbing(true);
    setToast(null);
    try {
      const done = await grab(asSummary);
      if (done.verdict.kind === "garbled") {
        setToast({ kind: "garbled", reason: done.verdict.reason });
      } else if (asSummary && done.novelId !== null) {
        const saved = await saveGrabSummary(done.novelId, done.result, null);
        showSaved(done, saved, done.novelTitle, true);
      } else if (asSummary) {
        setAssignSummary(true);
        setAssign(done);
      } else if (done.chapter) {
        setToast({
          kind: "saved",
          chapterId: done.chapter.id,
          chapterNumber: done.chapter.number,
          paragraphs: done.result.paragraphs.length,
          novelTitle: done.novelTitle,
        });
      } else if (done.novelId !== null && done.splitParts) {
        setPendingSplit({
          done,
          target: { novelId: done.novelId, novelTitle: done.novelTitle, prefix: null },
        });
      } else {
        setAssignSummary(false);
        setAssign(done);
      }
    } catch (e) {
      setToast({ kind: "error", message: errorText(e, "Something went wrong.") });
    } finally {
      setGrabbing(false);
    }
  }, []);

  async function onAssign(choice: AssignChoice) {
    if (!assign) return;
    let novelId: number;
    let novelTitle: string;
    let prefix: string | null;
    if (choice.kind === "new") {
      const n = await createNovel(choice.novel);
      novelId = n.id;
      novelTitle = n.titleEn || n.titleSrc;
      prefix = null; // already stored by createNovel
    } else {
      novelId = choice.novelId;
      novelTitle = choice.title;
      prefix = choice.bookUrlPrefix;
    }
    if (assignSummary) {
      // Errors (garbled text) stay in the assign dialog.
      const saved = await saveGrabSummary(novelId, assign.result, prefix);
      setAssign(null);
      showSaved(assign, saved, novelTitle || null, true);
      return;
    }
    if (assign.splitParts) {
      setPendingSplit({
        done: assign,
        target: { novelId, novelTitle: novelTitle || null, prefix },
      });
      setAssign(null);
      return;
    }
    // Errors (garbled text) stay in the assign dialog.
    const chapter = await saveGrab(novelId, assign.result, prefix, true);
    setAssign(null);
    showSaved(assign, chapter, novelTitle || null);
  }

  function showSaved(
    done: GrabDone,
    chapter: { id: number; number: number },
    novelTitle: string | null,
    summary = false,
  ) {
    setToast({
      kind: "saved",
      chapterId: chapter.id,
      chapterNumber: chapter.number,
      paragraphs: done.result.paragraphs.length,
      novelTitle,
      summary,
    });
  }

  async function finishSave(
    done: GrabDone,
    novelId: number,
    novelTitle: string | null,
    prefix: string | null,
    split: boolean,
  ) {
    try {
      const chapter = await saveGrab(novelId, done.result, prefix, split);
      showSaved(done, chapter, novelTitle);
    } catch (e) {
      setToast({ kind: "error", message: errorText(e, "Couldn't save the chapter.") });
    }
  }

  async function onSplitChoice(split: boolean) {
    const p = pendingSplit;
    if (!p) return;
    setPendingSplit(null);
    await finishSave(p.done, p.target.novelId, p.target.novelTitle, p.target.prefix, split);
  }

  async function doGrabNext(n: number, split: boolean) {
    setToast(null);
    setBatch({ done: 0, total: n, finished: false });
    try {
      await grabNext(n, split);
    } catch (e) {
      setBatch(null);
      setToast({ kind: "error", message: errorText(e, "Couldn't start grabbing.") });
    }
  }

  return (
    <main className="flex-1 min-w-0 h-full flex flex-col overflow-hidden">
      <div ref={chrome} className="shrink-0">
        <TabStrip tabs={tabs} />
        <BrowserToolbar
          url={url}
          grabbing={grabbing}
          batch={batch}
          onGrab={doGrab}
          onGrabNext={doGrabNext}
          onStop={() => stopGrab().catch(() => {})}
          onError={(message) => setToast({ kind: "error", message })}
          bookmarked={!!findByUrl(marks, url)}
          onToggleBookmark={() =>
            togglePage(marks, { url, title })
              .then(reloadMarks)
              .catch(() => setToast({ kind: "error", message: "Couldn't change your bookmarks." }))
          }
        />
        <BookmarksBar
          marks={marks}
          page={{ url, title }}
          onChanged={reloadMarks}
          onError={(message) => setToast({ kind: "error", message })}
        />
      </div>

      {/* Visible only until the first page opens; the page view covers it after that. */}
      <div className="flex-1 flex items-center justify-center text-[var(--tt-muted)] text-[14px] px-[24px] text-center">
        {tabs.length === 0
          ? "Type a web address or search to open a tab."
          : url
            ? "Loading the page…"
            : "Type a web address above and press Enter to start browsing."}
      </div>

      {assign && (
        <AssignNovelDialog
          url={assign.result.url}
          pageTitle={title}
          chapterTitle={assign.result.title}
          sample={assign.result.paragraphs.slice(0, 20).join("\n")}
          onAssign={onAssign}
          onCancel={() => setAssign(null)}
        />
      )}

      {pendingSplit && (
        <SplitChapterDialog
          chars={pendingSplit.done.charCount}
          parts={pendingSplit.done.splitParts ?? 1}
          onChoose={onSplitChoice}
          onCancel={() => setPendingSplit(null)}
        />
      )}
    </main>
  );
}
