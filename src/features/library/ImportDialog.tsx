import { useState } from "react";
import Modal, { Field, ModalActions } from "@/components/Modal";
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
import { SOURCE_LANG_OPTIONS } from "@/lib/langs";
import { dimWhenDisabled, hintClass, inputClass, primaryButtonClass } from "@/lib/ui";
import { splitParagraphs } from "./split";

const NEW = "new";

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
    <Modal
    labelledBy="import-h"
    onCancel={onCancel}
    width="w-[520px] max-w-[92vw] max-h-[90vh] overflow-y-auto gap-[14px]"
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
          <Field label="Chapter title (optional)">
            <input className={inputClass} value={pasteTitle} onChange={(e) => setPasteTitle(e.target.value)} />
          </Field>
          <Field label="Chapter text">
            <textarea
              className={inputClass}
              rows={8}
              value={pasted}
              onChange={(e) => setPasted(e.target.value)}
            />
          </Field>
          <p className={hintClass}>
            {pastedParagraphs.length === 1
              ? "1 paragraph found."
              : `${pastedParagraphs.length} paragraphs found.`}
          </p>
        </div>
      )}

      <Field label="Add to">
        <select className={inputClass} value={novelChoice} onChange={(e) => setNovelChoice(e.target.value)}>
          {novels.map((n) => (
            <option key={n.id} value={String(n.id)}>
              {n.titleEn || n.titleSrc}
            </option>
          ))}
          <option value={NEW}>A new novel…</option>
        </select>
      </Field>
      {novelChoice === NEW && (
        <div className="flex flex-col gap-[8px]">
          <Field label="Novel title">
            <input className={inputClass} value={newTitle} onChange={(e) => setNewTitle(e.target.value)} />
          </Field>
          <Field label="Language">
            <select className={inputClass} value={newLang} onChange={(e) => setNewLang(e.target.value as Lang)}>
              {SOURCE_LANG_OPTIONS.map((l) => (
                <option key={l.value} value={l.value}>
                  {l.label}
                </option>
              ))}
            </select>
          </Field>
        </div>
      )}

      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-muted)]">
          {error}
        </p>
      )}
      <ModalActions
        onCancel={onCancel}
        primaryLabel="Import"
        onPrimary={submit}
        primaryDisabled={busy || chapters.length === 0}
        primaryClass={`${primaryButtonClass} ${dimWhenDisabled}`}
      />
    </Modal>
  );
}
