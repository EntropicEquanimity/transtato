import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import type { ChapterRow, ChapterStatus } from "@/lib/ipc";

export const statusLabels: Record<ChapterStatus, string> = {
  raw: "Raw",
  drafted: "Drafted",
  edited: "Edited",
  proofread: "Proofread",
  ready: "Ready",
};

/** Every status, in workflow order. */
export const chapterStatuses = Object.keys(statusLabels) as ChapterStatus[];

const tone: Record<ChapterStatus, string> = {
  raw: "#8A91A0",
  drafted: "#D9A21F",
  edited: "#3F82E0",
  proofread: "#9461E0",
  ready: "#26A56B",
};

export function StatusChip({ status }: { status: ChapterStatus }) {
  return (
    <span
      className="inline-block px-[10px] py-[4px] rounded-full text-[12px] font-medium"
      style={{
        color: tone[status],
        background: `color-mix(in srgb, ${tone[status]} 16%, transparent)`,
      }}
    >
      {statusLabels[status]}
    </span>
  );
}

function RowMenu({ label, onDelete }: { label: string; onDelete: () => void }) {
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState<{ top: number; left: number }>({ top: 0, left: 0 });
  const box = useRef<HTMLDivElement>(null);
  const btn = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    const hide = () => setOpen(false);
    document.addEventListener("mousedown", close);
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    return () => {
      document.removeEventListener("mousedown", close);
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
    };
  }, [open]);
  function toggle() {
    if (!open && btn.current) {
      // Fixed positioning escapes the table container's overflow clipping.
      const r = btn.current.getBoundingClientRect();
      const w = 120;
      const h = 48;
      const below = r.bottom + 4;
      const top = below + h > window.innerHeight ? Math.max(4, r.top - 4 - h) : below;
      setPos({ top, left: Math.max(4, r.right - w) });
    }
    setOpen((o) => !o);
  }
  return (
    <div ref={box} className="relative inline-block" onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
      <button
        type="button"
        ref={btn}
        aria-label={`Menu for ${label}`}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={toggle}
        className="px-[8px] py-[2px] rounded-[7px] text-[16px] text-[var(--tt-muted)] hover:bg-[var(--tt-sel)]"
      >
        ⋯
      </button>
      {open && (
        <div
          role="menu"
          style={{ position: "fixed", top: pos.top, left: pos.left }}
          className="z-50 w-[120px] py-[4px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)] shadow-lg text-left"
        >
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onDelete();
            }}
            className="w-full text-left px-[12px] py-[7px] text-[13px] hover:bg-[var(--tt-sel)] text-[var(--tt-text)]"
          >
            Delete
          </button>
        </div>
      )}
    </div>
  );
}

export default function ChapterTable({
  rows,
  onDelete,
  selected,
  onToggle,
  onToggleAll,
}: {
  rows: ChapterRow[];
  onDelete?: (row: ChapterRow) => void;
  selected?: ReadonlySet<number>;
  onToggle?: (id: number) => void;
  onToggleAll?: () => void;
}) {
  const selectable = !!selected && !!onToggle;
  const allOn = selectable && rows.length > 0 && rows.every((r) => selected.has(r.id));
  const navigate = useNavigate();
  if (rows.length === 0) {
    return (
      <p className="p-[16px] border border-[var(--tt-border)] rounded-[14px] text-[var(--tt-muted)]">
        No chapters here yet. Grab one in Browse, or pick a different filter.
      </p>
    );
  }
  const th = "px-[16px] py-[12px] font-medium";
  return (
    <div className="overflow-x-auto border border-[var(--tt-border)] rounded-[14px]">
      <table className="w-full min-w-[520px] border-collapse text-[13px]">
        <thead>
          <tr className="bg-[var(--tt-nav)] text-[var(--tt-muted)] text-left">
            {selectable && (
              <th scope="col" className="pl-[16px] pr-[4px] py-[12px] w-[1%]">
                <input
                  type="checkbox"
                  aria-label="Select all chapters"
                  checked={allOn}
                  onChange={() => onToggleAll?.()}
                />
              </th>
            )}
            <th scope="col" className={th}>Chapter</th>
            <th scope="col" className={th}>Novel</th>
            <th scope="col" className={th}>Status</th>
            <th scope="col" className={`${th} text-right`}>Updated</th>
            <th scope="col" className={th}><span className="sr-only">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr
              key={r.id}
              onClick={() => navigate(`/translate/${r.id}`)}
              className="border-t border-[var(--tt-border)] cursor-pointer hover:bg-[var(--tt-sel)]"
            >
              {selectable && (
                <td className="pl-[16px] pr-[4px] py-[12px]" onClick={(e) => e.stopPropagation()}>
                  <input
                    type="checkbox"
                    aria-label={
                      r.kind === "summary"
                        ? "Select summary"
                        : `Select chapter ${r.number}${r.part != null ? ` part ${r.part}` : ""}`
                    }
                    checked={selected.has(r.id)}
                    onChange={() => onToggle(r.id)}
                  />
                </td>
              )}
              <td className="px-[16px] py-[12px]">
                <button type="button" className="font-medium text-left cursor-pointer">
                  {r.kind === "summary"
                    ? `Summary${r.titleEn || r.titleSrc ? ` · ${r.titleEn || r.titleSrc}` : ""}`
                    : `${r.number}${r.part != null ? ` · Part ${r.part}` : ""} · ${r.titleEn || r.titleSrc}`}
                </button>
              </td>
              <td className="px-[16px] py-[12px]">{r.novelTitle}</td>
              <td className="px-[16px] py-[12px]">
                <StatusChip status={r.status} />
              </td>
              <td className="px-[16px] py-[12px] text-right text-[var(--tt-muted)]">
                {r.updatedAt.slice(0, 10)}
              </td>
              <td className="px-[8px] py-[12px] text-right" onClick={(e) => e.stopPropagation()}>
                {onDelete && <RowMenu label={r.kind === "summary" ? "summary" : `chapter ${r.number}`} onDelete={() => onDelete(r)} />}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
