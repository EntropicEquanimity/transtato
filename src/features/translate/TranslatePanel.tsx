import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  getSetting,
  saveDrafts,
  setChapterStatus,
  type Chapter,
  type EngineInfo,
  type Paragraph,
} from "@/lib/ipc";
import { listEnabledEngines } from "@/lib/engines";
import { diffHighlights, type Segment } from "@/lib/diff";
import GoogleNotice from "@/features/onboarding/GoogleNotice";
import EngineCard from "./EngineCard";
import { useTranslation } from "./useTranslation";
import FormatToolbar from "./FormatToolbar";
import { planDraft, prefillDraft } from "./draftPlan";
import AddToGlossary, { usePanelSelection } from "./AddToGlossary";
import { applyFormat, shortcutKind, type FormatKind } from "./format";

export default function TranslatePanel({
  chapter,
  selected,
  onInserted,
  onClose,
}: {
  chapter: Chapter;
  selected: Paragraph[];
  onInserted: () => void;
  onClose: () => void;
}) {
  const [engines, setEngines] = useState<EngineInfo[] | null>(null);
  const [n, setN] = useState(1);
  const [highlights, setHighlights] = useState(true);
  const [noticeOk, setNoticeOk] = useState(false);
  const [draft, setDraft] = useState(() => prefillDraft(selected));
  const prefilled = useRef(draft);
  const [selectionMoved, setSelectionMoved] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  const pendingSel = useRef<{ start: number; end: number } | null>(null);
  const [usedEngine, setUsedEngine] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [ask, setAsk] = useState<{ blocks: number; all: string } | null>(null);
  const { results, request, startError } = useTranslation();
  const root = useRef<HTMLElement>(null);
  const { picked, fromDraft } = usePanelSelection(root, box);

  useEffect(() => {
    let live = true;
    (async () => {
      try {
        const [list, shown, hl] = await Promise.all([
          listEnabledEngines(),
          getSetting<number>("enginesShown", 1),
          getSetting<boolean>("diffHighlights", true),
        ]);
        if (!live) return;
        setHighlights(hl);
        setN(Math.min(4, Math.max(1, shown)));
        setEngines(list);
      } catch {
        if (live) setEngines([]);
      }
    })();
    return () => {
      live = false;
    };
  }, []);

  const cards = useMemo(() => (engines ?? []).slice(0, n), [engines, n]);
  const cardKey = cards.map((c) => c.id).join(",");
  const needsNotice = cards.some((c) => c.id === "google_free");
  const paragraphKey = selected.map((p) => p.id).join(",");

  useEffect(() => {
    if (!engines || cards.length === 0) return;
    if (needsNotice && !noticeOk) return;
    void request(
      selected.map((p) => p.id),
      cards.map((c) => c.id)
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [engines, cardKey, paragraphKey, noticeOk, needsNotice]);

  // Choosing other paragraphs refills the box, unless the user has typed something not yet saved.
  const lastKey = useRef(paragraphKey);
  const dirty = draft.trim() !== "" && draft !== prefilled.current;
  useEffect(() => {
    if (lastKey.current === paragraphKey) return;
    lastKey.current = paragraphKey;
    if (dirty) {
      setSelectionMoved(true);
      return;
    }
    resetDraft(prefillDraft(selected));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [paragraphKey]);

  /** Replaces the box with `next` as the new saved baseline. */
  function resetDraft(next: string) {
    prefilled.current = next;
    setDraft(next);
    setUsedEngine(null);
  }

  function clearToSelection() {
    resetDraft(prefillDraft(selected));
    setSelectionMoved(false);
  }

  useLayoutEffect(() => {
    const sel = pendingSel.current;
    if (sel && box.current) {
      box.current.setSelectionRange(sel.start, sel.end);
      pendingSel.current = null;
    }
  });

  function format(kind: FormatKind) {
    const el = box.current;
    if (!el) return;
    const r = applyFormat(el.value, el.selectionStart, el.selectionEnd, kind);
    pendingSel.current = { start: r.start, end: r.end };
    setDraft(r.text);
    el.focus();
  }

  // Keyed on the engine results, not the draft, so typing doesn't redo the diff.
  const view = useMemo(
    () =>
      cards.map((c) => {
        const per = results[c.id] ?? {};
        const texts = selected.map((p) => per[p.id]?.text).filter((t): t is string => t !== undefined);
        const err = selected.map((p) => per[p.id]?.error).find((e) => !!e) ?? null;
        const waiting = selected.some((p) => per[p.id] === undefined);
        const misses = [...new Set(selected.flatMap((p) => per[p.id]?.glossaryMisses ?? []))];
        const used = [...new Set(selected.flatMap((p) => per[p.id]?.glossaryUsed ?? []))];
        return { engine: c, text: texts.join("\n\n"), err, waiting, misses, used };
      }),
    [cards, results, selected]
  );

  const segmentsFor = useMemo(() => {
    const map = new Map<string, Segment[]>();
    const withText = view.filter((v) => v.text);
    if (highlights && n >= 2 && withText.length >= 2) {
      const segs = diffHighlights(withText.map((v) => v.text));
      withText.forEach((v, i) => map.set(v.engine.id, segs[i]));
    }
    return map;
  }, [view, highlights, n]);

  async function save(items: { paragraphId: number; text: string }[]) {
    if (items.length === 0) return;
    setSaving(true);
    setSaveError(null);
    try {
      await saveDrafts(items.map((it) => ({ ...it, sourceEngine: usedEngine })));
      if (chapter.status === "raw") await setChapterStatus(chapter.id, "drafted");
      prefilled.current = draft;
      setSelectionMoved(false);
      setAsk(null);
      onInserted();
    } catch {
      setSaveError("Couldn't save your draft. Please try again.");
    } finally {
      setSaving(false);
    }
  }

  async function insert() {
    if (selected.length === 0) return;
    const plan = planDraft(draft, selected.length);
    if (plan.kind === "ask") {
      if (plan.all === "") return;
      setAsk({ blocks: plan.blocks, all: plan.all });
      return;
    }
    await save(
      plan.texts.flatMap((text, i) => (text === null ? [] : [{ paragraphId: selected[i].id, text }]))
    );
  }

  const label =
    selected.length === 1 ? "1 paragraph selected" : `${selected.length} paragraphs selected`;

  return (
    <aside
      ref={root}
      aria-labelledby="panel-h"
      data-tour="translate-panel"
      className="w-[420px] max-w-[40vw] min-w-[300px] h-full overflow-y-auto shrink-0 box-border bg-[var(--tt-nav)] border-l border-[var(--tt-border)] p-[20px] flex flex-col gap-[16px]"
    >
      {needsNotice && !noticeOk && <GoogleNotice onContinue={() => setNoticeOk(true)} />}
      <div className="flex items-start gap-[8px]">
        <div className="flex flex-col gap-[4px] mr-auto">
          <span className="text-[11px] font-semibold tracking-[0.06em] text-[var(--tt-muted)]">
            TRANSLATION PANEL
          </span>
          <h2 id="panel-h" className="text-[17px] font-semibold">
            {label}
          </h2>
        </div>
        <AddToGlossary chapter={chapter} selected={selected} picked={picked} />
        <button
          type="button"
          onClick={onClose}
          className="px-[10px] py-[4px] rounded-[6px] border border-[var(--tt-border)] text-[12px]"
        >
          Close
        </button>
      </div>

      {engines && cards.length === 0 && (
        <p className="text-[14px] text-[var(--tt-muted)]">
          No translation engines are turned on. Turn one on in Settings.
        </p>
      )}
      {startError && (
        <p role="alert" className="text-[13px] text-[var(--tt-muted)]">
          {startError}
        </p>
      )}

      <div data-tour="engine-cards" className="flex flex-col gap-[10px]">
        {view.map((v) => (
          <EngineCard
            key={v.engine.id}
            engine={v.engine}
            segments={
              v.text ? (segmentsFor.get(v.engine.id) ?? [{ text: v.text, unique: false }]) : null
            }
            loading={v.waiting}
            error={v.err}
            misses={v.misses}
            used={v.used}
            onUse={() => {
              setDraft(v.text);
              setUsedEngine(v.engine.id);
            }}
          />
        ))}
      </div>

      <label
        htmlFor="panel-draft"
        className="text-[11px] font-semibold tracking-[0.06em] text-[var(--tt-muted)] mt-[6px]"
      >
        YOUR DRAFT
      </label>
      <textarea
        id="panel-draft"
        value={draft}
        ref={box}
        onChange={(e) => {
          setDraft(e.target.value);
          setAsk(null);
        }}
        onSelect={fromDraft}
        onKeyDown={(e) => {
          const kind = shortcutKind(e);
          if (!kind) return;
          e.preventDefault();
          format(kind);
        }}
        rows={Math.min(24, Math.max(6, 3 * selected.length))}
        className="flex-none field-sizing-content resize-y p-[12px] rounded-[10px] border border-[var(--tt-border)] bg-[var(--tt-bg)] text-[var(--tt-text)] leading-[1.6] text-[14px]"
      />
      <FormatToolbar onFormat={format} />
      {selectionMoved && dirty && (
        <p className="flex flex-wrap items-center gap-[8px] text-[12px] text-[var(--tt-ink)]">
          You have unsaved text. Insert it, or Clear to load the selected drafts.
          <button
            type="button"
            onClick={clearToSelection}
            className="px-[10px] py-[3px] rounded-[6px] border border-[var(--tt-border)] text-[12px]"
          >
            Clear
          </button>
        </p>
      )}
      <span className="text-[12px] text-[var(--tt-muted)]">
        Keep the ¶ lines, or leave a blank line between paragraphs, to put each one under its own
        source paragraph.
      </span>
      {ask && (
        <div role="alert" className="flex flex-col gap-[8px] text-[13px] text-[var(--tt-ink)]">
          <p>
            This text has {ask.blocks} blocks for {selected.length} paragraphs. Put it all in the
            first paragraph?
          </p>
          <div className="flex gap-[8px]">
            <button
              type="button"
              disabled={saving}
              onClick={() => void save([{ paragraphId: selected[0].id, text: ask.all }])}
              className="px-[10px] py-[4px] rounded-[6px] border border-[var(--tt-border)] text-[12px]"
            >
              Put it all in the first paragraph
            </button>
            <button
              type="button"
              onClick={() => setAsk(null)}
              className="px-[10px] py-[4px] rounded-[6px] border border-[var(--tt-border)] text-[12px]"
            >
              Cancel
            </button>
          </div>
        </div>
      )}
      {saveError && (
        <p role="alert" className="text-[13px] text-[var(--tt-muted)]">
          {saveError}
        </p>
      )}
      <button
        type="button"
        onClick={insert}
        disabled={saving || !draft.trim()}
        className="py-[10px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold disabled:opacity-50"
      >
        Insert into chapter
      </button>
    </aside>
  );
}
