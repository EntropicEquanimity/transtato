import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import {
  addGlossaryTerm,
  deleteGlossaryTerm,
  exportNewTerms,
  getChapter,
  getGlossary,
  getSetting,
  listNovels,
  setGlossarySheet,
  syncGlossary,
  updateGlossaryTerm,
  type GlossaryInfo,
  type GlossaryTerm,
  type NewTerm,
  type NovelSummary,
} from "@/lib/ipc";
import Modal, { Field, ModalActions } from "@/components/Modal";
import { buttonClass, dimWhenDisabled, hintClass, inputClass, primaryButtonClass } from "@/lib/ui";

const errText = (e: unknown, fallback: string) => (e as { message?: string } | null)?.message || fallback;
const emptyTerm: NewTerm = { source: "", target: "", notes: "", category: "", gender: "" };

function syncedLabel(iso: string | null): string {
  if (!iso) return "Never synced";
  // SQLite's datetime('now') is UTC without a zone ("2026-12-12 10:00:00").
  const t = new Date(/[zZ]|[+-]\d\d:?\d\d$/.test(iso) ? iso : iso.replace(" ", "T") + "Z");
  if (Number.isNaN(t.getTime())) return `Last synced ${iso}`;
  const mins = Math.floor((Date.now() - t.getTime()) / 60000);
  if (mins < 1) return "Last synced just now";
  if (mins < 60) return `Last synced ${mins} min ago`;
  if (mins < 1440) return `Last synced ${Math.floor(mins / 60)} h ago`;
  return `Last synced ${t.toLocaleDateString()}`;
}

