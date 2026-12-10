import { useCallback, useEffect, useState } from "react";
import {
  createNovel,
  deleteChapter,
  deleteNovel,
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
import ChapterTable, { statusLabels } from "./ChapterTable";
import ImportDialog from "./ImportDialog";
import NovelCard from "./NovelCard";

const filters: (ChapterStatus | null)[] = [null, "raw", "drafted", "edited", "proofread", "ready"];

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
        <ChapterTable rows={rows} onDelete={setDeletingChapter} />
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
          message={`Delete chapter ${deletingChapter.number}${deletingChapter.part != null ? ` · Part ${deletingChapter.part}` : ""}? Daily backups can bring it back.`}
          onConfirm={() => void confirmDeleteChapter()}
          onCancel={() => setDeletingChapter(null)}
        />
      )}
      {adding && <AddNovelDialog onSave={save} onCancel={() => setAdding(false)} />}
    </main>
  );
}
