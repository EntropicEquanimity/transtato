import { useEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { updateChapterMeta, type Chapter, type Paragraph } from "@/lib/ipc";

const field =
  "px-[8px] py-[5px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)] text-[14px]";

function TitleRow({
  chapter,
  onChange,
}: {
  chapter: Chapter;
  onChange: (c: Chapter) => void;
}) {
  const [titleEn, setTitleEn] = useState(chapter.titleEn);
  const [number, setNumber] = useState(String(chapter.number));
  const [part, setPart] = useState(chapter.part === null ? "" : String(chapter.part));
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setTitleEn(chapter.titleEn);
    setNumber(String(chapter.number));
    setPart(chapter.part === null ? "" : String(chapter.part));
  }, [chapter.id, chapter.titleEn, chapter.number, chapter.part]);

  function revert() {
    setTitleEn(chapter.titleEn);
    setNumber(String(chapter.number));
    setPart(chapter.part === null ? "" : String(chapter.part));
  }

  async function save(patch: { titleEn?: string; number?: number; part?: number | null }) {
    setError(null);
    try {
      onChange(await updateChapterMeta(chapter.id, patch));
    } catch (e) {
      revert();
      const msg = (e as { message?: string } | null)?.message;
      setError(msg || "Couldn't save that change.");
    }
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
        <label className="flex items-center gap-[6px] text-[13px] text-[var(--tt-muted)]">
          Chapter
          <input
            type="number"
            min={0}
            aria-label="Chapter number"
            value={number}
            onChange={(e) => setNumber(e.target.value)}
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
            onChange={(e) => setPart(e.target.value)}
            onBlur={savePart}
            onKeyDown={onEnter}
            className={`${field} w-[70px]`}
          />
        </label>
        <input
          type="text"
          aria-label="English title"
          placeholder="English title"
          value={titleEn}
          onChange={(e) => setTitleEn(e.target.value)}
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

export default function ChapterView({
  chapter,
  onChapterChange,
  paragraphs,
  selected,
  showDrafts,
  onSelect,
}: {
  chapter: Chapter;
  onChapterChange: (c: Chapter) => void;
  paragraphs: Paragraph[];
  selected: number[];
  showDrafts: boolean;
  onSelect: (index: number, shift: boolean) => void;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const virtual = useVirtualizer({
    count: paragraphs.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 110,
    overscan: 6,
    initialRect: { width: 760, height: 700 },
  });
  const chosen = new Set(selected);

  return (
    <div
      ref={scroller}
      data-testid="chapter-scroll"
      className="h-full overflow-y-auto px-[28px] py-[16px]"
    >
      <TitleRow chapter={chapter} onChange={onChapterChange} />
      <article
        aria-label="Chapter text"
        className="relative max-w-[760px]"
        style={{ height: virtual.getTotalSize() }}
      >
        {virtual.getVirtualItems().map((item) => {
          const p = paragraphs[item.index];
          const on = chosen.has(item.index);
          return (
            <div
              key={p.id}
              data-index={item.index}
              ref={virtual.measureElement}
              className="absolute left-0 right-0 top-0 pb-[4px]"
              style={{ transform: `translateY(${item.start}px)` }}
            >
              <button
                type="button"
                aria-pressed={on}
                onMouseDown={(e) => e.shiftKey && e.preventDefault()}
                onClick={(e) => onSelect(item.index, e.shiftKey)}
                className="block w-full text-left px-[14px] py-[10px] rounded-[10px] border"
                style={{
                  borderColor: on ? "var(--tt-accent)" : "transparent",
                  background: on ? "color-mix(in srgb, var(--tt-accent) 14%, transparent)" : "transparent",
                }}
              >
                <span
                  className="block text-[17px] leading-[1.85] text-[var(--tt-text)]"
                  style={{ fontFamily: '"Noto Sans SC", sans-serif' }}
                >
                  {p.text}
                </span>
                {showDrafts && p.draft && (
                  <span className="block mt-[4px] text-[14px] leading-[1.6] text-[var(--tt-muted)]">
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
        })}
      </article>
    </div>
  );
}
