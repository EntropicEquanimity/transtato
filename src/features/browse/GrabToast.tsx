import { useEffect, useRef, useState } from "react";
import type { BatchProgress, BatchStopReason } from "@/lib/ipc";

export type ToastState =
  | {
      kind: "saved";
      chapterId: number;
      chapterNumber: number;
      paragraphs: number;
      novelTitle: string | null;
      /** A summary page, not a chapter. */
      summary?: boolean;
    }
  | { kind: "garbled"; reason: string }
  | { kind: "error"; message: string }
  | { kind: "batch"; progress: BatchProgress }
  | { kind: "wp"; ok: boolean; heading: string; detail: string };

const stopText: Record<BatchStopReason, string> = {
  noNextUrl: "There was no next-chapter link to follow.",
  garbled: "A page had scrambled text, so it wasn't saved.",
  loginWall: "A page had almost no text. You may need to sign in or unlock the chapter.",
  error: "Something went wrong.",
  stopped: "You stopped it.",
};

function Badge({ ok }: { ok: boolean }) {
  return (
    <span
      aria-hidden="true"
      className="w-[22px] h-[22px] rounded-full flex items-center justify-center text-[13px] shrink-0"
      style={ok ? { background: "#11291F", color: "#7EDDB0" } : { background: "var(--tt-sel)", color: "var(--tt-ink)" }}
    >
      {ok ? "✓" : "!"}
    </span>
  );
}

export default function GrabToast({
  toast,
  onClose,
  onTranslate,
  autoHideMs = 5000,
  embedded = false,
}: {
  toast: ToastState;
  onClose: () => void;
  /** "Translate now" on a grabbed chapter. */
  onTranslate: (chapterId: number) => void;
  autoHideMs?: number;
  /** Drawn in its own webview sized to the card: no shadow or slide, which would be clipped. */
  embedded?: boolean;
}) {
  const [hovered, setHovered] = useState(false);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  // Hide after autoHideMs; hovering pauses the clock and leaving restarts it.
  useEffect(() => {
    if (hovered || autoHideMs <= 0) return;
    const id = setTimeout(() => closeRef.current(), autoHideMs);
    return () => clearTimeout(id);
  }, [hovered, autoHideMs, toast]);

  let ok = true;
  let heading: string;
  let detail: string;
  let translateId: number | null = null;

  switch (toast.kind) {
    case "saved": {
      heading = toast.summary ? "Summary grabbed" : `Chapter ${toast.chapterNumber} grabbed`;
      const parts = [
        `${toast.paragraphs} paragraph${toast.paragraphs === 1 ? "" : "s"}`,
        "no garbled text",
      ];
      if (toast.novelTitle) parts.push(`added to ${toast.novelTitle}`);
      detail = parts.join(" · ");
      translateId = toast.chapterId;
      break;
    }
    case "garbled":
      ok = false;
      heading = "Scrambled text: nothing was saved";
      detail = toast.reason;
      break;
    case "error":
      ok = false;
      heading = "Couldn't grab this page";
      detail = toast.message;
      break;
    case "wp":
      ok = toast.ok;
      heading = toast.heading;
      detail = toast.detail;
      break;
    case "batch": {
      const p = toast.progress;
      ok = !p.stoppedReason || p.stoppedReason === "noNextUrl";
      heading = `Grabbed ${p.done} of ${p.total} chapters`;
      detail = p.stoppedReason
        ? [stopText[p.stoppedReason], p.message].filter(Boolean).join(" ")
        : "All done. Find them in your Library.";
      break;
    }
  }

  return (
    <div
      role="status"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className={`animate-in fade-in duration-200 w-[360px] max-w-full box-border p-[14px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] flex flex-col gap-[10px] ${
        embedded ? "" : "slide-in-from-bottom-4 shadow-lg"
      }`}
    >
      <div className="flex items-center gap-[8px]">
        <Badge ok={ok} />
        <span className="font-semibold text-[var(--tt-text)]">{heading}</span>
        <button
          type="button"
          onClick={onClose}
          aria-label="Dismiss"
          className="ml-auto border-0 bg-transparent text-[var(--tt-muted)] text-[16px]"
        >
          ×
        </button>
      </div>
      <span className="text-[13px] text-[var(--tt-muted)]">{detail}</span>
      <div className="flex gap-[8px]">
        {translateId !== null && (
          <button
            type="button"
            onClick={() => translateId !== null && onTranslate(translateId)}
            className="flex-1 p-[9px] rounded-[8px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold"
          >
            Translate now
          </button>
        )}
        <button
          type="button"
          onClick={onClose}
          className="flex-1 p-[9px] rounded-[8px] border border-[var(--tt-border)] bg-transparent text-[var(--tt-text)]"
        >
          Keep browsing
        </button>
      </div>
    </div>
  );
}
