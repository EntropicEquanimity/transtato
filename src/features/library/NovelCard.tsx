import type { Lang, NovelSummary } from "@/lib/ipc";

export const langLabels: Record<Lang, string> = {
  zh: "Chinese (Simplified)",
  zhHant: "Chinese (Traditional)",
  ja: "Japanese",
  ko: "Korean",
  en: "English",
};

export default function NovelCard({ novel }: { novel: NovelSummary }) {
  const total = novel.chaptersTotal;
  const pct = total > 0 ? Math.round((novel.chaptersDone / total) * 100) : 0;
  const glyph = Array.from(novel.titleSrc)[0] ?? "?";
  return (
    <article className="flex flex-col gap-[14px] p-[18px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)]">
      <div className="flex gap-[14px] items-start">
        <div
          aria-hidden
          className="w-[52px] h-[70px] shrink-0 rounded-lg bg-[var(--tt-accent)] text-[var(--tt-onAccent)] flex items-center justify-center text-[22px] font-medium"
        >
          {glyph}
        </div>
        <div className="flex flex-col gap-[4px] min-w-0">
          <span className="text-[16px] font-medium">{novel.titleSrc}</span>
          <span className="text-[13px] text-[var(--tt-text)]">{novel.titleEn}</span>
          <span className="text-[12px] text-[var(--tt-muted)]">
            {novel.site} · {langLabels[novel.sourceLang]}
          </span>
        </div>
      </div>
      <div className="flex flex-col gap-[6px]">
        <div
          role="progressbar"
          aria-label={`Progress for ${novel.titleEn}`}
          aria-valuemin={0}
          aria-valuemax={total}
          aria-valuenow={novel.chaptersDone}
          className="h-[6px] bg-[var(--tt-border)] rounded-[3px]"
        >
          <div
            className="h-[6px] bg-[var(--tt-accent)] rounded-[3px]"
            style={{ width: `${pct}%` }}
          />
        </div>
        <div className="text-[12px] text-[var(--tt-muted)]">
          {novel.chaptersDone} of {total} done
        </div>
      </div>
    </article>
  );
}
