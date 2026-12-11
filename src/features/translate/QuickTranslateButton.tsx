import { useRef, useState } from "react";
import {
  getSetting,
  listEngines,
  onTranslation,
  saveDrafts,
  setChapterStatus,
  translate,
  type Chapter,
  type EngineInfo,
  type Paragraph,
} from "@/lib/ipc";
import GoogleNotice from "@/features/onboarding/GoogleNotice";
import ConfirmDialog from "@/features/library/ConfirmDialog";
import { enabledEngines } from "@/lib/engines";
import { quickTranslate } from "./quickTranslate";

export function pickDefaultEngine(engines: EngineInfo[], wanted: string | null): EngineInfo | null {
  const on = enabledEngines(engines);
  return on.find((e) => e.id === wanted) ?? on[0] ?? null;
}

export function confirmMessage(engine: EngineInfo, count: number): string {
  const paid = engine.needsKey ? ` This uses your ${engine.name} key.` : "";
  const noun = count === 1 ? "paragraph" : "paragraphs";
  return (
    `Translate the entire chapter using ${engine.name}? ` +
    `${count} ${noun} without a draft will be translated. Your existing drafts stay as they are.` +
    paid
  );
}

export default function QuickTranslate({
  chapter,
  paragraphs,
  onNotice,
  onDone,
}: {
  chapter: Chapter;
  paragraphs: Paragraph[];
  onNotice: (text: string | null) => void;
  onDone: () => void;
}) {
  const [ask, setAsk] = useState<{ engine: EngineInfo; count: number } | null>(null);
  const [noticeFor, setNoticeFor] = useState<EngineInfo | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const abort = useRef<AbortController | null>(null);

  async function begin() {
    onNotice(null);
    const missing = paragraphs.filter((p) => !p.draft).length;
    if (missing === 0) {
      onNotice("Every paragraph already has a draft.");
      return;
    }
    try {
      const [list, wanted] = await Promise.all([
        listEngines(),
        getSetting<string | null>("defaultEngine", null),
      ]);
      const engine = pickDefaultEngine(list, wanted);
      if (!engine) {
        onNotice("No translation engines are turned on. Turn one on in Settings.");
        return;
      }
      setAsk({ engine, count: missing });
    } catch {
      onNotice("Couldn't load your engines.");
    }
  }

  async function run(engine: EngineInfo) {
    setAsk(null);
    const ctl = new AbortController();
    abort.current = ctl;
    setProgress({ done: 0, total: paragraphs.filter((p) => !p.draft).length });
    try {
      const r = await quickTranslate({
        paragraphs,
        engineId: engine.id,
        translate,
        onTranslation,
        saveDrafts,
        signal: ctl.signal,
        onProgress: (done, total) => setProgress({ done, total }),
      });
      if (r.done > 0 && chapter.status === "raw") await setChapterStatus(chapter.id, "drafted");
      const parts = [`Translated ${r.done} ${r.done === 1 ? "paragraph" : "paragraphs"} with ${engine.name}.`];
      if (r.failed > 0) parts.push(`${r.failed} couldn't be translated${r.reason ? ` (${r.reason})` : ""}.`);
      if (ctl.signal.aborted) parts.push("Stopped early.");
      onNotice(parts.join(" "));
    } catch {
      onNotice("Couldn't translate the chapter. Please try again.");
    } finally {
      abort.current = null;
      setProgress(null);
      onDone();
    }
  }

  if (progress) {
    const pct = progress.total ? Math.round((progress.done / progress.total) * 100) : 0;
    return (
      <div className="flex items-center gap-[10px]">
        <div
          role="progressbar"
          aria-label="Translating the chapter"
          aria-valuemin={0}
          aria-valuemax={progress.total}
          aria-valuenow={progress.done}
          className="w-[160px] h-[8px] rounded-full bg-[var(--tt-border)] overflow-hidden"
        >
          <div className="h-full bg-[var(--tt-accent)]" style={{ width: `${pct}%` }} />
        </div>
        <span className="text-[13px] text-[var(--tt-muted)]">
          {progress.done} of {progress.total}
        </span>
        <button
          type="button"
          onClick={() => abort.current?.abort()}
          className="px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px]"
        >
          Cancel
        </button>
      </div>
    );
  }

  return (
    <>
      <button
        type="button"
        onClick={() => void begin()}
        className="px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px]"
      >
        Translate whole chapter
      </button>
      {noticeFor && (
        <GoogleNotice
          onContinue={() => {
            const engine = noticeFor;
            setNoticeFor(null);
            void run(engine);
          }}
        />
      )}
      {ask && (
        <ConfirmDialog
          message={confirmMessage(ask.engine, ask.count)}
          confirmLabel="Translate"
          onConfirm={() => {
            const engine = ask.engine;
            if (engine.id === "google_free") {
              setAsk(null);
              setNoticeFor(engine);
            } else void run(engine);
          }}
          onCancel={() => setAsk(null)}
        />
      )}
    </>
  );
}
