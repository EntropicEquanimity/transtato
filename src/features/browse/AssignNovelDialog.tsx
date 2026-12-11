import { useEffect, useState, type FormEvent } from "react";
import Modal, { Field, ModalActions } from "@/components/Modal";
import { listNovels, type Lang, type NewNovel, type NovelSummary } from "@/lib/ipc";
import { SOURCE_LANG_OPTIONS } from "@/lib/langs";
import { buttonClass, dimWhenDisabled, hintClass, inputClass, primaryButtonClass } from "@/lib/ui";
import { bookPrefixFromUrl, guessLang, novelTitleFromPage, siteFromUrl } from "./pageInfo";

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

  const tab = (active: boolean) =>
    `flex-1 py-[7px] rounded-[8px] text-[13px] ${
      active ? "bg-[var(--tt-sel)] text-[var(--tt-text)] font-medium" : "text-[var(--tt-muted)]"
    }`;

  return (
    <Modal as="form" onSubmit={submit} labelledBy="assign-novel-h" onCancel={onCancel} width="w-[460px] max-w-[92vw] gap-[14px]">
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
          <Field label="Title (original)" className="flex flex-col gap-[6px] text-[13px]">
            <input className={inputClass} value={titleSrc} onChange={(e) => setTitleSrc(e.target.value)} autoFocus />
          </Field>
          <Field label="Title (English, optional)" className="flex flex-col gap-[6px] text-[13px]">
            <input className={inputClass} value={titleEn} onChange={(e) => setTitleEn(e.target.value)} />
          </Field>
          <div className="flex gap-[10px]">
            <Field label="Language" className="flex-1 flex flex-col gap-[6px] text-[13px]">
              <select className={inputClass} value={sourceLang} onChange={(e) => setSourceLang(e.target.value as Lang)}>
                {SOURCE_LANG_OPTIONS.map((l) => (
                  <option key={l.value} value={l.value}>
                    {l.label}
                  </option>
                ))}
              </select>
            </Field>
            <Field label="Site" className="flex-1 flex flex-col gap-[6px] text-[13px]">
              <input className={inputClass} value={site} onChange={(e) => setSite(e.target.value)} />
            </Field>
          </div>
        </>
      ) : (
        <Field label="Novel" className="flex flex-col gap-[6px] text-[13px]">
          <select className={inputClass} value={pick ?? ""} onChange={(e) => setPick(Number(e.target.value))}>
            {novels.map((n) => (
              <option key={n.id} value={n.id}>
                {n.titleEn ? `${n.titleEn} (${n.titleSrc})` : n.titleSrc}
              </option>
            ))}
          </select>
        </Field>
      )}

      <Field label="Book address" className="flex flex-col gap-[6px] text-[13px]">
        <input className={inputClass} value={prefix} onChange={(e) => setPrefix(e.target.value)} spellCheck={false} />
        <span className={hintClass}>
          Every chapter of this book starts with this address.
        </span>
      </Field>

      {error && (
        <p role="alert" className="text-[13px] text-[#F0A27A]">
          {error}
        </p>
      )}

      <ModalActions
        onCancel={onCancel}
        className="flex justify-end gap-[8px]"
        cancelClass={`${buttonClass.replace("px-[16px]", "px-[14px]")}`}
        primaryClass={`${primaryButtonClass.replace("px-[16px]", "px-[14px]")} ${dimWhenDisabled}`}
        primaryLabel="Save chapter"
        primaryDisabled={busy}
      />
    </Modal>
  );
}
