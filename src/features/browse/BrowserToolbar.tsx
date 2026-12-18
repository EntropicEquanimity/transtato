import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { browserNav, getSetting, openUrl, type BatchProgress } from "@/lib/ipc";
import { isSearchEngine, resolveAddress, type SearchEngine } from "./address";

const BATCH_SIZES = [5, 10, 20];

const iconBtn =
  "w-[36px] h-[36px] rounded-[8px] border border-[var(--tt-border)] bg-transparent text-[var(--tt-text)] flex items-center justify-center shrink-0 disabled:opacity-40";

function Icon({ d }: { d: string }) {
  return (
    <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
      <path d={d} />
    </svg>
  );
}

export interface BrowserToolbarProps {
  /** The address of the page open in the browser ("" before the first page). */
  url: string;
  grabbing: boolean;
  /** The running "Grab next…" batch, if any. */
  batch: BatchProgress | null;
  onGrab: (kind: "chapter" | "summary") => void;
  onGrabNext: (n: number, split: boolean) => void;
  onStop: () => void;
  /** Whether the open page is bookmarked (fills the star). */
  bookmarked?: boolean;
  onToggleBookmark?: () => void;
  /** Shown under the address bar when navigation fails. */
  onError?: (message: string) => void;
}

export default function BrowserToolbar({
  url,
  grabbing,
  batch,
  onGrab,
  onGrabNext,
  onStop,
  bookmarked = false,
  onToggleBookmark,
  onError,
}: BrowserToolbarProps) {
  const [address, setAddress] = useState(url);
  const [menuOpen, setMenuOpen] = useState(false);
  const [grabMenuOpen, setGrabMenuOpen] = useState(false);
  const editing = useRef(false);
  const [splitLimit, setSplitLimit] = useState(4000);
  const [split, setSplit] = useState(true);
  const [engine, setEngine] = useState<SearchEngine>("duckduckgo");

  useEffect(() => {
    getSetting<string>("searchEngine", "duckduckgo")
      .then((v) => isSearchEngine(v) && setEngine(v))
      .catch(() => {});
  }, []);

  useEffect(() => {
    getSetting<number>("splitLimit", 4000)
      .then((v) => typeof v === "number" && setSplitLimit(v))
      .catch(() => {});
  }, []);

  // Follow the browser while the user isn't typing in the address bar.
  useEffect(() => {
    if (!editing.current) setAddress(url);
  }, [url]);

  const fail = (e: unknown) => {
    const msg = (e as { message?: string })?.message ?? "Couldn't open that page.";
    onError?.(msg);
  };

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Enter") {
      e.preventDefault();
      const target = address.trim();
      if (!target) return;
      editing.current = false;
      openUrl(resolveAddress(target, engine)).catch(fail);
    } else if (e.key === "Escape") {
      editing.current = false;
      setAddress(url);
    }
  }

  const secure = /^https:\/\//i.test(address.trim() || url);
  const hasPage = url !== "";
  const running = batch !== null && !batch.finished;

  return (
    <div
      role="toolbar"
      aria-label="Browser"
      className="flex flex-wrap items-center gap-[8px] px-[20px] py-[12px] border-b border-[var(--tt-border)] bg-[var(--tt-nav)]"
    >
      <button type="button" aria-label="Back" className={iconBtn} disabled={!hasPage} onClick={() => browserNav("back").catch(fail)}>
        <Icon d="M15 6l-6 6 6 6" />
      </button>
      <button type="button" aria-label="Forward" className={iconBtn} disabled={!hasPage} onClick={() => browserNav("forward").catch(fail)}>
        <Icon d="M9 6l6 6-6 6" />
      </button>
      <button type="button" aria-label="Reload" className={iconBtn} disabled={!hasPage} onClick={() => browserNav("reload").catch(fail)}>
        <Icon d="M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5" />
      </button>

      <div data-tour="browse-address" className="flex-[1_1_320px] min-w-0 flex items-center gap-[8px] px-[12px] h-[36px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-bg)]">
        {secure && (
          <svg role="img" aria-label="Secure page" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#7EDDB0" strokeWidth="2" className="shrink-0">
            <rect x="5" y="11" width="14" height="9" rx="2" />
            <path d="M8 11V8a4 4 0 0 1 8 0v3" />
          </svg>
        )}
        <label htmlFor="tt-address" className="sr-only">
          Address
        </label>
        <input
          id="tt-address"
          value={address}
          placeholder="Search or type a web address"
          spellCheck={false}
          autoComplete="off"
          onFocus={(e) => {
            editing.current = true;
            e.currentTarget.select();
          }}
          onBlur={() => {
            editing.current = false;
          }}
          onChange={(e) => {
            editing.current = true;
            setAddress(e.target.value);
          }}
          onKeyDown={onKeyDown}
          className="flex-1 min-w-0 border-0 bg-transparent text-[var(--tt-text)] outline-none text-[14px]"
        />
        <button
          type="button"
          data-bookmark-star
          data-tour="bookmark-star"
          aria-label={bookmarked ? "Remove bookmark" : "Bookmark this page"}
          aria-pressed={bookmarked}
          onClick={onToggleBookmark}
          disabled={!hasPage}
          className="border-0 bg-transparent text-[var(--tt-accent)] p-[4px] disabled:opacity-40"
        >
          <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill={bookmarked ? "currentColor" : "none"} stroke="currentColor" strokeWidth="2" strokeLinejoin="round">
            <path d="M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z" />
          </svg>
        </button>
      </div>

      <button
        type="button"
        data-tour="grab-button"
        aria-haspopup="menu"
        aria-expanded={grabMenuOpen}
        onClick={() => {
          setMenuOpen(false);
          setGrabMenuOpen((o) => !o);
        }}
        disabled={!hasPage || grabbing || running}
        className="h-[36px] px-[16px] rounded-[9px] border-0 bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold shrink-0 disabled:opacity-50"
      >
        {grabbing && !running ? "Grabbing…" : "Grab"}
      </button>

      {running ? (
        <button
          type="button"
          onClick={onStop}
          className="h-[36px] px-[14px] rounded-[9px] border border-[var(--tt-border)] bg-transparent text-[var(--tt-text)] shrink-0"
        >
          Stop · {batch.done} of {batch.total}
        </button>
      ) : (
        <button
            type="button"
            data-tour="grab-next"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            disabled={!hasPage || grabbing}
            onClick={() => {
              setGrabMenuOpen(false);
              setMenuOpen((o) => !o);
            }}
            className="h-[36px] px-[14px] rounded-[9px] border border-[var(--tt-border)] bg-transparent text-[var(--tt-text)] disabled:opacity-50"
          >
            Grab next…
          </button>
      )}

      {running && (
        <div
          role="alert"
          className="basis-full px-[12px] py-[8px] rounded-[8px] border border-[var(--tt-accent)] bg-[var(--tt-sel)] text-[13px] font-semibold"
        >
          Stay on this page until grabbing finishes — leaving it stops grabbing.
        </div>
      )}

      {/* An in-flow row, not a popover: the page view below the toolbar would hide a popover. */}
      {grabMenuOpen && !running && (
        <div
          role="menu"
          aria-label="Grab"
          onKeyDown={(e) => e.key === "Escape" && setGrabMenuOpen(false)}
          className="basis-full flex flex-wrap items-center justify-end gap-[8px] pt-[4px]"
        >
          <span className="text-[12px] text-[var(--tt-muted)] mr-auto">What is this page?</span>
          {(["chapter", "summary"] as const).map((kind) => (
            <button
              key={kind}
              type="button"
              role="menuitem"
              onClick={() => {
                setGrabMenuOpen(false);
                onGrab(kind);
              }}
              className="h-[32px] px-[12px] rounded-[8px] border border-[var(--tt-border)] text-[13px] hover:bg-[var(--tt-sel)]"
            >
              {kind === "chapter" ? "Chapter" : "Summary"}
            </button>
          ))}
          <button
            type="button"
            onClick={() => setGrabMenuOpen(false)}
            className="h-[32px] px-[10px] rounded-[8px] text-[13px] text-[var(--tt-muted)]"
          >
            Cancel
          </button>
        </div>
      )}

      {menuOpen && !running && (
        <div
          role="menu"
          aria-label="Grab next"
          onKeyDown={(e) => e.key === "Escape" && setMenuOpen(false)}
          className="basis-full flex flex-wrap items-center justify-end gap-[8px] pt-[4px]"
        >
          <span className="text-[12px] text-[var(--tt-muted)] mr-auto">
            Grab this chapter and the ones after it, following each page's next-chapter link:
          </span>
          {splitLimit > 0 && (
            <label className="basis-full flex items-center justify-end gap-[8px] text-[13px]">
              <input type="checkbox" checked={split} onChange={(e) => setSplit(e.target.checked)} />
              Split long chapters into parts
            </label>
          )}
          {BATCH_SIZES.map((n) => (
            <button
              key={n}
              type="button"
              role="menuitem"
              onClick={() => {
                setMenuOpen(false);
                onGrabNext(n, splitLimit > 0 && split);
              }}
              className="h-[32px] px-[12px] rounded-[8px] border border-[var(--tt-border)] text-[13px] hover:bg-[var(--tt-sel)]"
            >
              {n} chapters
            </button>
          ))}
          <button
            type="button"
            onClick={() => setMenuOpen(false)}
            className="h-[32px] px-[10px] rounded-[8px] text-[13px] text-[var(--tt-muted)]"
          >
            Cancel
          </button>
        </div>
      )}
    </div>
  );
}
