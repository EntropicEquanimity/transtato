import type { Lang, NovelStatus, NovelSummary } from "@/lib/ipc";
import NovelMenu, { novelStatusLabels } from "./NovelMenu";

export const langLabels: Record<Lang, string> = {
  zh: "Chinese (Simplified)",
  zhHant: "Chinese (Traditional)",
  ja: "Japanese",
  ko: "Korean",
  en: "English",
};

export default function NovelCard({
  novel,
  selected,
  onSelect,
  onEdit,
  onStatus,
  onDelete,
}: {
  novel: NovelSummary;
  selected: boolean;
  onSelect: () => void;
  onEdit: () => void;
  onStatus: (s: NovelStatus) => void;
  onDelete: () => void;
}) {
  const total = novel.chaptersTotal;
  const pct = total > 0 ? Math.round((novel.chaptersDone / total) * 100) : 0;
  const glyph = Array.from(novel.titleSrc)[0] ?? "?";
  return (
    <article
      className={[
        "flex flex-col gap-[14px] p-[18px] rounded-[14px] bg-[var(--tt-panel)] border",
        selected ? "border-[var(--tt-accent)]" : "border-[var(--tt-border)]",
      ].join(" ")}
    >
      <div className="flex gap-[8px] items-start">
        <button
          type="button"
          aria-label={`Show chapters of ${novel.titleEn || novel.titleSrc}`}
          aria-pressed={selected}
          onClick={onSelect}
          className="flex flex-1 min-w-0 gap-[14px] items-start text-left cursor-pointer"
        >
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
          <span className="self-start mt-[2px] px-[8px] py-[2px] rounded-full text-[11px] border border-[var(--tt-border)] text-[var(--tt-muted)]">
            {novelStatusLabels[novel.status]}
          </span>
        </div>
        </button>
        <NovelMenu
          title={novel.titleEn || novel.titleSrc}
          status={novel.status}
          onEdit={onEdit}
          onStatus={onStatus}
          onDelete={onDelete}
        />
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
