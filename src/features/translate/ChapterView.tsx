import { memo, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { getSetting, setSetting, updateChapterMeta, type Chapter, type Lang, type Paragraph } from "@/lib/ipc";
import { useNarration } from "@/features/narration/useNarration";
import { useDraftNarration } from "@/features/narration/useDraftNarration";
import NarrationIntro from "@/features/narration/NarrationIntro";
import { splitByGlossary } from "@/features/glossary/highlight";
import type { GlossaryHighlight } from "@/features/glossary/useGlossary";

const field =
  "px-[8px] py-[5px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)] text-[14px]";

function draftOf(c: Chapter) {
  return { titleEn: c.titleEn, number: String(c.number), part: c.part === null ? "" : String(c.part) };
}

function TitleRow({
  chapter,
  onChange,
  pendingSave,
}: {
  chapter: Chapter;
  onChange: (c: Chapter) => void;
  pendingSave?: { current: Promise<void> | null };
}) {
  const [draft, setDraft] = useState(() => draftOf(chapter));
  const [error, setError] = useState<string | null>(null);
  const { titleEn, number, part } = draft;

  // A saved or switched chapter replaces whatever is typed (resetting during render, so no flash).
  const sig = `${chapter.id}|${chapter.titleEn}|${chapter.number}|${chapter.part}`;
  const [seen, setSeen] = useState(sig);
  if (seen !== sig) {
    setSeen(sig);
    setDraft(draftOf(chapter));
  }

  function revert() {
    setDraft(draftOf(chapter));
  }

  function save(patch: { titleEn?: string; number?: number; part?: number | null }) {
    setError(null);
    const run = (async () => {
      try {
        onChange(await updateChapterMeta(chapter.id, patch));
      } catch (e) {
        revert();
        const msg = (e as { message?: string } | null)?.message;
        setError(msg || "Couldn't save that change.");
      }
    })();
    // Others (like the new-post button) can wait for this save before reading the chapter.
    if (pendingSave) pendingSave.current = run;
    return run;
  }

  function saveTitle() {
    if (titleEn !== chapter.titleEn) void save({ titleEn });
  }
  function saveNumber() {
    const n = Math.floor(Number(number));
    if (!number.trim() || !Number.isFinite(n) || n < 0) return revert();
    if (n !== chapter.number) void save({ number: n });
  }
  function savePart() {
    const trimmed = part.trim();
    const next = trimmed === "" ? null : Math.floor(Number(trimmed));
    if (next !== null && (!Number.isFinite(next) || next < 0)) return revert();
    if (next !== chapter.part) void save({ part: next });
  }
  const onEnter = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") e.currentTarget.blur();
  };

  return (
    <div data-testid="title-row" className="max-w-[760px] flex flex-col gap-[8px] pb-[14px] mb-[10px] border-b border-[var(--tt-border)]">
      <span
        className="text-[13px] text-[var(--tt-muted)]"
        style={{ fontFamily: '"Noto Sans SC", sans-serif' }}
      >
        {chapter.titleSrc}
      </span>
      <div className="flex flex-wrap items-center gap-[10px]">
        {chapter.kind === "summary" ? (
          <span className="text-[13px] font-semibold text-[var(--tt-muted)]">Summary</span>
        ) : (
          <>
            <label className="flex items-center gap-[6px] text-[13px] text-[var(--tt-muted)]">
              Chapter
              <input
                type="number"
                min={0}
                aria-label="Chapter number"
                value={number}
                onChange={(e) => setDraft((d) => ({ ...d, number: e.target.value }))}
                onBlur={saveNumber}
                onKeyDown={onEnter}
                className={`${field} w-[80px]`}
              />
            </label>
            <label className="flex items-center gap-[6px] text-[13px] text-[var(--tt-muted)]">
              Part
              <input
                type="number"
                min={0}
                aria-label="Part"
                placeholder="none"
                value={part}
                onChange={(e) => setDraft((d) => ({ ...d, part: e.target.value }))}
                onBlur={savePart}
                onKeyDown={onEnter}
                className={`${field} w-[70px]`}
              />
            </label>
          </>
        )}
        <input
          type="text"
          aria-label="English title"
          placeholder="English title"
          value={titleEn}
          onChange={(e) => setDraft((d) => ({ ...d, titleEn: e.target.value }))}
          onBlur={saveTitle}
          onKeyDown={onEnter}
          className={`${field} flex-1 min-w-[200px] text-[16px] font-semibold`}
        />
      </div>
      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-ink)]">
          {error}
        </p>
      )}
    </div>
  );
}

