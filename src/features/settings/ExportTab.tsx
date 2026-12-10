import { useEffect, useState } from "react";
import { getSetting, setSetting, type ExportFormat, type ExportMode } from "@/lib/ipc";

const formats: { id: ExportFormat; label: string }[] = [
  { id: "docx", label: ".docx" },
  { id: "txt", label: ".txt" },
  { id: "md", label: ".md" },
];

const base = "Ch12 - Twenty Years";

export function exampleNames(mode: ExportMode, format: ExportFormat): string[] {
  if (mode === "oneFile") return [`${base}.${format}`];
  return ["raw", "draft", "Google Translate", "DeepL"].map((s) => `${base} - ${s}.${format}`);
}

const modes: { id: ExportMode; name: string; desc: string }[] = [
  {
    id: "oneFile",
    name: "Everything in one file",
    desc: "The raw chapter and every translation, one after another, in a single file.",
  },
  {
    id: "split",
    name: "Separate files",
    desc: "One file for each translation, and the raw chapter in its own file.",
  },
];

export default function ExportTab() {
  const [mode, setMode] = useState<ExportMode>("oneFile");
  const [format, setFormat] = useState<ExportFormat>("docx");
  const [splitLimit, setSplitLimit] = useState(4000);
  const [reopen, setReopen] = useState(true);

  useEffect(() => {
    getSetting<ExportMode>("exportMode", "oneFile").then(setMode);
    getSetting<ExportFormat>("exportFormat", "docx").then(setFormat);
    getSetting<number>("splitLimit", 4000).then(setSplitLimit);
    getSetting<boolean>("reopenLastChapter", true).then(setReopen);
  }, []);

  function chooseMode(m: ExportMode) {
    setMode(m);
    setSetting("exportMode", m).catch(() => {});
  }
  function chooseFormat(f: ExportFormat) {
    setFormat(f);
    setSetting("exportFormat", f).catch(() => {});
  }

  function chooseSplitLimit(raw: string) {
    const n = Math.max(0, Math.floor(Number(raw) || 0));
    setSplitLimit(n);
    setSetting("splitLimit", n).catch(() => {});
  }

  function chooseReopen(on: boolean) {
    setReopen(on);
    setSetting("reopenLastChapter", on).catch(() => {});
  }

  return (
    <div className="max-w-[760px] flex flex-col gap-[18px]">
      <p className="text-[13px] text-[var(--tt-muted)]">How chapters are saved when you press Export.</p>
      <div data-tour="export-modes" className="grid grid-cols-2 gap-[12px]">
        {modes.map((m) => (
          <button
            key={m.id}
            type="button"
            aria-pressed={mode === m.id}
            onClick={() => chooseMode(m.id)}
            className={`text-left p-[16px] rounded-[12px] bg-[var(--tt-panel)] flex flex-col gap-[8px] ${
              mode === m.id ? "border-2 border-[var(--tt-accent)]" : "border border-[var(--tt-border)]"
            }`}
          >
            <span className="text-[14px] font-semibold">{m.name}</span>
            <span className="text-[13px] text-[var(--tt-muted)] leading-[1.5]">{m.desc}</span>
            <span
              data-testid={`examples-${m.id}`}
              className="font-mono text-[12px] text-[var(--tt-ink)] whitespace-pre-line leading-[1.7]"
            >
              {exampleNames(m.id, format).join("\n")}
            </span>
          </button>
        ))}
      </div>
      <div>
        <div className="text-[13px] font-medium mb-[8px]">File type</div>
        <div role="group" aria-label="File type" data-tour="export-format" className="flex gap-[8px]">
          {formats.map((f) => (
            <button
              key={f.id}
              type="button"
              aria-pressed={format === f.id}
              onClick={() => chooseFormat(f.id)}
              className={`px-[14px] py-[7px] rounded-full text-[13px] border ${
                format === f.id
                  ? "bg-[var(--tt-accent)] border-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold"
                  : "border-[var(--tt-border)]"
              }`}
            >
              {f.label}
            </button>
          ))}
        </div>
      </div>
      <label className="flex items-center gap-[8px] text-[13px]">
        Split chapters longer than
        <input
          type="number"
          min={0}
          aria-label="Split chapters longer than"
          value={splitLimit}
          onChange={(e) => chooseSplitLimit(e.target.value)}
          className="w-[90px] px-[10px] py-[6px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]"
        />
        characters (0 = never)
      </label>
      <section className="flex flex-col gap-[6px] pt-[10px] border-t border-[var(--tt-border)]">
        <h2 className="text-[15px] font-semibold">Translate page</h2>
        <label className="flex items-center gap-[8px] text-[13px]">
          <input
            type="checkbox"
            checked={reopen}
            onChange={(e) => chooseReopen(e.target.checked)}
          />
          Reopen the last chapter
        </label>
        <p className="text-[12px] text-[var(--tt-muted)]">
          When on, Translate opens the chapter you worked on last instead of asking you to pick one.
        </p>
      </section>
    </div>
  );
}
