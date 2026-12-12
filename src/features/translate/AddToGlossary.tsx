import { useEffect, useRef, useState, type RefObject } from "react";
import {
  addGlossaryTerm,
  guessTermSource,
  listNovels,
  type Chapter,
  type NewTerm,
  type NovelSummary,
  type Paragraph,
} from "@/lib/ipc";
import TermDialog from "@/features/glossary/TermDialog";
import { GLOSSARY_CHANGED } from "@/features/glossary/useGlossary";
import { hintClass } from "@/lib/ui";

/** The text the user has selected inside an engine card's output or the draft box ("" when none). */
export function usePanelSelection(
  root: RefObject<HTMLElement | null>,
  draftBox: RefObject<HTMLTextAreaElement | null>
): { picked: string; fromDraft: () => void } {
  const [picked, setPicked] = useState("");

  const read = () => {
    const ta = draftBox.current;
    if (ta && document.activeElement === ta) {
      setPicked(ta.value.slice(ta.selectionStart, ta.selectionEnd).trim());
      return;
    }
    const sel = window.getSelection();
    const anchor = sel?.anchorNode;
    const el = anchor instanceof Element ? anchor : anchor?.parentElement;
    const inside = !!el && !!root.current?.contains(el) && !!el.closest("[data-engine-output]");
    setPicked(inside && sel ? sel.toString().trim() : "");
  };

  useEffect(() => {
    document.addEventListener("selectionchange", read);
    return () => document.removeEventListener("selectionchange", read);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return { picked, fromDraft: read };
}

/** "Add to glossary" button plus the dialog it opens. */
export default function AddToGlossary({
  chapter,
  selected,
  picked,
}: {
  chapter: Chapter;
  selected: Paragraph[];
  picked: string;
}) {
  const [busy, setBusy] = useState(false);
  const [dialog, setDialog] = useState<{ target: string; source: string; novels: NovelSummary[] } | null>(null);
  const [done, setDone] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const sourceText = selected.map((p) => p.text).join("\n");

  async function open() {
    const target = picked;
    if (!target) return;
    setBusy(true);
    try {
      const [guess, novels] = await Promise.all([
        guessTermSource(target, sourceText).catch(() => null),
        listNovels().catch(() => [] as NovelSummary[]),
      ]);
      setDialog({ target, source: guess ?? "", novels });
    } finally {
      setBusy(false);
    }
  }

  async function save(term: NewTerm, scope: number | null) {
    await addGlossaryTerm(scope, term);
    window.dispatchEvent(new Event(GLOSSARY_CHANGED));
    setDialog(null);
    setDone(true);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setDone(false), 3000);
  }

  return (
    <>
      <button
        type="button"
        disabled={!picked || busy}
        title={picked ? undefined : "Select some of the translation first"}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => void open()}
        className="px-[10px] py-[4px] rounded-[6px] border border-[var(--tt-border)] text-[12px] disabled:opacity-40"
      >
        {busy ? "Finding the Chinese…" : "Add to glossary"}
      </button>
      <span role="status" className="sr-only">
        {done ? "Added to glossary" : ""}
      </span>
      {done && <span className="text-[12px] text-[var(--tt-muted)]" aria-hidden>Added to glossary</span>}
      {dialog && (
        <TermDialog
          initial={{ source: dialog.source, target: dialog.target }}
          novels={dialog.novels}
          initialScope={chapter.novelId}
          onSave={save}
          onCancel={() => setDialog(null)}
          extra={(setSource) => (
            <div className="flex flex-col gap-[4px]">
              <span className={hintClass}>Select the Chinese for this term here to fill it in</span>
              <div
                data-testid="term-source-box"
                onMouseUp={(e) => {
                  const s = window.getSelection()?.toString().trim();
                  if (s && e.currentTarget.contains(window.getSelection()?.anchorNode ?? null)) setSource(s);
                }}
                className="max-h-[140px] overflow-y-auto whitespace-pre-wrap p-[8px] rounded-[8px] border border-[var(--tt-border)] text-[14px] leading-[1.6]"
              >
                {sourceText}
              </div>
            </div>
          )}
        />
      )}
    </>
  );
}