interface ParagraphRowProps {
  p: Paragraph;
  index: number;
  /** Where the row sits in the virtual list, in px. */
  start: number;
  on: boolean;
  reading: boolean;
  showDrafts: boolean;
  showRaws: boolean;
  glossary?: GlossaryHighlight;
  onSelect: (index: number, shift: boolean) => void;
  measure: (el: HTMLElement | null) => void;
}

/** One selectable paragraph: the source line, its draft and the stale marker. */
const ParagraphRow = memo(function ParagraphRow({
  p,
  index,
  start,
  on,
  reading,
  showDrafts,
  showRaws,
  glossary,
  onSelect,
  measure,
}: ParagraphRowProps) {
  const pattern = glossary?.pattern ?? null;
  const segments = useMemo(() => splitByGlossary(p.text, pattern), [p.text, pattern]);
  return (
    <div
      data-index={index}
      ref={measure}
      className="absolute left-0 right-0 top-0 pb-[4px]"
      style={{ transform: `translateY(${start}px)` }}
    >
      <button
        type="button"
        aria-pressed={on}
        onMouseDown={(e) => e.shiftKey && e.preventDefault()}
        onClick={(e) => onSelect(index, e.shiftKey)}
        className="block w-full text-left px-[14px] py-[10px] rounded-[10px] border"
        style={{
          borderColor: on || reading ? "var(--tt-accent)" : "transparent",
          background: on
            ? "color-mix(in srgb, var(--tt-accent) 14%, transparent)"
            : reading
              ? "color-mix(in srgb, var(--tt-accent) 8%, transparent)"
              : "transparent",
        }}
      >
        {showRaws && (
          <span
            className="block text-[17px] leading-[1.85] text-[var(--tt-text)]"
            style={{ fontFamily: '"Noto Sans SC", sans-serif' }}
          >
            {segments.map((seg, i) => {
              const term = seg.term ? glossary?.byTerm.get(seg.term) : undefined;
              return term ? (
                <span
                  key={i}
                  className="underline decoration-[var(--tt-accent)] decoration-2 underline-offset-2"
                  title={[
                    [term.target, ...term.otherTargets].join(" / "),
                    term.notes,
                  ]
                    .filter(Boolean)
                    .join(" — ")}
                >
                  {seg.text}
                </span>
              ) : (
                seg.text
              );
            })}
          </span>
        )}
        {!showRaws && !p.draft && (
          <span className="block text-[14px] leading-[1.6] italic text-[var(--tt-muted)]">
            (no draft yet)
          </span>
        )}
        {showDrafts && p.draft && (
          <span className={`block ${showRaws ? "mt-[4px]" : ""} text-[14px] leading-[1.6] text-[var(--tt-muted)]`}>
            {p.draft}
          </span>
        )}
        {showDrafts && p.draft && p.staleDraft && (
          <span className="block mt-[2px] text-[12px] text-[var(--tt-ink)]">
            The source text changed since this draft
          </span>
        )}
      </button>
    </div>
  );
});