function TermDialog({
  initial,
  onSave,
  onCancel,
}: {
  initial: NewTerm | null;
  onSave: (t: NewTerm) => Promise<void>;
  onCancel: () => void;
}) {
  const [term, setTerm] = useState<NewTerm>(initial ?? emptyTerm);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const set = (k: keyof NewTerm) => (e: { target: { value: string } }) =>
    setTerm((t) => ({ ...t, [k]: e.target.value }));

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await onSave(term);
    } catch (err) {
      setError(errText(err, "Couldn't save that term."));
      setBusy(false);
    }
  }

  return (
    <Modal as="form" onSubmit={(e) => void submit(e)} onCancel={onCancel} labelledBy="term-h">
      <h2 id="term-h" className="text-[17px] font-semibold">
        {initial ? "Edit term" : "Add term"}
      </h2>
      <Field label="Source">
        <input className={inputClass} value={term.source} onChange={set("source")} autoFocus />
      </Field>
      <Field label="English">
        <input className={inputClass} value={term.target} onChange={set("target")} />
      </Field>
      <Field label="Notes">
        <input className={inputClass} value={term.notes} onChange={set("notes")} />
      </Field>
      <Field label="Category">
        <input className={inputClass} value={term.category} onChange={set("category")} />
      </Field>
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

export default function GlossaryPage() {
  const [novels, setNovels] = useState<NovelSummary[] | null>(null);
  const [novelId, setNovelId] = useState<number | null>(null);
  const [info, setInfo] = useState<GlossaryInfo | null>(null);
  const [url, setUrl] = useState("");
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [dialog, setDialog] = useState<{ term: GlossaryTerm | null } | null>(null);

  useEffect(() => {
    let live = true;
    (async () => {
      try {
        const list = await listNovels();
        if (!live) return;
        setNovels(list);
        let pick = list[0]?.id ?? null;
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
          setError(errText(e, "Couldn't load your library."));
        }
      }
    })();
    return () => {
      live = false;
    };
  }, []);

  const apply = useCallback((i: GlossaryInfo) => {
    setInfo(i);
    setUrl(i.sheetUrl);
  }, []);

  useEffect(() => {
    if (novelId === null) return;
    let live = true;
    setInfo(null);
    setError(null);
    setNotice(null);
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

  const save = () =>
    novelId !== null && run(async () => apply(await setGlossarySheet(novelId, url.trim())), "Couldn't save the link.");
  const sync = () => novelId !== null && run(async () => apply(await syncGlossary(novelId)), "Couldn't sync the sheet.");
  const refresh = async () => {
    if (novelId !== null) apply(await getGlossary(novelId));
  };

  async function copyNew() {
    if (novelId === null) return;
    await run(async () => {
      const tsv = await exportNewTerms(novelId);
      await navigator.clipboard.writeText(tsv);
      const n = tsv.split("\n").filter((l) => l.trim()).length;
      setNotice(`Copied ${n} ${n === 1 ? "term" : "terms"} — paste them into the sheet.`);
    }, "Couldn't copy the new terms.");
  }

  async function saveTerm(term: NewTerm) {
    if (novelId === null) return;
    if (dialog?.term) await updateGlossaryTerm(dialog.term.id, term);
    else await addGlossaryTerm(novelId, term);
    setDialog(null);
    await refresh();
  }

  const remove = (t: GlossaryTerm) =>
    run(async () => {
      await deleteGlossaryTerm(t.id);
      await refresh();
    }, "Couldn't delete that term.");

  const terms = info?.terms ?? [];
  const shown = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return terms;
    return terms.filter((t) => [t.source, t.target, t.notes].some((f) => f.toLowerCase().includes(q)));
  }, [terms, search]);
  const hasLocal = terms.some((t) => t.origin === "local");
  const empty = info !== null && terms.length === 0 && !info.sheetUrl;

  return (
    <main className="flex-1 min-w-0 px-[32px] py-[28px] flex flex-col gap-[14px]">
      <h1 className="text-[26px] font-semibold tracking-tight">Glossary</h1>

      {novels !== null && novels.length === 0 ? (
        <p className="text-[var(--tt-muted)]">Add a novel in the Library first. Each novel has its own glossary.</p>
      ) : (
        <>
          <Field label="Novel" className="flex flex-col gap-[4px] text-[13px] max-w-[420px]">
            <select
              className={inputClass}
              value={novelId ?? ""}
              onChange={(e) => setNovelId(Number(e.target.value))}
            >
              {(novels ?? []).map((n) => (
                <option key={n.id} value={n.id}>
                  {n.titleEn || n.titleSrc}
                </option>
              ))}
            </select>
          </Field>

          <div className="flex flex-col gap-[6px] max-w-[720px]">
            <div className="flex gap-[8px] items-end">
              <Field label="Google Sheet link" className="flex flex-col gap-[4px] text-[13px] flex-1">
                <input
                  className={inputClass}
                  value={url}
                  placeholder="https://docs.google.com/spreadsheets/d/…"
                  onChange={(e) => setUrl(e.target.value)}
                />
              </Field>
              <button
                type="button"
                onClick={() => void save()}
                disabled={busy || novelId === null}
                className={`${buttonClass} ${dimWhenDisabled}`}
              >
                Save
              </button>
              <button
                type="button"
                onClick={() => void sync()}
                disabled={busy || !info?.sheetUrl}
                className={`${primaryButtonClass} ${dimWhenDisabled}`}
              >
                Sync
              </button>
            </div>
            <p className={hintClass}>
              Share the sheet as “Anyone with the link can view”. Transtato only reads it; edit sheet terms in the sheet.
            </p>
            {info?.sheetUrl && (
              <p className={hintClass}>
                {syncedLabel(info.syncedAt)}
                {info.columns.length > 0 && ` · Columns used: ${info.columns.join(", ")}`}
              </p>
            )}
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
              No terms yet. Paste a Google Sheet link above, or add terms by hand.
              <button
                type="button"
                onClick={() => setDialog({ term: null })}
                className={`${buttonClass} ml-[10px]`}
              >
                Add term
              </button>
            </p>
          ) : (
            info && (
              <>
                <div className="flex gap-[8px] items-center">
                  <input
                    type="search"
                    aria-label="Search terms"
                    placeholder="Search terms"
                    className={`${inputClass} max-w-[320px]`}
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                  />
                  <button type="button" onClick={() => setDialog({ term: null })} className={buttonClass}>
                    Add term
                  </button>
                  <button
                    type="button"
                    onClick={() => void copyNew()}
                    disabled={!hasLocal || busy}
                    className={`${buttonClass} ${dimWhenDisabled}`}
                  >
                    Copy new terms
                  </button>
                </div>
                <table className="w-full text-[14px] border-collapse">
                  <thead>
                    <tr className="text-left text-[12px] text-[var(--tt-muted)]">
                      {["Source", "English", "Notes", "Category", "Gender", ""].map((h, i) => (
                        <th key={i} className="font-medium px-[8px] py-[6px] border-b border-[var(--tt-border)]">
                          {h}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {shown.map((t) => (
                      <tr key={t.id} className="border-b border-[var(--tt-border)]">
                        <td className="px-[8px] py-[6px]">{t.source}</td>
                        <td className="px-[8px] py-[6px]">{t.target}</td>
                        <td className="px-[8px] py-[6px] text-[var(--tt-muted)]">{t.notes}</td>
                        <td className="px-[8px] py-[6px]">{t.category}</td>
                        <td className="px-[8px] py-[6px]">{t.gender}</td>
                        <td className="px-[8px] py-[6px] whitespace-nowrap">
                          <span className="text-[11px] text-[var(--tt-muted)] bg-[var(--tt-border)] rounded-full px-[6px] py-[1px]">
                            {t.origin === "sheet" ? "Sheet" : "Not in sheet"}
                          </span>
                          {t.origin === "local" && (
                            <>
                              <button
                                type="button"
                                onClick={() => setDialog({ term: t })}
                                className="ml-[10px] text-[13px] underline"
                              >
                                Edit
                              </button>
                              <button
                                type="button"
                                onClick={() => void remove(t)}
                                className="ml-[8px] text-[13px] underline"
                              >
                                Delete
                              </button>
                            </>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {shown.length === 0 && <p className="text-[var(--tt-muted)]">No terms match.</p>}
              </>
            )
          )}
        </>
      )}

      {dialog && (
        <TermDialog
          initial={
            dialog.term
              ? {
                  source: dialog.term.source,
                  target: dialog.term.target,
                  notes: dialog.term.notes,
                  category: dialog.term.category,
                  gender: dialog.term.gender,
                }
              : null
          }
          onSave={saveTerm}
          onCancel={() => setDialog(null)}
        />
      )}
    </main>
  );
}
