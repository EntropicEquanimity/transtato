import { useEffect, useRef, useState } from "react";
import type { NovelStatus } from "@/lib/ipc";

export const novelStatusLabels: Record<NovelStatus, string> = {
  preview: "Pre-view",
  inProgress: "In-Progress",
  complete: "Complete",
  inactive: "Inactive",
};

const statuses: NovelStatus[] = ["preview", "inProgress", "complete", "inactive"];

export default function NovelMenu({
  title,
  status,
  onEdit,
  onStatus,
  onDelete,
}: {
  title: string;
  status: NovelStatus;
  onEdit: () => void;
  onStatus: (s: NovelStatus) => void;
  onDelete: () => void;
}) {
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

  const item =
    "w-full text-left px-[12px] py-[7px] text-[13px] hover:bg-[var(--tt-sel)] text-[var(--tt-text)]";
  const pick = (fn: () => void) => () => {
    setOpen(false);
    fn();
  };
  return (
    <div ref={box} className="relative" onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
      <button
        type="button"
        aria-label={`Menu for ${title}`}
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
          className="absolute right-0 top-full mt-[4px] z-20 w-[170px] py-[4px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)] shadow-lg"
        >
          <button type="button" role="menuitem" className={item} onClick={pick(onEdit)}>
            Edit
          </button>
          <div className="px-[12px] pt-[6px] pb-[2px] text-[11px] text-[var(--tt-muted)]">Status</div>
          {statuses.map((s) => (
            <button
              key={s}
              type="button"
              role="menuitemradio"
              aria-checked={s === status}
              className={item}
              onClick={pick(() => onStatus(s))}
            >
              {s === status ? "✓ " : ""}
              {novelStatusLabels[s]}
            </button>
          ))}
          <div className="my-[4px] border-t border-[var(--tt-border)]" />
          <button type="button" role="menuitem" className={item} onClick={pick(onDelete)}>
            Delete
          </button>
        </div>
      )}
    </div>
  );
}
