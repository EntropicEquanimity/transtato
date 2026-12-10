import { useCallback, useEffect, useState } from "react";
import {
  createNovel,
  listChapters,
  listNovels,
  type ChapterRow,
  type ChapterStatus,
  type NewNovel,
  type NovelSummary,
} from "@/lib/ipc";
import AddNovelDialog from "./AddNovelDialog";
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
        const r = await listChapters(null, filter);
        if (live) setRows(r);
      } catch {
        if (live) setRows([]);
      }
    })();
    return () => {
      live = false;
    };
  }, [filter, reload]);

  async function save(novel: NewNovel) {
    await createNovel(novel);
    setAdding(false);
    await loadNovels();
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
            <NovelCard key={n.id} novel={n} />
          ))}
        </div>
      )}

      <section aria-labelledby="recent-h" className="flex flex-col gap-[12px]">
        <div className="flex flex-wrap items-center gap-[8px]">
          <h2 id="recent-h" className="mr-auto text-[16px] font-semibold">
            Recent chapters
          </h2>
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
        <ChapterTable rows={rows} />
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
      {adding && <AddNovelDialog onSave={save} onCancel={() => setAdding(false)} />}
    </main>
  );
}
