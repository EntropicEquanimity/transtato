import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { getSetting, setSetting, showView, tabNew } from "@/lib/ipc";
import { isPostMode, POST_MODE_KEY, type PostMode, type PostPlan } from "./post";
import { fillNotice, onWpFillResult, wpCreatePost, type FillNotice, type FillResult } from "./wpApi";

const MODES: { value: PostMode; label: string; hint: string }[] = [
  { value: "open", label: "Open it to check", hint: "Opens the post in a tab. Nothing is saved until you save it." },
  { value: "draft", label: "Save a draft quietly", hint: "Saves it as a draft on WordPress. No tab opens." },
  { value: "draftOpen", label: "Save a draft and open it", hint: "Saves it as a draft, then opens it in a tab." },
];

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
  const [mode, setMode] = useState<PostMode>("open");
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<(FillNotice & { goToBrowse?: boolean }) | null>(null);
  const stopListening = useRef<(() => void) | null>(null);
  const navigate = useNavigate();

  useEffect(() => {
    getSetting<string>(POST_MODE_KEY, "open")
      .then((v) => setMode(isPostMode(v) ? v : "open"))
      .catch(() => {});
    return () => stopListening.current?.();
  }, []);

  function chooseMode(m: PostMode) {
    setMode(m);
    setSetting(POST_MODE_KEY, m).catch(() => {});
  }

  async function goToBrowse() {
    await showView("browse");
    navigate("/browse");
  }

  async function openInTab(url: string) {
    try {
      await tabNew(url, false);
      await goToBrowse();
    } catch {
      setError("Couldn't open it in a tab.");
    }
  }

  function onResult(r: FillResult) {
    stopListening.current?.();
    stopListening.current = null;
    setSaving(false);
    setBusy(false);
    const n = fillNotice(r);
    if (r.mode === "draftOpen" && r.saved) {
      // The draft is already open in a new tab.
      if (r.missing.length === 0) {
        goToBrowse().catch(() => {});
        return;
      }
      setNotice({ ...n, action: undefined, goToBrowse: true });
      return;
    }
    setNotice(n);
  }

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
      mode,
    };
    setNotice(null);
    if (mode !== "open") {
      // Listen before starting, so a quick result isn't missed.
      stopListening.current?.();
      stopListening.current = await onWpFillResult(onResult);
    }
    try {
      await wpCreatePost(edited);
      if (mode === "open") {
        await goToBrowse();
      } else {
        setSaving(true);
      }
    } catch (e) {
      stopListening.current?.();
      stopListening.current = null;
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
        <fieldset className="flex flex-col gap-[6px] text-[13px]">
          <legend className="mb-[4px]">When I create the post</legend>
          {MODES.map((m) => (
            <label key={m.value} className="flex items-start gap-[8px] cursor-pointer">
              <input
                type="radio"
                name="wp-post-mode"
                value={m.value}
                checked={mode === m.value}
                disabled={busy}
                onChange={() => chooseMode(m.value)}
                aria-describedby={`wp-post-mode-${m.value}`}
                className="mt-[3px]"
              />
              <span className="flex flex-col">
                <span>{m.label}</span>
                <span id={`wp-post-mode-${m.value}`} className="text-[12px] text-[var(--tt-muted)]">
                  {m.hint}
                </span>
              </span>
            </label>
          ))}
        </fieldset>
        {saving && (
          <p role="status" className="text-[13px] text-[var(--tt-muted)]">
            Saving the draft to WordPress…
          </p>
        )}
        {notice && (
          <div
            role={notice.ok ? "status" : "alert"}
            aria-label={notice.heading}
            className="flex flex-col gap-[6px] p-[10px] rounded-[9px] border border-[var(--tt-border)] text-[13px]"
          >
            <strong>{notice.heading}</strong>
            <span className="text-[var(--tt-muted)]">{notice.detail}</span>
            {(notice.action || notice.goToBrowse) && (
              <div>
                <button
                  type="button"
                  onClick={() =>
                    notice.action ? openInTab(notice.action.url) : goToBrowse().catch(() => {})
                  }
                  className="px-[12px] py-[6px] rounded-[9px] border border-[var(--tt-border)]"
                >
                  {notice.action ? notice.action.label : "Go to the draft"}
                </button>
              </div>
            )}
          </div>
        )}
        {error && (
          <p role="alert" className="text-[13px] text-[var(--tt-muted)]">
            {error}
          </p>
        )}
        <div className="flex justify-end gap-[10px]">
          <button
            type="button"
            onClick={onCancel}
            disabled={saving}
            className="px-[16px] py-[9px] rounded-[9px] border border-[var(--tt-border)] disabled:opacity-50"
          >
            {notice ? "Close" : "Cancel"}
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
