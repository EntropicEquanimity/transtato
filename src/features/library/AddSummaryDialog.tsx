import { useEffect, useState } from "react";
import Modal, { Field, ModalActions } from "@/components/Modal";
import { getChapter, getSummary, saveSummary } from "@/lib/ipc";
import { hintClass, inputClass } from "@/lib/ui";
import { splitParagraphs } from "./split";

export default function AddSummaryDialog({
  novelId,
  hasSummary,
  onDone,
  onCancel,
}: {
  novelId: number;
  hasSummary: boolean;
  onDone: () => void;
  onCancel: () => void;
}) {
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(hasSummary);
  const paragraphs = splitParagraphs(text);

  useEffect(() => {
    if (!hasSummary) return;
    let live = true;
    (async () => {
      try {
        const s = await getSummary(novelId);
        if (s) {
          const d = await getChapter(s.id);
          if (live) {
            setTitle(d.chapter.titleSrc);
            setText(d.paragraphs.map((p) => p.text).join("\n\n"));
          }
        }
      } catch {
        if (live) setError("Couldn't load the current summary text.");
      } finally {
        if (live) setLoading(false);
      }
    })();
    return () => {
      live = false;
    };
  }, [novelId, hasSummary]);

  async function submit() {
    if (paragraphs.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      await saveSummary(novelId, title.trim(), paragraphs);
      onDone();
    } catch {
      setError("Couldn't save the summary. Please try again.");
      setBusy(false);
    }
  }

  return (
    <Modal
      labelledBy="summary-h"
      onCancel={onCancel}
      width="w-[520px] max-w-[92vw] max-h-[90vh] overflow-y-auto gap-[14px]"
    >
      <h2 id="summary-h" className="text-[18px] font-semibold">
        {hasSummary ? "Edit summary text" : "Add summary"}
      </h2>
      <Field label="Summary title (optional)">
        <input className={inputClass} value={title} disabled={loading} onChange={(e) => setTitle(e.target.value)} />
      </Field>
      <Field label="Summary text">
        <textarea className={inputClass} rows={10} value={text} disabled={loading} onChange={(e) => setText(e.target.value)} />
      </Field>
      <p className={hintClass}>
        Describe the novel, then add the author's notes below it, separated by a line of your own.
      </p>
      {hasSummary && (
        <p className={hintClass}>Saving replaces the text and keeps matching drafts.</p>
      )}
      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-muted)]">
          {error}
        </p>
      )}
      <ModalActions
        onCancel={onCancel}
        primaryLabel="Save"
        onPrimary={submit}
        primaryDisabled={loading || busy || paragraphs.length === 0}
      />
    </Modal>
  );
}