export default function ChapterView({
  chapter,
  onChapterChange,
  pendingSave,
  paragraphs,
  selected,
  showDrafts,
  showRaws,
  glossary,
  onSelect,
  sourceLang,
}: {
  chapter: Chapter;
  onChapterChange: (c: Chapter) => void;
  pendingSave?: { current: Promise<void> | null };
  paragraphs: Paragraph[];
  selected: number[];
  showDrafts: boolean;
  showRaws: boolean;
  glossary?: GlossaryHighlight;
  onSelect: (index: number, shift: boolean) => void;
  sourceLang: Lang;
}) {
  const narration = useNarration();
  const draftNarration = useDraftNarration();
  const [intro, setIntro] = useState(false);
  const [voiceNoticeClosed, setVoiceNoticeClosed] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const virtual = useVirtualizer({
    count: paragraphs.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 110,
    overscan: 6,
    initialRect: { width: 760, height: 700 },
  });
  const chosen = new Set(selected);
  const activeId = narration.speakingId ?? draftNarration.speakingId;

  useEffect(() => {
    if (activeId === null) return;
    const i = paragraphs.findIndex((p) => p.id === activeId);
    if (i >= 0) virtual.scrollToIndex(i);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeId]);

  // Switching chapter stops the reading.
  useEffect(
    () => () => {
      narration.stop();
      draftNarration.stop();
    },
    [chapter.id] // eslint-disable-line react-hooks/exhaustive-deps
  );

  function readFrom() {
    const sorted = [...selected].sort((a, b) => a - b);
    return sorted.length === 1 ? paragraphs.slice(sorted[0]) : sorted.length > 1 ? sorted.map((i) => paragraphs[i]).filter(Boolean) : paragraphs;
  }

  function toggleReadDraft() {
    if (draftNarration.speakingId !== null) return draftNarration.stop();
    narration.stop();
    void draftNarration.play(readFrom());
  }

  async function toggleRead() {
    if (narration.speakingId !== null) return narration.stop();
    draftNarration.stop();
    const from = readFrom();
    void narration.play(from, sourceLang);
    let seen = true;
    try {
      seen = await getSetting<boolean>("narrationIntroSeen", false);
    } catch {
      seen = true;
    }
    if (!seen) setIntro(true);
  }

  function closeIntro() {
    setIntro(false);
    setVoiceNoticeClosed(true);
    void setSetting("narrationIntroSeen", true).catch(() => {});
  }

  return (
    <div
      ref={scroller}
      data-testid="chapter-scroll"
      className="h-full overflow-y-auto px-[28px] py-[16px]"
    >
      <TitleRow chapter={chapter} onChange={onChapterChange} pendingSave={pendingSave} />
      <div className="max-w-[760px] flex justify-end gap-[8px] mb-[6px]">
        <button
          type="button"
          onClick={toggleReadDraft}
          className="px-[12px] py-[6px] rounded-[8px] border border-[var(--tt-border)] text-[13px] text-[var(--tt-text)]"
        >
          {draftNarration.speakingId !== null ? "Stop reading draft" : "Read draft"}
        </button>
        <button
          type="button"
          onClick={() => void toggleRead()}
          className="px-[12px] py-[6px] rounded-[8px] border border-[var(--tt-border)] text-[13px] text-[var(--tt-text)]"
        >
          {narration.speakingId !== null ? "Stop reading" : "Read aloud"}
        </button>
      </div>
      {narration.error && (
        <p role="alert" className="max-w-[760px] mb-[6px] text-[13px] text-[var(--tt-ink)]">
          {narration.error}
        </p>
      )}
      {draftNarration.missingVoice && (
        <p role="alert" className="max-w-[760px] mb-[6px] text-[13px] text-[var(--tt-ink)]">
          Windows has no English voice. Add one in Windows Settings → Time & Language → Speech.
        </p>
      )}
      {(intro || (narration.missingVoice && !voiceNoticeClosed)) && (
        <NarrationIntro lang={sourceLang} missingVoice={narration.missingVoice} onClose={closeIntro} />
      )}
      <article
        aria-label="Chapter text"
        className="relative max-w-[760px]"
        style={{ height: virtual.getTotalSize() }}
      >
        {virtual.getVirtualItems().map((item) => {
          const p = paragraphs[item.index];
          return (
            <ParagraphRow
              key={p.id}
              p={p}
              index={item.index}
              start={item.start}
              on={chosen.has(item.index)}
              reading={activeId === p.id}
              showDrafts={showDrafts}
              showRaws={showRaws}
              glossary={glossary}
              onSelect={onSelect}
              measure={virtual.measureElement}
            />
          );
        })}
      </article>
    </div>
  );
}
