import { useState, type FormEvent, type ReactNode } from "react";
import type { NewTerm, NovelSummary } from "@/lib/ipc";
import Modal, { Field, ModalActions } from "@/components/Modal";
import { dimWhenDisabled, hintClass, inputClass, primaryButtonClass } from "@/lib/ui";
import CategorySelect, { useCategories } from "./CategorySelect";

export const GLOBAL_SCOPE = "global";
const emptyTerm: NewTerm = { source: "", target: "", notes: "", category: "", gender: "", details: "", chapters: "" };
const errText = (e: unknown, fallback: string) => (e as { message?: string } | null)?.message || fallback;

export type TermDialogProps = {
  /** Fields to start with (for a new term this can be just a source/target prefill). */
  initial?: Partial<NewTerm> | null;
  /** True when changing an existing term (the title reads "Edit term"). */
  editing?: boolean;
  /** The novels offered in "Applies to". */
  novels: NovelSummary[];
  /** The scope to start on: a novel id, or null for all novels (global). */
  initialScope: number | null;
  /** Categories already used in the glossary being shown; they join the dropdown. */
  usedCategories?: string[];
  /** Called with the cleaned fields and the chosen scope. Throw to show an error and stay open. */
  onSave: (term: NewTerm, scope: number | null) => Promise<void>;
  onCancel: () => void;
  /** Optional content shown above the fields. It gets a function that fills the Source field. */
  extra?: (setSource: (source: string) => void) => ReactNode;
};

/** The Add/Edit term form. */
export default function TermDialog({
  initial = null,
  editing = false,
  novels,
  initialScope,
  usedCategories = [],
  onSave,
  onCancel,
  extra,
}: TermDialogProps) {
  const [term, setTerm] = useState<NewTerm>({ ...emptyTerm, ...initial });
  const [scope, setScope] = useState<number | null>(initialScope);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const cats = useCategories(usedCategories);
  const set = (k: keyof NewTerm) => (e: { target: { value: string } }) =>
    setTerm((t) => ({ ...t, [k]: e.target.value }));

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await onSave(term, scope);
    } catch (err) {
      setError(errText(err, "Couldn't save that term."));
      setBusy(false);
    }
  }

  return (
    <Modal as="form" onSubmit={(e) => void submit(e)} onCancel={onCancel} labelledBy="term-h">
      <h2 id="term-h" className="text-[17px] font-semibold">
        {editing ? "Edit term" : "Add term"}
      </h2>
      {extra?.((source) => setTerm((t) => ({ ...t, source })))}
      <div className="flex flex-col gap-[2px]">
        <Field label="Source">
          <input className={inputClass} value={term.source} onChange={set("source")} autoFocus />
        </Field>
        <span className={hintClass}>Separate other spellings with /</span>
      </div>
      <div className="flex flex-col gap-[2px]">
        <Field label="English">
          <input className={inputClass} value={term.target} onChange={set("target")} />
        </Field>
        <span className={hintClass}>Put other acceptable wordings after a /</span>
      </div>
      <Field label="Applies to">
        <select
          className={inputClass}
          value={scope === null ? GLOBAL_SCOPE : String(scope)}
          onChange={(e) => setScope(e.target.value === GLOBAL_SCOPE ? null : Number(e.target.value))}
        >
          <option value={GLOBAL_SCOPE}>All novels (global)</option>
          {novels.map((n) => (
            <option key={n.id} value={String(n.id)}>
              {n.titleEn || n.titleSrc}
            </option>
          ))}
        </select>
      </Field>
      <Field label="Notes">
        <input className={inputClass} value={term.notes} onChange={set("notes")} />
      </Field>
      <Field label="Details">
        <input className={inputClass} value={term.details} onChange={set("details")} />
      </Field>
      <Field label="Chapters">
        <input className={inputClass} value={term.chapters} onChange={set("chapters")} />
      </Field>
      <div className="flex flex-col gap-[4px] text-[13px]">
        <span>Category</span>
        <CategorySelect
          value={term.category}
          onChange={(category) => setTerm((t) => ({ ...t, category }))}
          options={cats.options}
          onAdd={cats.add}
        />
      </div>
      <Field label="Gender">
        <input className={inputClass} value={term.gender} onChange={set("gender")} />
      </Field>
      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-ink)]">
          {error}
        </p>
      )}
      <ModalActions
        onCancel={onCancel}
        primaryLabel="Save"
        primaryDisabled={busy || !term.source.trim() || !term.target.trim()}
        primaryClass={`${primaryButtonClass} ${dimWhenDisabled}`}
      />
    </Modal>
  );
}
