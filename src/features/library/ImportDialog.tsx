import { useState } from "react";
import {
  createNovel,
  importFile,
  nextChapterNumber,
  pickImportFile,
  saveRawChapterSplit,
  type ImportedChapter,
  type Lang,
  type NovelSummary,
} from "@/lib/ipc";
import { splitParagraphs } from "./split";

const languages: { value: Lang; label: string }[] = [
  { value: "zh", label: "Chinese (Simplified)" },
  { value: "zhHant", label: "Chinese (Traditional)" },
  { value: "ja", label: "Japanese" },
  { value: "ko", label: "Korean" },
];
const NEW = "new";
const field =
  "w-full px-[12px] py-[9px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]";

export default function ImportDialog({
  novels,
  onDone,
  onCancel,
}: {
  novels: NovelSummary[];
  onDone: (count: number) => void;
  onCancel: () => void;
}) {
  const [tab, setTab] = useState<"file" | "paste">("file");
  const [fileChapters, setFileChapters] = useState<ImportedChapter[] | null>(null);
  const [fileName, setFileName] = useState("");
  const [pasted, setPasted] = useState("");
  const [pasteTitle, setPasteTitle] = useState("");
  const [novelChoice, setNovelChoice] = useState<string>(novels[0] ? String(novels[0].id) : NEW);
  const [newTitle, setNewTitle] = useState("");
  const [newLang, setNewLang] = useState<Lang>("zh");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function chooseFile() {
    setError(null);
    try {
      const path = await pickImportFile();
      if (!path) return;
      const result = await importFile(path);
      setFileChapters(result.chapters);
      setFileName(result.title ?? path.split(/[\\/]/).pop() ?? "");
      if (result.title && !newTitle) setNewTitle(result.title);
    } catch {
      setFileChapters(null);
      setError("Couldn't read that file. Make sure it's a .txt, .docx or .epub file.");
    }
  }

  const pastedParagraphs = splitParagraphs(pasted);
  const chapters: ImportedChapter[] =
    tab === "file"
      ? (fileChapters ?? [])
      : pastedParagraphs.length > 0
        ? [{ title: pasteTitle.trim(), paragraphs: pastedParagraphs }]
        : [];

  async function submit() {
    if (chapters.length === 0) return;
    if (novelChoice === NEW && !newTitle.trim()) {
      setError("Please enter a title for the new novel.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      let novelId: number;
      if (novelChoice === NEW) {
        const n = await createNovel({
          titleSrc: newTitle.trim(),
          titleEn: "",
          sourceLang: newLang,
          site: "",
          bookUrlPrefix: null,
        });
        novelId = n.id;
      } else {
        novelId = Number(novelChoice);
      }
      let number = await nextChapterNumber(novelId);
      for (const c of chapters) {
        await saveRawChapterSplit(novelId, number, c.title, null, c.paragraphs);
        number += 1;
      }
      onDone(chapters.length);
    } catch {
      setError("Couldn't import. Nothing more was added. Please try again.");
      setBusy(false);
    }
  }

  const tabBtn = (t: "file" | "paste", label: string) => (
    <button
      type="button"
      role="tab"
      aria-selected={tab === t}
      onClick={() => setTab(t)}
      className={[
        "px-[14px] py-[7px] rounded-full text-[13px] border",
        tab === t
          ? "bg-[var(--tt-sel)] border-[var(--tt-muted)] text-[var(--tt-text)]"
          : "border-[var(--tt-border)] text-[var(--tt-muted)]",
      ].join(" ")}
    >
      {label}
    </button>
  );

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="import-h"
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        className="w-[520px] max-w-[92vw] max-h-[90vh] overflow-y-auto flex flex-col gap-[14px] p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]"
      >
        <h2 id="import-h" className="text-[18px] font-semibold">
          Import
        </h2>
        <div role="tablist" className="flex gap-[8px]">
          {tabBtn("file", "Open a file")}
          {tabBtn("paste", "Paste text")}
        </div>

        {tab === "file" ? (
          <div className="flex flex-col gap-[8px]">
            <button
              type="button"
              onClick={chooseFile}
              className="self-start px-[14px] py-[9px] rounded-[9px] border border-[var(--tt-border)]"
            >
              Choose a file…
            </button>
            {fileChapters && (
              <p className="text-[13px] text-[var(--tt-muted)]">
                {fileName ? `${fileName}: ` : ""}found{" "}
                {fileChapters.length === 1 ? "1 chapter" : `${fileChapters.length} chapters`}.
              </p>
            )}
          </div>
        ) : (
          <div className="flex flex-col gap-[8px]">
            <label className="flex flex-col gap-[4px] text-[13px]">
              Chapter title (optional)
              <input className={field} value={pasteTitle} onChange={(e) => setPasteTitle(e.target.value)} />
            </label>
            <label className="flex flex-col gap-[4px] text-[13px]">
              Chapter text
              <textarea
                className={field}
                rows={8}
                value={pasted}
                onChange={(e) => setPasted(e.target.value)}
              />
            </label>
            <p className="text-[12px] text-[var(--tt-muted)]">
              {pastedParagraphs.length === 1
                ? "1 paragraph found."
                : `${pastedParagraphs.length} paragraphs found.`}
            </p>
          </div>
        )}

        <label className="flex flex-col gap-[4px] text-[13px]">
          Add to
          <select className={field} value={novelChoice} onChange={(e) => setNovelChoice(e.target.value)}>
            {novels.map((n) => (
              <option key={n.id} value={String(n.id)}>
                {n.titleEn || n.titleSrc}
              </option>
            ))}
            <option value={NEW}>A new novel…</option>
          </select>
        </label>
        {novelChoice === NEW && (
          <div className="flex flex-col gap-[8px]">
            <label className="flex flex-col gap-[4px] text-[13px]">
              Novel title
              <input className={field} value={newTitle} onChange={(e) => setNewTitle(e.target.value)} />
            </label>
            <label className="flex flex-col gap-[4px] text-[13px]">
              Language
              <select className={field} value={newLang} onChange={(e) => setNewLang(e.target.value as Lang)}>
                {languages.map((l) => (
                  <option key={l.value} value={l.value}>
                    {l.label}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}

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
            onClick={submit}
            disabled={busy || chapters.length === 0}
            className="px-[16px] py-[9px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold disabled:opacity-50"
          >
            Import
          </button>
        </div>
      </div>
    </div>
  );
}
