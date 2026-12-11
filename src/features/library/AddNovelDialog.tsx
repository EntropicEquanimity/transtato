import { useState, type FormEvent } from "react";
import Modal, { Field, ModalActions } from "@/components/Modal";
import type { Lang, NewNovel } from "@/lib/ipc";
import { SOURCE_LANG_OPTIONS } from "@/lib/langs";
import { inputClass } from "@/lib/ui";

export default function AddNovelDialog({
  onSave,
  onCancel,
}: {
  onSave: (novel: NewNovel) => Promise<void>;
  onCancel: () => void;
}) {
  const [titleSrc, setTitleSrc] = useState("");
  const [titleEn, setTitleEn] = useState("");
  const [sourceLang, setSourceLang] = useState<Lang>("zh");
  const [site, setSite] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!titleSrc.trim()) {
      setError("Please enter the novel's title in its original language.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await onSave({
        titleSrc: titleSrc.trim(),
        titleEn: titleEn.trim(),
        sourceLang,
        site: site.trim(),
        bookUrlPrefix: null,
      });
    } catch {
      setError("Could not save the novel. Please try again.");
      setBusy(false);
    }
  }

  return (
    <Modal as="form" onSubmit={submit} labelledBy="add-novel-h" onCancel={onCancel}>
      <h2 id="add-novel-h" className="text-[18px] font-semibold">
        Add novel
      </h2>
      <Field label="Source title">
        <input className={inputClass} value={titleSrc} autoFocus onChange={(e) => setTitleSrc(e.target.value)} />
      </Field>
      <Field label="English title">
        <input className={inputClass} value={titleEn} onChange={(e) => setTitleEn(e.target.value)} />
      </Field>
      <Field label="Language">
        <select className={inputClass} value={sourceLang} onChange={(e) => setSourceLang(e.target.value as Lang)}>
          {SOURCE_LANG_OPTIONS.map((o) => (
            <option key={o.value} value={o.value}>
              {o.label}
            </option>
          ))}
        </select>
      </Field>
      <Field label="Site">
        <input className={inputClass} value={site} placeholder="For example Qidian" onChange={(e) => setSite(e.target.value)} />
      </Field>
      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-muted)]">
          {error}
        </p>
      )}
      <ModalActions onCancel={onCancel} primaryLabel="Save" primaryDisabled={busy} />
    </Modal>
  );
}
