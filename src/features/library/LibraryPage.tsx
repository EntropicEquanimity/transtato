import { useCallback, useEffect, useState } from "react";
import {
  createNovel,
  deleteChapter,
  deleteNovel,
  getSummary,
  listChapters,
  listNovels,
  updateNovel,
  type ChapterRow,
  type ChapterStatus,
  type NewNovel,
  type NovelPatch,
  type NovelStatus,
  type NovelSummary,
} from "@/lib/ipc";
import AddNovelDialog from "./AddNovelDialog";
import ConfirmDialog from "./ConfirmDialog";
import EditNovelDialog from "./EditNovelDialog";
import ChapterTable, { chapterStatuses, statusLabels } from "./ChapterTable";
import AddSummaryDialog from "./AddSummaryDialog";
import ImportDialog from "./ImportDialog";
import NovelCard from "./NovelCard";

const filters: (ChapterStatus | null)[] = [null, ...chapterStatuses];

export default function LibraryPage() {
  const [novels, setNovels] = useState<NovelSummary[]>([]);
  const [rows, setRows] = useState<ChapterRow[]>([]);
  const [filter, setFilter] = useState<ChapterStatus | null>(null);
  const [adding, setAdding] = useState(false);
  const [importing, setImporting] = useState(false);
  const [reload, setReload] = useState(0);
  const [selected, setSelected] = useState<number | null>(null);
  const [editing, setEditing] = useState<NovelSummary | null>(null);
  const [deletingNovel, setDeletingNovel] = useState<NovelSummary | null>(null);
  const [deletingChapter, setDeletingChapter] = useState<ChapterRow | null>(null);
  const [checked, setChecked] = useState<Set<number>>(new Set());
  const [deletingMany, setDeletingMany] = useState(false);
  const [summaryOpen, setSummaryOpen] = useState(false);
  const [hasSummary, setHasSummary] = useState(false);

  const loadNovels = useCallback(async () => {
    try {
      setNovels(await listNovels());
    } catch {
      setNovels([]);
    }
  }, []);

  useEffect(() => {
    void loadNovels();
  }, [loadNovels]);

  useEffect(() => {
    let live = true;
    (async () => {
      try {
        const r = await listChapters(selected, filter);
        if (live) setRows(r);
      } catch {
        if (live) setRows([]);
      }
    })();
    return () => {
      live = false;
    };
  }, [filter, selected, reload]);

  useEffect(() => {
    if (selected === null) {
      setHasSummary(false);
      return;
    }
    let live = true;
    (async () => {
      try {
        const s = await getSummary(selected);
        if (live) setHasSummary(s !== null);
      } catch {
        if (live) setHasSummary(false);
      }
    })();
    return () => {
      live = false;
    };
  }, [selected, reload]);

  useEffect(() => {
    setChecked(new Set());
  }, [filter, selected]);

  function toggleOne(id: number) {
    setChecked((c) => {
      const n = new Set(c);
      if (!n.delete(id)) n.add(id);
      return n;
    });
  }

  function toggleAll() {
    setChecked((c) => (rows.length > 0 && rows.every((r) => c.has(r.id)) ? new Set() : new Set(rows.map((r) => r.id))));
  }

  async function confirmDeleteMany() {
    const ids = [...checked];
    setDeletingMany(false);
    setChecked(new Set());
    try {
      await Promise.allSettled(ids.map((id) => deleteChapter(id)));
    } finally {
      setReload((r) => r + 1);
      await loadNovels();
    }
  }

  async function save(novel: NewNovel) {
    await createNovel(novel);
    setAdding(false);
    await loadNovels();
  }

  async function saveEdit(patch: NovelPatch) {
    if (!editing) return;
    await updateNovel(editing.id, patch);
    setEditing(null);
    await loadNovels();
  }

  async function setStatus(n: NovelSummary, status: NovelStatus) {
    try {
      await updateNovel(n.id, { status });
    } finally {
      await loadNovels();
    }
  }

  async function confirmDeleteNovel() {
    const n = deletingNovel;
    if (!n) return;
    setDeletingNovel(null);
    try {
      await deleteNovel(n.id);
    } finally {
      if (selected === n.id) setSelected(null);
      setReload((r) => r + 1);
      await loadNovels();
    }
  }

  async function confirmDeleteChapter() {
    const c = deletingChapter;
    if (!c) return;
    setDeletingChapter(null);
    try {
      await deleteChapter(c.id);
    } finally {
      setReload((r) => r + 1);
      await loadNovels();
    }
  }

  return (
    <main className="flex-1 min-w-0 px-[32px] py-[28px] flex flex-col gap-[28px]">
      <header className="flex flex-wrap items-center gap-[12px]">
        <h1 className="mr-auto text-[26px] font-semibold tracking-tight">Library</h1>
        <button
          type="button"
          onClick={() => setImporting(true)}
          className="px-[16px] py-[10px] rounded-[9px] border border-[var(--tt-border)] text-[var(--tt-text)]"
        >
          Import
        </button>
        <button
          type="button"
          onClick={() => setAdding(true)}
          className="px-[16px] py-[10px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold"
        >
          + Add novel
        </button>
      </header>

      {novels.length === 0 ? (
        <p className="text-[var(--tt-muted)]">
          No novels yet. Add one, or grab a chapter in Browse.
        </p>
      ) : (
        <div className="grid gap-[16px] grid-cols-[repeat(auto-fill,minmax(260px,1fr))]">
          {novels.map((n) => (
            <NovelCard
              key={n.id}
              novel={n}
              selected={selected === n.id}
              onSelect={() => setSelected(selected === n.id ? null : n.id)}
              onEdit={() => setEditing(n)}
              onStatus={(s) => void setStatus(n, s)}
              onDelete={() => setDeletingNovel(n)}
            />
          ))}
        </div>
      )}

      <section aria-labelledby="recent-h" className="flex flex-col gap-[12px]">
        <div className="flex flex-wrap items-center gap-[8px]">
          <h2 id="recent-h" className="mr-auto text-[16px] font-semibold">
            Recent chapters
          </h2>
          {selected !== null && (
            <button
              type="button"
              onClick={() => setSelected(null)}
              className="px-[12px] py-[6px] rounded-full text-[12px] border border-[var(--tt-border)] text-[var(--tt-text)]"
            >
              All novels
            </button>
          )}
          {selected !== null && (
            <button
              type="button"
              onClick={() => setSummaryOpen(true)}
              className="px-[12px] py-[6px] rounded-full text-[12px] border border-[var(--tt-border)] text-[var(--tt-text)]"
            >
              {hasSummary ? "Edit summary text" : "Add summary"}
            </button>
          )}
          {filters.map((f) => {
            const on = f === filter;
            return (
              <button
                key={f ?? "all"}
                type="button"
                aria-pressed={on}
                onClick={() => setFilter(f)}
                className={[
                  "px-[12px] py-[6px] rounded-full text-[12px] border",
                  on
                    ? "bg-[var(--tt-sel)] text-[var(--tt-text)] border-[var(--tt-muted)]"
                    : "text-[var(--tt-muted)] border-[var(--tt-border)]",
                ].join(" ")}
              >
                {f ? statusLabels[f] : "All"}
              </button>
            );
          })}
        </div>
        {checked.size > 0 && (
          <div className="flex items-center gap-[12px] px-[16px] py-[8px] rounded-[10px] bg-[var(--tt-sel)] text-[13px]">
            <span className="mr-auto">{checked.size} selected</span>
            <button
              type="button"
              onClick={() => setDeletingMany(true)}
              className="px-[12px] py-[6px] rounded-[8px] border border-[var(--tt-border)] text-[var(--tt-text)]"
            >
              Delete
            </button>
            <button
              type="button"
              onClick={() => setChecked(new Set())}
              className="px-[12px] py-[6px] rounded-[8px] text-[var(--tt-muted)]"
            >
              Clear selection
            </button>
          </div>
        )}
        <ChapterTable
          rows={rows}
          onDelete={setDeletingChapter}
          selected={checked}
          onToggle={toggleOne}
          onToggleAll={toggleAll}
        />
      </section>

      {importing && (
        <ImportDialog
          novels={novels}
          onCancel={() => setImporting(false)}
          onDone={() => {
            setImporting(false);
            setReload((r) => r + 1);
            void loadNovels();
          }}
        />
      )}
      {editing && <EditNovelDialog novel={editing} onSave={saveEdit} onCancel={() => setEditing(null)} />}
      {deletingNovel && (
        <ConfirmDialog
          message={`Delete ${deletingNovel.titleEn || deletingNovel.titleSrc} and its ${deletingNovel.chaptersTotal} chapters? Daily backups can bring it back.`}
          onConfirm={() => void confirmDeleteNovel()}
          onCancel={() => setDeletingNovel(null)}
        />
      )}
      {deletingChapter && (
        <ConfirmDialog
          message={
            deletingChapter.kind === "summary"
              ? "Delete the summary page? Daily backups can bring it back."
              : `Delete chapter ${deletingChapter.number}${deletingChapter.part != null ? ` · Part ${deletingChapter.part}` : ""}? Daily backups can bring it back.`
          }
          onConfirm={() => void confirmDeleteChapter()}
          onCancel={() => setDeletingChapter(null)}
        />
      )}
      {deletingMany && (
        <ConfirmDialog
          message={`Delete ${checked.size} chapter${checked.size === 1 ? "" : "s"}? Daily backups can bring them back.`}
          onConfirm={() => void confirmDeleteMany()}
          onCancel={() => setDeletingMany(false)}
        />
      )}
      {summaryOpen && selected !== null && (
        <AddSummaryDialog
          novelId={selected}
          hasSummary={hasSummary}
          onCancel={() => setSummaryOpen(false)}
          onDone={() => {
            setSummaryOpen(false);
            setReload((r) => r + 1);
            void loadNovels();
          }}
        />
      )}
      {adding && <AddNovelDialog onSave={save} onCancel={() => setAdding(false)} />}
    </main>
  );
}
