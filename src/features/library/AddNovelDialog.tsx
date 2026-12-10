import { useState, type FormEvent } from "react";
import type { Lang, NewNovel } from "@/lib/ipc";

const options: { value: Lang; label: string }[] = [
  { value: "zh", label: "Chinese (Simplified)" },
  { value: "zhHant", label: "Chinese (Traditional)" },
  { value: "ja", label: "Japanese" },
  { value: "ko", label: "Korean" },
];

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

  const input =
    "w-full px-[12px] py-[9px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]";
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <form
        role="dialog"
        aria-modal="true"
        aria-labelledby="add-novel-h"
        onSubmit={submit}
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        className="w-[420px] max-w-[92vw] flex flex-col gap-[14px] p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]"
      >
        <h2 id="add-novel-h" className="text-[18px] font-semibold">
          Add novel
        </h2>
        <label className="flex flex-col gap-[4px] text-[13px]">
          Source title
          <input className={input} value={titleSrc} autoFocus onChange={(e) => setTitleSrc(e.target.value)} />
        </label>
        <label className="flex flex-col gap-[4px] text-[13px]">
          English title
          <input className={input} value={titleEn} onChange={(e) => setTitleEn(e.target.value)} />
        </label>
        <label className="flex flex-col gap-[4px] text-[13px]">
          Language
          <select className={input} value={sourceLang} onChange={(e) => setSourceLang(e.target.value as Lang)}>
            {options.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-[4px] text-[13px]">
          Site
          <input className={input} value={site} placeholder="For example Qidian" onChange={(e) => setSite(e.target.value)} />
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
