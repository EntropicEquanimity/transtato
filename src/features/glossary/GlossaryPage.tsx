import { Fragment, useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import {
  addGlossaryTerm,
  deleteGlossaryTerm,
  deleteGlossaryTerms,
  exportGlossaryFile,
  getChapter,
  getGlossary,
  getSetting,
  importGlossaryFile,
  importGlossaryText,
  listNovels,
  moveGlossaryTerm,
  moveGlossaryTerms,
  pickGlossaryFile,
  pickGlossarySavePath,
  setSetting,
  setTermSwap,
  updateGlossaryTerm,
  updateGlossaryTerms,
  type GlossaryImportResult,
  type GlossaryInfo,
  type GlossaryTerm,
  type NewTerm,
  type NovelSummary,
  type SwapMode,
} from "@/lib/ipc";
import Modal, { Field, ModalActions } from "@/components/Modal";
import ConfirmDialog from "@/features/library/ConfirmDialog";
import CategorySelect, { useCategories } from "./CategorySelect";
import TermDialog from "./TermDialog";
import { buttonClass, dimWhenDisabled, hintClass, inputClass, primaryButtonClass } from "@/lib/ui";

const errText = (e: unknown, fallback: string) => (e as { message?: string } | null)?.message || fallback;
const GLOBAL = "global";
const selectClass = "text-[13px] bg-transparent border border-[var(--tt-border)] rounded-[6px] max-w-[160px]";
const swapChoices: { value: SwapMode; label: string }[] = [
  { value: "auto", label: "Auto" },
  { value: "on", label: "On" },
  { value: "off", label: "Off" },
];
type Filter = "all" | "check" | "swapped";
const pill = "text-[11px] text-[var(--tt-muted)] bg-[var(--tt-border)] rounded-full px-[6px] py-[1px] whitespace-nowrap";

const importedText = (r: GlossaryImportResult) =>
  `Imported: ${r.added} added, ${r.updated} updated, ${r.skipped} skipped.`;

function PasteDialog({
  onImport,
  onCancel,
}: {
  onImport: (text: string) => Promise<void>;
  onCancel: () => void;
}) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await onImport(text);
    } catch (err) {
      setError(errText(err, "Couldn't import that."));
      setBusy(false);
    }
  }

  return (
    <Modal as="form" onSubmit={(e) => void submit(e)} onCancel={onCancel} labelledBy="paste-h" width="w-[560px] max-w-[92vw] gap-[14px]">
      <h2 id="paste-h" className="text-[17px] font-semibold">
        Paste from spreadsheet
      </h2>
      <div className="flex flex-col gap-[2px]">
        <Field label="Cells">
          <textarea
            className={`${inputClass} h-[220px] font-mono text-[12px]`}
            value={text}
            onChange={(e) => setText(e.target.value)}
            autoFocus
          />
        </Field>
        <span className={hintClass}>
          Copy cells in Google Sheets or Excel, including the header row, and paste them here.
        </span>
      </div>
      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-ink)]">
          {error}
        </p>
      )}
      <ModalActions
        onCancel={onCancel}
        primaryLabel="Import"
        primaryDisabled={busy || !text.trim()}
        primaryClass={`${primaryButtonClass} ${dimWhenDisabled}`}
      />
    </Modal>
  );
}

function SwapControl({
  term,
  disabled,
  onChange,
}: {
  term: GlossaryTerm;
  disabled: boolean;
  onChange: (swap: SwapMode) => void;
}) {
  return (
    <div role="group" aria-label={`Swap ${term.source}`} className="inline-flex rounded-[7px] border border-[var(--tt-border)] overflow-hidden">
      {swapChoices.map((c) => {
        const on = term.swap === c.value;
        const label = c.value === "auto" && on ? `Auto · ${term.swapsNow ? "swaps" : "doesn't swap"}` : c.label;
        return (
          <button
            key={c.value}
            type="button"
            aria-pressed={on}
            disabled={disabled}
            onClick={() => !on && onChange(c.value)}
            className={`px-[7px] py-[2px] text-[12px] whitespace-nowrap disabled:opacity-60 ${
              on ? "bg-[var(--tt-accent)] text-[var(--tt-onAccent)]" : "text-[var(--tt-muted)]"
            }`}
          >
            {label}
          </button>
        );
      })}
    </div>
  );
}

