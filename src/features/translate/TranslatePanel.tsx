import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  getSetting,
  listEngines,
  saveDrafts,
  setChapterStatus,
  type Chapter,
  type EngineInfo,
  type Paragraph,
} from "@/lib/ipc";
import { diffHighlights, type Segment } from "@/lib/diff";
import GoogleNotice from "@/features/onboarding/GoogleNotice";
import EngineCard from "./EngineCard";
import { useTranslation } from "./useTranslation";
import FormatToolbar from "./FormatToolbar";
import { applyFormat, shortcutKind, type FormatKind } from "./format";

export function splitDraft(text: string): string[] {
  return text
    .replace(/\r\n?/g, "\n")
    .split(/\n[ \t]*\n/)
    .map((p) => p.trim())
    .filter((p) => p.length > 0);
}

const MARKER = /^── ¶ (\d+) ──$/;
const marker = (i: number) => `── ¶ ${i} ──`;

/**
 * Existing drafts, one block per paragraph under a visible marker line, so a draft that itself
 * holds blank lines still maps back. One paragraph gets its plain draft, with no marker.
 */
export function prefillDraft(selected: Paragraph[]): string {
  if (!selected.some((p) => !!p.draft)) return "";
  if (selected.length === 1) return selected[0].draft ?? "";
  return selected.map((p, i) => `${marker(i + 1)}\n${p.draft ?? ""}`).join("\n\n");
}

export type DraftPlan =
  /** One entry per selected paragraph; null means leave that paragraph alone. */
  | { kind: "assign"; texts: (string | null)[] }
  /** The block count does not fit the selection: ask before using the first paragraph. */
  | { kind: "ask"; blocks: number; all: string };

export function planDraft(text: string, n: number): DraftPlan {
  const norm = text.replace(/\r\n?/g, "\n");
  const lines = norm.split("\n");
  const hits = lines.flatMap((l, i) => {
    const m = MARKER.exec(l.trim());
    return m ? [{ line: i, num: Number(m[1]) }] : [];
  });
  const stripped = lines.filter((l) => !MARKER.test(l.trim())).join("\n");
  if (hits.length > 0 && n > 1) {
    const nums = hits.map((h) => h.num);
    const valid =
      new Set(nums).size === nums.length &&
      nums.every((k) => k >= 1 && k <= n) &&
      lines.slice(0, hits[0].line).join("\n").trim() === "";
    if (valid) {
      const texts: (string | null)[] = Array(n).fill(null);
      hits.forEach((h, k) => {
        const end = k + 1 < hits.length ? hits[k + 1].line : lines.length;
        const block = lines.slice(h.line + 1, end).join("\n").trim();
        texts[h.num - 1] = block === "" ? null : block;
      });
      return { kind: "assign", texts };
    }
    return { kind: "ask", blocks: Math.max(1, splitDraft(stripped).length), all: stripped.trim() };
  }
  const body = stripped.trim();
  if (n <= 1) return { kind: "assign", texts: [body === "" ? null : body] };
  const parts = splitDraft(body);
  if (parts.length === n) return { kind: "assign", texts: parts };
  return { kind: "ask", blocks: parts.length, all: body };
}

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

  useEffect(() => {
    let live = true;
    (async () => {
      try {
        const [list, shown, hl] = await Promise.all([
          listEngines(),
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

  const cards = useMemo(
    () =>
      (engines ?? [])
        .filter((e) => e.enabled)
        .sort((a, b) => a.order - b.order)
        .slice(0, n),
    [engines, n]
  );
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
    const next = prefillDraft(selected);
    prefilled.current = next;
    setDraft(next);
    setUsedEngine(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [paragraphKey]);

  function clearToSelection() {
    const next = prefillDraft(selected);
    prefilled.current = next;
    setDraft(next);
    setUsedEngine(null);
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

  const view = cards.map((c) => {
    const per = results[c.id] ?? {};
    const texts = selected.map((p) => per[p.id]?.text).filter((t): t is string => t !== undefined);
    const err = selected.map((p) => per[p.id]?.error).find((e) => !!e) ?? null;
    const waiting = selected.some((p) => per[p.id] === undefined);
    return { engine: c, text: texts.join("\n\n"), err, waiting };
  });

  const withText = view.filter((v) => v.text);
  const segmentsFor = new Map<string, Segment[]>();
  if (highlights && n >= 2 && withText.length >= 2) {
    const segs = diffHighlights(withText.map((v) => v.text));
    withText.forEach((v, i) => segmentsFor.set(v.engine.id, segs[i]));
  }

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
