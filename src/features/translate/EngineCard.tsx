import { useMemo } from "react";
import { useNavigate } from "react-router-dom";
import type { EngineInfo } from "@/lib/ipc";
import type { Segment } from "@/lib/diff";
import { splitByGlossary } from "@/features/glossary/highlight";

export interface CardError {
  kind: string;
  message: string;
}

const friendly: Record<string, (n: string) => string> = {
  badKey: (n) => `${n} didn't accept your key. Check it in Settings.`,
  quotaExceeded: (n) => `${n} has reached its limit for now.`,
  rateLimited: (n) => `${n} is busy right now. Wait a minute and try again.`,
  blocked: (n) => `${n} refused the request.`,
  network: (n) => `Couldn't reach ${n}. Check your internet connection.`,
  badResponse: (n) => `${n} sent back something unexpected.`,
};

/** Case-insensitive pattern over the swapped-in targets, longest first. */
function buildUsedPattern(used: string[]): RegExp | null {
  const list = [...new Set(used.filter((u) => u.length > 0))].sort((a, b) => b.length - a.length);
  if (list.length === 0) return null;
  return new RegExp(list.map((u) => u.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|"), "gi");
}

export default function EngineCard({
  engine,
  segments,
  loading,
  error,
  misses = [],
  used = [],
  onUse,
}: {
  engine: EngineInfo;
  segments: Segment[] | null;
  loading: boolean;
  error: CardError | null;
  /** Glossary terms this engine ignored. */
  misses?: string[];
  /** English targets swapped in from the glossary; underlined in the output. */
  used?: string[];
  onUse: () => void;
}) {
  const navigate = useNavigate();
  const usedPattern = useMemo(() => buildUsedPattern(used), [used]);
  const runs = (text: string) =>
    splitByGlossary(text, usedPattern).map((r, i) =>
      r.term ? (
        <span
          key={i}
          title="From your glossary"
          className="underline decoration-dotted decoration-[var(--tt-muted)] underline-offset-2"
        >
          {r.text}
        </span>
      ) : (
        r.text
      )
    );
  const hasText = !!segments && segments.some((s) => s.text.length > 0);
  const googleBlocked = engine.id === "google_free" && error?.kind === "blocked";
  const message = googleBlocked
    ? "Google Translate isn't responding right now"
    : error
      ? error.message || (friendly[error.kind]?.(engine.name) ?? `${engine.name} had a problem.`)
      : null;

  return (
    <div
      data-testid="engine-card"
      className="flex flex-col gap-[8px] p-[12px] rounded-[10px] border border-[var(--tt-border)] bg-[var(--tt-panel)]"
    >
      <div className="flex items-center gap-[8px]">
        <span
          aria-hidden
          data-testid="engine-dot"
          className="w-[8px] h-[8px] rounded-full"
          style={{ background: engine.color }}
        />
        <span className="text-[12px] font-semibold">{engine.name}</span>
        <button
          type="button"
          onClick={onUse}
          disabled={!hasText}
          aria-label={`Use ${engine.name}`}
          className="ml-auto px-[10px] py-[4px] rounded-[6px] border border-[var(--tt-border)] text-[12px] disabled:opacity-40"
        >
          Use
        </button>
      </div>
      {hasText && (
        <p data-engine-output className="leading-[1.6] text-[var(--tt-text)] whitespace-pre-wrap">
          {segments!.map((s, i) =>
            s.unique ? (
              <mark
                key={i}
                className="rounded-[3px] px-[2px]"
                style={{ background: "color-mix(in srgb, var(--tt-accent) 22%, transparent)", color: "var(--tt-ink)" }}
              >
                {runs(s.text)}
              </mark>
            ) : (
              <span key={i}>{runs(s.text)}</span>
            )
          )}
        </p>
      )}
      {hasText && misses.length > 0 && (
        <p className="text-[12px] text-[var(--tt-muted)]">Ignored glossary: {misses.join(", ")}</p>
      )}
      {!hasText && loading && !error && (
        <p className="text-[13px] text-[var(--tt-muted)]">Translating…</p>
      )}
      {error && (
        <div role="alert" className="flex flex-col gap-[8px] text-[13px]">
          <p className="text-[var(--tt-muted)]">{message}</p>
          {googleBlocked && (
            <div className="flex flex-wrap gap-[8px]">
              <button
                type="button"
                onClick={() => navigate("/settings/engines?setup=deepl")}
                className="px-[10px] py-[5px] rounded-[6px] border border-[var(--tt-border)]"
              >
                Set up DeepL
              </button>
              <button
                type="button"
                onClick={() => navigate("/settings/engines?setup=gemini")}
                className="px-[10px] py-[5px] rounded-[6px] border border-[var(--tt-border)]"
              >
                Set up Gemini
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