export default function GlossaryPage() {
  const [novels, setNovels] = useState<NovelSummary[] | null>(null);
  /** undefined until the default is chosen; null is the global glossary. */
  const [novelId, setNovelId] = useState<number | null | undefined>(undefined);
  const [info, setInfo] = useState<GlossaryInfo | null>(null);
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [swapOn, setSwapOn] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [dialog, setDialog] = useState<{ term: GlossaryTerm | null } | null>(null);
  const [pasting, setPasting] = useState(false);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [confirmDelete, setConfirmDelete] = useState(false);

  useEffect(() => {
    let live = true;
    (async () => {
      try {
        const list = await listNovels();
        if (!live) return;
        setNovels(list);
        let pick: number | null = list[0]?.id ?? null;
        try {
          const last = await getSetting<number | null>("lastChapterId", null);
          if (last !== null) {
            const ch = await getChapter(last);
            if (list.some((n) => n.id === ch.chapter.novelId)) pick = ch.chapter.novelId;
          }
        } catch {
          /* fall back to the first novel */
        }
        if (live) setNovelId(pick);
      } catch (e) {
        if (live) {
          setNovels([]);
          setNovelId(null);
          setError(errText(e, "Couldn't load your library."));
        }
      }
    })();
    (async () => {
      const v = await getSetting<string | null>("glossarySwap", null);
      if (live) setSwapOn(v !== "false");
    })();
    return () => {
      live = false;
    };
  }, []);

  const apply = useCallback((i: GlossaryInfo) => setInfo(i), []);

  useEffect(() => {
    if (novelId === undefined) return;
    let live = true;
    setInfo(null);
    setError(null);
    setNotice(null);
    setSelected(new Set());
    getGlossary(novelId)
      .then((i) => live && apply(i))
      .catch((e) => live && setError(errText(e, "Couldn't load the glossary.")));
    return () => {
      live = false;
    };
  }, [novelId, apply]);

  async function run(job: () => Promise<void>, fallback: string) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await job();
    } catch (e) {
      setError(errText(e, fallback));
    } finally {
      setBusy(false);
    }
  }

  const ready = novelId !== undefined;
  const refresh = async () => {
    if (ready) apply(await getGlossary(novelId));
  };

  async function toggleSwap(on: boolean) {
    setSwapOn(on);
    try {
      await setSetting("glossarySwap", on ? "true" : "false");
    } catch {
      setSwapOn(!on);
      setError("Couldn't save that setting.");
    }
  }

  const importFile = () =>
    ready &&
    run(async () => {
      const path = await pickGlossaryFile();
      if (!path) return;
      const result = await importGlossaryFile(novelId, path);
      await refresh();
      setNotice(importedText(result));
    }, "Couldn't import that file.");

  async function importPasted(text: string) {
    if (!ready) return;
    const result = await importGlossaryText(novelId, text);
    setPasting(false);
    setError(null);
    await refresh();
    setNotice(importedText(result));
  }

  const exportCsv = () =>
    ready &&
    run(async () => {
      const novel = (novels ?? []).find((n) => n.id === novelId);
      const name = novelId === null ? "global" : novel?.titleEn || novel?.titleSrc || "novel";
      const path = await pickGlossarySavePath(`${name}-glossary.csv`);
      if (!path) return;
      const n = await exportGlossaryFile(novelId, path);
      setNotice(`Exported ${n} ${n === 1 ? "term" : "terms"}.`);
    }, "Couldn't export the glossary.");

  async function saveTerm(term: NewTerm, scope: number | null) {
    if (!ready) return;
    if (dialog?.term) {
      await updateGlossaryTerm(dialog.term.id, term);
      if (scope !== dialog.term.novelId) await moveGlossaryTerm(dialog.term.id, scope);
    } else await addGlossaryTerm(scope, term);
    setDialog(null);
    await refresh();
  }

  const remove = (t: GlossaryTerm) =>
    run(async () => {
      await deleteGlossaryTerm(t.id);
      await refresh();
    }, "Couldn't delete that term.");
  const changeSwap = (t: GlossaryTerm, swap: SwapMode) =>
    run(async () => {
      await setTermSwap(t.id, swap);
      await refresh();
    }, "Couldn't change that term's swap.");
  const move = (t: GlossaryTerm, to: number | null) =>
    run(async () => {
      await moveGlossaryTerm(t.id, to);
      await refresh();
    }, "Couldn't move that term.");

  const bulk = (job: () => Promise<unknown>, fallback: string) =>
    run(async () => {
      await job();
      setSelected(new Set());
      await refresh();
    }, fallback);

  const isGlobalView = novelId === null;
  const match = useMemo(() => {
    const q = search.trim().toLowerCase();
    return (t: GlossaryTerm) => {
      if (filter === "check" && t.checks.length === 0) return false;
      if (filter === "swapped" && !t.swapsNow) return false;
      if (!q) return true;
      return [t.source, ...t.aliases, t.target, ...t.otherTargets, t.notes].some((f) => f.toLowerCase().includes(q));
    };
  }, [search, filter]);
  const terms = useMemo(() => (info?.terms ?? []).filter(match), [info, match]);
  const globals = useMemo(() => (isGlobalView ? [] : (info?.globalTerms ?? []).filter(match)), [info, match, isGlobalView]);
  const chosen = useMemo(() => terms.filter((t) => selected.has(t.id)).map((t) => t.id), [terms, selected]);
  const usedCategories = useMemo(
    () => [...(info?.terms ?? []), ...(info?.globalTerms ?? [])].map((t) => t.category).filter(Boolean),
    [info],
  );
  const cats = useCategories(usedCategories);
  const allChosen = terms.length > 0 && chosen.length === terms.length;
  const toggleAll = () => setSelected(allChosen ? new Set() : new Set(terms.map((t) => t.id)));
  const toggleOne = (id: number) =>
    setSelected((s) => {
      const next = new Set(s);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  const empty = info !== null && info.terms.length === 0 && (isGlobalView || info.globalTerms.length === 0);

  function row(t: GlossaryTerm, fromGlobal: boolean) {
    const muted = fromGlobal || t.overridden;
    return (
      <tr key={t.id} className={`border-b border-[var(--tt-border)] align-top ${muted ? "text-[var(--tt-muted)]" : ""}`}>
        <td className="px-[8px] py-[6px]">
          {!fromGlobal && (
            <input
              type="checkbox"
              aria-label={`Select ${t.source}`}
              checked={selected.has(t.id)}
              onChange={() => toggleOne(t.id)}
            />
          )}
        </td>
        <td className={`px-[8px] py-[6px] ${t.overridden ? "line-through" : ""}`}>
          <div>{t.source}</div>
          {t.aliases.length > 0 && (
            <div className="text-[12px] text-[var(--tt-muted)]">{t.aliases.join(" / ")}</div>
          )}
          {t.checks.length > 0 && (
            <div className="text-[12px] text-[var(--tt-muted)] no-underline">{t.checks.join("; ")}</div>
          )}
        </td>
        <td className={`px-[8px] py-[6px] ${t.overridden ? "line-through" : ""}`}>
          <div>{t.target}</div>
          {t.otherTargets.length > 0 && (
            <div className="text-[12px] text-[var(--tt-muted)]">{t.otherTargets.join(" / ")}</div>
          )}
        </td>
        <td className="px-[8px] py-[6px]">{t.category}</td>
        <td
          className="px-[8px] py-[6px] text-[var(--tt-muted)] max-w-[220px] truncate"
          title={[t.notes, t.details, t.chapters && `Chapters: ${t.chapters}`].filter(Boolean).join("\n")}
        >
          {t.notes}
        </td>
        <td className="px-[8px] py-[6px]">{t.gender}</td>
        <td className="px-[8px] py-[6px] whitespace-nowrap">
          <SwapControl term={t} disabled={fromGlobal || busy} onChange={(s) => void changeSwap(t, s)} />
        </td>
        <td className="px-[8px] py-[6px] whitespace-nowrap">
          <div className="flex items-center gap-[8px]">
            {fromGlobal && <span className={pill}>Global</span>}
            {t.overridesGlobal && <span className={pill}>Overrides global</span>}
            {t.overridden && <span className={pill}>Overridden here</span>}
            {!fromGlobal && (
              <>
                <button type="button" onClick={() => setDialog({ term: t })} className="text-[13px] underline">
                  Edit
                </button>
                <button type="button" onClick={() => void remove(t)} className="text-[13px] underline">
                  Delete
                </button>
                <select
                  aria-label={`Applies to ${t.source}`}
                  className={selectClass}
                  disabled={busy}
                  value={t.novelId === null ? GLOBAL : String(t.novelId)}
                  onChange={(e) => void move(t, e.target.value === GLOBAL ? null : Number(e.target.value))}
                >
                  <option value={GLOBAL}>Global</option>
                  {(novels ?? []).map((n) => (
                    <option key={n.id} value={String(n.id)}>
                      {n.titleEn || n.titleSrc}
                    </option>
                  ))}
                </select>
              </>
            )}
          </div>
        </td>
      </tr>
    );
  }

  const chip = (value: Filter, label: string) => (
    <button
      key={value}
      type="button"
      aria-pressed={filter === value}
      onClick={() => setFilter(value)}
      className={`px-[10px] py-[4px] rounded-full border text-[12px] ${
        filter === value
          ? "bg-[var(--tt-accent)] text-[var(--tt-onAccent)] border-transparent"
          : "border-[var(--tt-border)] text-[var(--tt-muted)]"
      }`}
    >
      {label}
    </button>
  );

  return (
    <main className="flex-1 min-w-0 px-[32px] py-[28px] flex flex-col gap-[14px]">
      <h1 className="text-[26px] font-semibold tracking-tight">Glossary</h1>

      <Field label="Glossary for" className="flex flex-col gap-[4px] text-[13px] max-w-[420px]">
        <select
          className={inputClass}
          value={novelId === undefined ? "" : novelId === null ? GLOBAL : String(novelId)}
          onChange={(e) => setNovelId(e.target.value === GLOBAL ? null : Number(e.target.value))}
        >
          {novelId === undefined && <option value="" />}
          <option value={GLOBAL}>All novels (global)</option>
          {(novels ?? []).map((n) => (
            <option key={n.id} value={String(n.id)}>
              {n.titleEn || n.titleSrc}
            </option>
          ))}
        </select>
      </Field>

      <p className={`${hintClass} -mt-[8px]`}>
        Global terms apply to every novel. When a novel has its own term for the same Chinese, the novel's term wins.
      </p>

      <div className="flex flex-col gap-[2px]">
        <label className="flex items-center gap-[8px] text-[13px]">
          <input type="checkbox" role="switch" checked={swapOn} onChange={(e) => void toggleSwap(e.target.checked)} />
          Swap terms into the text before translating
        </label>
        <p className={hintClass}>
          Names are put into the raw text before Google, DeepL and the other non-AI translators see it. AI translators
          get the list as instructions instead.
        </p>
      </div>

      <div className="flex flex-col gap-[6px] max-w-[720px]">
        <div className="flex gap-[8px] flex-wrap">
          <button type="button" onClick={() => void importFile()} disabled={busy || !ready} className={`${buttonClass} ${dimWhenDisabled}`}>
            Import file…
          </button>
          <button type="button" onClick={() => setPasting(true)} disabled={busy || !ready} className={`${buttonClass} ${dimWhenDisabled}`}>
            Paste from spreadsheet
          </button>
          <button type="button" onClick={() => void exportCsv()} disabled={busy || !ready} className={`${buttonClass} ${dimWhenDisabled}`}>
            Export CSV…
          </button>
        </div>
        <p className={hintClass}>
          Your glossary is saved on this computer. To bring in a Google Sheet, use File → Download → CSV there, then
          Import file.
        </p>
      </div>

      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-ink)]">
          {error}
        </p>
      )}
      {notice && (
        <p role="status" className="text-[13px] text-[var(--tt-muted)]">
          {notice}
        </p>
      )}

      {empty ? (
        <p className="text-[var(--tt-muted)] mt-[8px]">
          {isGlobalView
            ? "No global terms yet. Add terms every novel shares, like 轻功 → Qinggong, or import a file. Terms set to swap are put into the Chinese before Google, Bing or DeepL translate it; AI engines get the list as instructions."
            : "No terms yet. Add terms by hand, or import a file or paste from a spreadsheet above. Terms set to swap are put into the Chinese before Google, Bing or DeepL translate it; AI engines get the list as instructions."}
          <button type="button" onClick={() => setDialog({ term: null })} className={`${buttonClass} ml-[10px]`}>
            Add term
          </button>
        </p>
      ) : (
        info && (
          <>
            <div className="flex gap-[8px] items-center flex-wrap">
              <input
                type="search"
                aria-label="Search terms"
                placeholder="Search terms"
                className={`${inputClass} max-w-[320px]`}
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
              <div role="group" aria-label="Filter terms" className="flex gap-[6px]">
                {chip("all", "All")}
                {chip("check", "Needs a look")}
                {chip("swapped", "Swapped")}
              </div>
              <button type="button" onClick={() => setDialog({ term: null })} className={buttonClass}>
                Add term
              </button>
            </div>
            {chosen.length > 0 && (
              <div
                role="region"
                aria-label="Selected terms"
                className="flex items-center gap-[10px] flex-wrap rounded-[9px] border border-[var(--tt-border)] px-[10px] py-[6px] text-[13px]"
              >
                <span className="font-medium">{chosen.length} selected</span>
                <CategorySelect
                  label="Set category for selected"
                  placeholder="Set category…"
                  value=""
                  className={selectClass}
                  options={cats.options}
                  onAdd={cats.add}
                  onChange={(category) =>
                    void bulk(() => updateGlossaryTerms(chosen, { category }), "Couldn't change the category.")
                  }
                />
                <div role="group" aria-label="Swap selected" className="inline-flex rounded-[7px] border border-[var(--tt-border)] overflow-hidden">
                  {swapChoices.map((c) => (
                    <button
                      key={c.value}
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void bulk(() => updateGlossaryTerms(chosen, { swap: c.value }), "Couldn't change swap.")
                      }
                      className="px-[7px] py-[2px] text-[12px] text-[var(--tt-muted)] whitespace-nowrap"
                    >
                      {c.label}
                    </button>
                  ))}
                </div>
                <select
                  aria-label="Applies to selected"
                  className={selectClass}
                  disabled={busy}
                  value=""
                  onChange={(e) =>
                    e.target.value &&
                    void bulk(
                      () => moveGlossaryTerms(chosen, e.target.value === GLOBAL ? null : Number(e.target.value)),
                      "Couldn't move those terms.",
                    )
                  }
                >
                  <option value="">Applies to…</option>
                  <option value={GLOBAL}>All novels (global)</option>
                  {(novels ?? []).map((n) => (
                    <option key={n.id} value={String(n.id)}>
                      {n.titleEn || n.titleSrc}
                    </option>
                  ))}
                </select>
                <button type="button" disabled={busy} onClick={() => setConfirmDelete(true)} className="text-[13px] underline">
                  Delete selected
                </button>
                <button type="button" onClick={() => setSelected(new Set())} className="text-[13px] underline">
                  Clear selection
                </button>
              </div>
            )}
            <table className="w-full text-[14px] border-collapse">
              <thead>
                <tr className="text-left text-[12px] text-[var(--tt-muted)]">
                  <th className="px-[8px] py-[6px] border-b border-[var(--tt-border)] w-[1%]">
                    <input
                      type="checkbox"
                      aria-label="Select all"
                      checked={allChosen}
                      disabled={terms.length === 0}
                      onChange={toggleAll}
                    />
                  </th>
                  {["Source", "English", "Category", "Notes", "Gender", "Swap", "Applies to"].map((h) => (
                    <th key={h} className="font-medium px-[8px] py-[6px] border-b border-[var(--tt-border)]">
                      {h}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {terms.map((t) => row(t, false))}
                {globals.length > 0 && (
                  <Fragment>
                    <tr>
                      <th
                        colSpan={8}
                        className="text-left text-[12px] font-medium text-[var(--tt-muted)] px-[8px] pt-[14px] pb-[4px] border-b border-[var(--tt-border)]"
                      >
                        Global terms
                      </th>
                    </tr>
                    {globals.map((t) => row(t, true))}
                  </Fragment>
                )}
              </tbody>
            </table>
            {terms.length + globals.length === 0 && <p className="text-[var(--tt-muted)]">No terms match.</p>}
          </>
        )
      )}

      {pasting && <PasteDialog onImport={importPasted} onCancel={() => setPasting(false)} />}

      {dialog && (
        <TermDialog
          editing={dialog.term !== null}
          initial={
            dialog.term
              ? {
                  source: [dialog.term.source, ...dialog.term.aliases].join(" / "),
                  target: [dialog.term.target, ...dialog.term.otherTargets].join(" / "),
                  notes: dialog.term.notes,
                  category: dialog.term.category,
                  gender: dialog.term.gender,
                  details: dialog.term.details,
                  chapters: dialog.term.chapters,
                }
              : null
          }
          novels={novels ?? []}
          initialScope={dialog.term ? dialog.term.novelId : (novelId ?? null)}
          usedCategories={usedCategories}
          onSave={saveTerm}
          onCancel={() => setDialog(null)}
        />
      )}

      {confirmDelete && (
        <ConfirmDialog
          message={`Delete ${chosen.length} ${chosen.length === 1 ? "term" : "terms"}? This can't be undone.`}
          onCancel={() => setConfirmDelete(false)}
          onConfirm={() => {
            setConfirmDelete(false);
            void bulk(() => deleteGlossaryTerms(chosen), "Couldn't delete those terms.");
          }}
        />
      )}
    </main>
  );
}
