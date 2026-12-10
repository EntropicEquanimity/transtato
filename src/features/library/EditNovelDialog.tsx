import { useState, type FormEvent } from "react";
import type { NovelPatch, NovelSummary } from "@/lib/ipc";

export default function EditNovelDialog({
  novel,
  onSave,
  onCancel,
}: {
  novel: NovelSummary;
  onSave: (patch: NovelPatch) => Promise<void>;
  onCancel: () => void;
}) {
  const [titleEn, setTitleEn] = useState(novel.titleEn);
  const [acronym, setAcronym] = useState(novel.acronym);
  const [wpCategory, setWpCategory] = useState(novel.wpCategory);
  const [tags, setTags] = useState(novel.wpTags.join(", "));
  const [chapterType, setChapterType] = useState(novel.chapterType || "Chapter");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await onSave({
        titleEn: titleEn.trim(),
        acronym: acronym.trim(),
        wpCategory: wpCategory.trim(),
        wpTags: tags
          .split(",")
          .map((t) => t.trim())
          .filter(Boolean),
        chapterType: chapterType.trim() || "Chapter",
      });
    } catch {
      setError("Could not save the changes. Please try again.");
      setBusy(false);
    }
  }

  const input =
    "w-full px-[12px] py-[9px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]";
  const hint = "text-[12px] text-[var(--tt-muted)]";
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <form
        role="dialog"
        aria-modal="true"
        aria-labelledby="edit-novel-h"
        onSubmit={submit}
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        className="w-[420px] max-w-[92vw] flex flex-col gap-[14px] p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]"
      >
        <h2 id="edit-novel-h" className="text-[18px] font-semibold">
          Edit novel
        </h2>
        <label className="flex flex-col gap-[4px] text-[13px]">
          English title
          <input className={input} value={titleEn} autoFocus onChange={(e) => setTitleEn(e.target.value)} />
        </label>
        <label className="flex flex-col gap-[4px] text-[13px]">
          Acronym
          <input className={input} value={acronym} onChange={(e) => setAcronym(e.target.value)} />
          <span className={hint}>Used in post slugs, like tcsay.</span>
        </label>
        <label className="flex flex-col gap-[4px] text-[13px]">
          WordPress category
          <input className={input} value={wpCategory} onChange={(e) => setWpCategory(e.target.value)} />
        </label>
        <label className="flex flex-col gap-[4px] text-[13px]">
          Tags
          <input className={input} value={tags} onChange={(e) => setTags(e.target.value)} />
          <span className={hint}>Separate tags with commas.</span>
        </label>
        <label className="flex flex-col gap-[4px] text-[13px]">
          Chapter type
          <input className={input} value={chapterType} onChange={(e) => setChapterType(e.target.value)} />
        </label>
        {error && (
          <p role="alert" className="text-[13px] text-[var(--tt-muted)]">
            {error}
          </p>
        )}
        <div className="flex justify-end gap-[10px]">
          <button type="button" onClick={onCancel} className="px-[16px] py-[9px] rounded-[9px] border border-[var(--tt-border)]">
            Cancel
          </button>
          <button
            type="submit"
            disabled={busy}
            className="px-[16px] py-[9px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold"
          >
            Save
          </button>
        </div>
      </form>
    </div>
  );
}
