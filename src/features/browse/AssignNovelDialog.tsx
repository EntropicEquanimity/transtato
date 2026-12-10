import { useEffect, useState, type FormEvent } from "react";
import { listNovels, type Lang, type NewNovel, type NovelSummary } from "@/lib/ipc";
import { bookPrefixFromUrl, guessLang, novelTitleFromPage, siteFromUrl } from "./pageInfo";

const langs: { value: Lang; label: string }[] = [
  { value: "zh", label: "Chinese (Simplified)" },
  { value: "zhHant", label: "Chinese (Traditional)" },
  { value: "ja", label: "Japanese" },
  { value: "ko", label: "Korean" },
];

export type AssignChoice =
  | { kind: "new"; novel: NewNovel }
  | { kind: "existing"; novelId: number; title: string; bookUrlPrefix: string | null };

/** Asked on the first grab from a book Transtato doesn't know yet. */
export default function AssignNovelDialog({
  url,
  pageTitle,
  chapterTitle,
  sample,
  onAssign,
  onCancel,
}: {
  url: string;
  pageTitle: string;
  chapterTitle: string;
  /** Some chapter text, to guess the language. */
  sample: string;
  onAssign: (choice: AssignChoice) => Promise<void>;
  onCancel: () => void;
}) {
  const [novels, setNovels] = useState<NovelSummary[]>([]);
  const [mode, setMode] = useState<"new" | "existing">("new");
  const [titleSrc, setTitleSrc] = useState(() => novelTitleFromPage(pageTitle || chapterTitle, chapterTitle));
  const [titleEn, setTitleEn] = useState("");
  const [sourceLang, setSourceLang] = useState<Lang>(() => guessLang(sample));
  const [site, setSite] = useState(() => siteFromUrl(url));
  const [prefix, setPrefix] = useState(() => bookPrefixFromUrl(url));
  const [pick, setPick] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    listNovels()
      .then((list) => {
        setNovels(list);
        if (list.length > 0) setPick(list[0].id);
      })
      .catch(() => setNovels([]));
  }, []);

  async function submit(e: FormEvent) {
    e.preventDefault();
    const p = prefix.trim() || null;
    if (p && !url.startsWith(p)) {
      setError("The book address must be the start of this page's address.");
      return;
    }
    let choice: AssignChoice;
    if (mode === "new") {
      if (!titleSrc.trim()) {
        setError("Please enter the novel's title in its original language.");
        return;
      }
      choice = {
        kind: "new",
        novel: { titleSrc: titleSrc.trim(), titleEn: titleEn.trim(), sourceLang, site: site.trim(), bookUrlPrefix: p },
      };
    } else {
      if (pick === null) {
        setError("Pick a novel.");
        return;
      }
      const n = novels.find((x) => x.id === pick);
      choice = { kind: "existing", novelId: pick, title: n ? n.titleEn || n.titleSrc : "", bookUrlPrefix: p };
    }
    setBusy(true);
    setError(null);
    try {
      await onAssign(choice);
    } catch (err) {
      setError((err as { message?: string })?.message ?? "Could not save the chapter. Please try again.");
      setBusy(false);
    }
  }

  const input =
    "w-full px-[12px] py-[9px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)]";
  const tab = (active: boolean) =>
    `flex-1 py-[7px] rounded-[8px] text-[13px] ${
      active ? "bg-[var(--tt-sel)] text-[var(--tt-text)] font-medium" : "text-[var(--tt-muted)]"
    }`;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <form
        role="dialog"
        aria-modal="true"
        aria-labelledby="assign-novel-h"
        onSubmit={submit}
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        className="w-[460px] max-w-[92vw] flex flex-col gap-[14px] p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]"
      >
        <h2 id="assign-novel-h" className="text-[18px] font-semibold">
          Which novel is this chapter from?
        </h2>
        <p className="text-[13px] text-[var(--tt-muted)] -mt-[6px]">
          Transtato will remember this book, so the next chapters go straight in.
        </p>

        <div role="tablist" className="flex gap-[4px] p-[3px] rounded-[10px] border border-[var(--tt-border)]">
          <button type="button" role="tab" aria-selected={mode === "new"} className={tab(mode === "new")} onClick={() => setMode("new")}>
            New novel
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === "existing"}
            disabled={novels.length === 0}
            className={tab(mode === "existing")}
            onClick={() => setMode("existing")}
          >
            One I already have
          </button>
        </div>

        {mode === "new" ? (
          <>
            <label className="flex flex-col gap-[6px] text-[13px]">
              Title (original)
              <input className={input} value={titleSrc} onChange={(e) => setTitleSrc(e.target.value)} autoFocus />
            </label>
            <label className="flex flex-col gap-[6px] text-[13px]">
              Title (English, optional)
              <input className={input} value={titleEn} onChange={(e) => setTitleEn(e.target.value)} />
            </label>
            <div className="flex gap-[10px]">
              <label className="flex-1 flex flex-col gap-[6px] text-[13px]">
                Language
                <select className={input} value={sourceLang} onChange={(e) => setSourceLang(e.target.value as Lang)}>
                  {langs.map((l) => (
                    <option key={l.value} value={l.value}>
                      {l.label}
                    </option>
                  ))}
                </select>
              </label>
              <label className="flex-1 flex flex-col gap-[6px] text-[13px]">
                Site
                <input className={input} value={site} onChange={(e) => setSite(e.target.value)} />
              </label>
            </div>
          </>
        ) : (
          <label className="flex flex-col gap-[6px] text-[13px]">
            Novel
            <select className={input} value={pick ?? ""} onChange={(e) => setPick(Number(e.target.value))}>
              {novels.map((n) => (
                <option key={n.id} value={n.id}>
                  {n.titleEn ? `${n.titleEn} (${n.titleSrc})` : n.titleSrc}
                </option>
              ))}
            </select>
          </label>
        )}

        <label className="flex flex-col gap-[6px] text-[13px]">
          Book address
          <input className={input} value={prefix} onChange={(e) => setPrefix(e.target.value)} spellCheck={false} />
          <span className="text-[12px] text-[var(--tt-muted)]">
            Every chapter of this book starts with this address.
          </span>
        </label>

        {error && (
          <p role="alert" className="text-[13px] text-[#F0A27A]">
            {error}
          </p>
        )}

        <div className="flex justify-end gap-[8px]">
          <button type="button" onClick={onCancel} className="px-[14px] py-[9px] rounded-[9px] border border-[var(--tt-border)]">
            Cancel
          </button>
          <button
            type="submit"
            disabled={busy}
            className="px-[14px] py-[9px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold disabled:opacity-50"
          >
            Save chapter
          </button>
        </div>
      </form>
    </div>
  );
}
