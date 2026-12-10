import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { showView } from "@/lib/ipc";
import type { PostPlan } from "./post";
import { wpCreatePost } from "./wpApi";

const input =
  "w-full px-[12px] py-[9px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]";

export default function PostPreviewDialog({
  plan,
  onCancel,
}: {
  plan: PostPlan;
  onCancel: () => void;
}) {
  const [title, setTitle] = useState(plan.title);
  const [slug, setSlug] = useState(plan.slug ?? "");
  const [category, setCategory] = useState(plan.category ?? "");
  const [tags, setTags] = useState(plan.tags.join(", "));
  const [chapterType, setChapterType] = useState(plan.chapterType);
  const [number, setNumber] = useState(String(plan.chapterNumber));
  const [part, setPart] = useState(plan.chapterPart === null ? "" : String(plan.chapterPart));
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const navigate = useNavigate();

  async function create() {
    setBusy(true);
    setError(null);
    const n = Number(number);
    const p = part.trim() === "" ? null : Number(part);
    const edited: PostPlan = {
      ...plan,
      title: title.trim(),
      slug: slug.trim() || null,
      category: category.trim() || null,
      tags: tags.split(",").map((t) => t.trim()).filter(Boolean),
      chapterType: chapterType.trim(),
      chapterNumber: Number.isFinite(n) ? n : plan.chapterNumber,
      chapterPart: p !== null && Number.isFinite(p) && p >= 1 ? p : null,
    };
    try {
      await wpCreatePost(edited);
      await showView("browse");
      navigate("/browse");
    } catch (e) {
      setError(
        typeof e === "string" && e
          ? e
          : "Couldn't start the post. Check the site address in Settings and try again."
      );
      setBusy(false);
    }
  }

  const label = "flex flex-col gap-[4px] text-[13px]";
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="post-preview-h"
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        className="w-[560px] max-w-[94vw] max-h-[92vh] overflow-y-auto flex flex-col gap-[12px] p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]"
      >
        <h2 id="post-preview-h" className="text-[18px] font-semibold">
          Create new post
        </h2>
        <label className={label}>
          Title
          <input className={input} value={title} onChange={(e) => setTitle(e.target.value)} />
        </label>
        <label className={label}>
          Slug
          <input className={input} value={slug} onChange={(e) => setSlug(e.target.value)} />
        </label>
        <label className={label}>
          Category
          <input className={input} value={category} onChange={(e) => setCategory(e.target.value)} />
        </label>
        <label className={label}>
          Tags
          <input className={input} value={tags} onChange={(e) => setTags(e.target.value)} />
          <span className="text-[12px] text-[var(--tt-muted)]">Separate tags with commas.</span>
        </label>
        <div className="grid grid-cols-3 gap-[10px]">
          <label className={label}>
            Chapter type
            <input className={input} value={chapterType} onChange={(e) => setChapterType(e.target.value)} />
          </label>
          <label className={label}>
            Chapter number
            <input className={input} value={number} onChange={(e) => setNumber(e.target.value)} />
          </label>
          <label className={label}>
            Chapter part
            <input className={input} value={part} onChange={(e) => setPart(e.target.value)} />
          </label>
        </div>
        {plan.notes.length > 0 && (
          <ul className="list-disc pl-[18px] text-[13px] text-[var(--tt-muted)]">
            {plan.notes.map((n) => (
              <li key={n}>{n}</li>
            ))}
          </ul>
        )}
        <div className={label}>
          Content preview
          <pre
            aria-label="Content preview"
            className="whitespace-pre-wrap text-[13px] p-[10px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-muted)]"
          >
            {plan.content.slice(0, 300)}
            {plan.content.length > 300 ? "…" : ""}
          </pre>
        </div>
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
            type="button"
            disabled={busy}
            onClick={create}
            className="px-[16px] py-[9px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold disabled:opacity-50"
          >
            Create post
          </button>
        </div>
      </div>
    </div>
  );
}
