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
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);
  return (
    <div ref={box} className="relative inline-block" onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
      <button
        type="button"
        aria-label={`Menu for ${label}`}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="px-[8px] py-[2px] rounded-[7px] text-[16px] text-[var(--tt-muted)] hover:bg-[var(--tt-sel)]"
      >
        ⋯
      </button>
      {open && (
        <div
          role="menu"
          className="absolute right-0 top-full mt-[4px] z-20 w-[120px] py-[4px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)] shadow-lg text-left"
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
}: {
  rows: ChapterRow[];
  onDelete?: (row: ChapterRow) => void;
}) {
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
              <td className="px-[16px] py-[12px]">
                <button type="button" className="font-medium text-left cursor-pointer">
                  {r.number}{r.part != null ? ` · Part ${r.part}` : ""} · {r.titleEn || r.titleSrc}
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
                {onDelete && <RowMenu label={`chapter ${r.number}`} onDelete={() => onDelete(r)} />}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
