import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import Modal, { Field, ModalActions } from "@/components/Modal";
import { getSetting, setSetting, showView, tabNew } from "@/lib/ipc";
import { buttonClass, dimWhenDisabled, hintClass, inputClass, primaryButtonClass } from "@/lib/ui";
import { isPostMode, POST_MODE_KEY, type PostMode, type PostPlan } from "./post";
import { fillNotice, onWpFillResult, wpCreatePost, type FillNotice, type FillResult } from "./wpApi";

const MODES: { value: PostMode; label: string; hint: string }[] = [
  { value: "open", label: "Open it to check", hint: "Opens the post in a tab. Nothing is saved until you save it." },
  { value: "draft", label: "Save a draft quietly", hint: "Saves it as a draft on WordPress. No tab opens." },
  { value: "draftOpen", label: "Save a draft and open it", hint: "Saves it as a draft, then opens it in a tab." },
];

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
  const [number, setNumber] = useState(plan.chapterNumber === null ? "" : String(plan.chapterNumber));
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
      chapterNumber: plan.chapterNumber === null ? null : Number.isFinite(n) ? n : plan.chapterNumber,
      chapterPart: plan.chapterNumber !== null && p !== null && Number.isFinite(p) && p >= 1 ? p : null,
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
    <Modal
    labelledBy="post-preview-h"
    onCancel={onCancel}
    width="w-[560px] max-w-[94vw] max-h-[92vh] overflow-y-auto gap-[12px]"
  >
      <h2 id="post-preview-h" className="text-[18px] font-semibold">
        Create new post
      </h2>
      <Field label="Title" className={label}>
        <input className={inputClass} value={title} onChange={(e) => setTitle(e.target.value)} />
      </Field>
      <Field label="Slug" className={label}>
        <input className={inputClass} value={slug} onChange={(e) => setSlug(e.target.value)} />
      </Field>
      <Field label="Category" className={label}>
        <input className={inputClass} value={category} onChange={(e) => setCategory(e.target.value)} />
      </Field>
      <Field label="Tags" className={label}>
        <input className={inputClass} value={tags} onChange={(e) => setTags(e.target.value)} />
        <span className={hintClass}>Separate tags with commas.</span>
      </Field>
      <div className={`grid gap-[10px] ${plan.chapterNumber === null ? "grid-cols-1" : "grid-cols-3"}`}>
        <Field label="Chapter type" className={label}>
          <input className={inputClass} value={chapterType} onChange={(e) => setChapterType(e.target.value)} />
        </Field>
        {plan.chapterNumber !== null && (
          <>
            <Field label="Chapter number" className={label}>
              <input className={inputClass} value={number} onChange={(e) => setNumber(e.target.value)} />
            </Field>
            <Field label="Chapter part" className={label}>
              <input className={inputClass} value={part} onChange={(e) => setPart(e.target.value)} />
            </Field>
          </>
        )}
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
      <ModalActions
        onCancel={onCancel}
        cancelLabel={notice ? "Close" : "Cancel"}
        cancelDisabled={saving}
        cancelClass={`${buttonClass} ${dimWhenDisabled}`}
        primaryLabel="Create post"
        onPrimary={create}
        primaryDisabled={busy}
        primaryClass={`${primaryButtonClass} ${dimWhenDisabled}`}
      />
    </Modal>
  );
}
