import { useState, type FormEvent } from "react";
import Modal, { Field, ModalActions } from "@/components/Modal";
import { hintClass, inputClass } from "@/lib/ui";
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

  return (
    <Modal as="form" onSubmit={submit} labelledBy="edit-novel-h" onCancel={onCancel}>
      <h2 id="edit-novel-h" className="text-[18px] font-semibold">
        Edit novel
      </h2>
      <Field label="English title">
        <input className={inputClass} value={titleEn} autoFocus onChange={(e) => setTitleEn(e.target.value)} />
      </Field>
      <Field label="Acronym">
        <input className={inputClass} value={acronym} onChange={(e) => setAcronym(e.target.value)} />
        <span className={hintClass}>Used in post slugs, like tcsay.</span>
      </Field>
      <Field label="WordPress category">
        <input className={inputClass} value={wpCategory} onChange={(e) => setWpCategory(e.target.value)} />
      </Field>
      <Field label="Tags">
        <input className={inputClass} value={tags} onChange={(e) => setTags(e.target.value)} />
        <span className={hintClass}>Separate tags with commas.</span>
      </Field>
      <Field label="Chapter type">
        <input className={inputClass} value={chapterType} onChange={(e) => setChapterType(e.target.value)} />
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
