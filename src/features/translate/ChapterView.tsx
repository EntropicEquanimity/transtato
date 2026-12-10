import { useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { Paragraph } from "@/lib/ipc";

export default function ChapterView({
  paragraphs,
  selected,
  showDrafts,
  onSelect,
}: {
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
                  background: on ? "rgba(242,181,68,0.14)" : "transparent",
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
