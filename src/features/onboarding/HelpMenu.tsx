import { useState } from "react";
import { tourIds, tourNames } from "./tours";
import { useTourStarter } from "./useTour";

/** "Help" at the bottom of the sidebar: replay any walkthrough. */
export default function HelpMenu() {
  const [open, setOpen] = useState(false);
  const start = useTourStarter();

  return (
    <div className="mt-[8px] flex flex-col gap-[4px]">
      {open && (
        <ul
          aria-label="Walkthroughs"
          className="flex flex-col gap-[2px] p-[6px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)]"
        >
          {tourIds.map((id) => (
            <li key={id}>
              <button
                type="button"
                onClick={() => {
                  setOpen(false);
                  start(id);
                }}
                className="w-full text-left px-[8px] py-[7px] rounded-[7px] text-[13px] text-[var(--tt-text)] hover:bg-[var(--tt-sel)]"
              >
                {tourNames[id]}
              </button>
            </li>
          ))}
        </ul>
      )}
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="flex items-center gap-[8px] px-[12px] py-[10px] rounded-lg text-[14px] text-[var(--tt-muted)] hover:text-[var(--tt-text)] text-left"
      >
        Help and tours
      </button>
    </div>
  );
}
