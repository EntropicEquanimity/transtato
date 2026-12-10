import { formatButtons, type FormatKind } from "./format";

export default function FormatToolbar({ onFormat }: { onFormat: (kind: FormatKind) => void }) {
  return (
    <div role="toolbar" aria-label="Formatting" className="flex flex-wrap gap-[6px]">
      {formatButtons.map((b) => (
        <button
          key={b.kind}
          type="button"
          aria-label={b.label}
          title={`${b.label} (${b.shortcut})`}
          // Keep the selection in the draft box while clicking.
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onFormat(b.kind)}
          className="min-w-[34px] px-[9px] py-[5px] rounded-[7px] border border-[var(--tt-border)] text-[13px] text-[var(--tt-text)]"
          style={{
            fontWeight: b.kind === "bold" ? 700 : 500,
            fontStyle: b.kind === "italic" ? "italic" : "normal",
            textDecoration: b.kind === "strike" ? "line-through" : "none",
          }}
        >
          {b.glyph}
        </button>
      ))}
    </div>
  );
}
