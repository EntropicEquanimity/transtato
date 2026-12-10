import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@/lib/ipc";
import potato from "@/assets/potato-32.png";

/** Run a window call only inside the real app; do nothing in a plain browser or jsdom. */
function withWindow(run: (w: ReturnType<typeof getCurrentWindow>) => unknown) {
  if (!isTauri()) return;
  try {
    Promise.resolve(run(getCurrentWindow())).catch(() => {});
  } catch {
    // no window to talk to
  }
}

function CaptionButton({
  label,
  onClick,
  danger,
  children,
}: {
  label: string;
  onClick: () => void;
  danger?: boolean;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={[
        "w-[46px] h-full flex items-center justify-center text-[var(--tt-text)] transition-colors",
        danger
          ? "hover:bg-[#C42B1C] hover:text-white"
          : "hover:bg-[var(--tt-sel)]",
      ].join(" ")}
    >
      {children}
    </button>
  );
}

const icon = { width: 10, height: 10, viewBox: "0 0 10 10", fill: "none", stroke: "currentColor", strokeWidth: 1 } as const;

/** The app's own 32 px title bar (the native one is turned off in tauri.conf.json). */
export default function TitleBar() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | undefined;
    let gone = false;
    try {
      const w = getCurrentWindow();
      const sync = () =>
        Promise.resolve(w.isMaximized())
          .then((m) => !gone && setMaximized(!!m))
          .catch(() => {});
      sync();
      Promise.resolve(w.onResized(sync))
        .then((u) => {
          if (gone) u();
          else unlisten = u;
        })
        .catch(() => {});
    } catch {
      // not in a window
    }
    return () => {
      gone = true;
      unlisten?.();
    };
  }, []);

  return (
    <div
      data-tauri-drag-region
      className="relative h-[32px] shrink-0 flex items-center justify-between bg-[var(--tt-nav)] border-b border-[var(--tt-border)] text-[var(--tt-text)] select-none"
    >
      {!maximized && (
        <div
          data-testid="resize-top"
          className="absolute top-0 left-0 right-0 h-[4px] z-10 cursor-ns-resize"
          onMouseDown={() => withWindow((w) => w.startResizeDragging("North"))}
        />
      )}
      <div data-tauri-drag-region className="flex items-center gap-[8px] pl-[10px] h-full flex-1">
        <img src={potato} alt="" width={16} height={16} className="pointer-events-none" />
        <span data-tauri-drag-region className="text-[12px] font-medium">
          Transtato
        </span>
      </div>
      <div className="flex h-full">
        <CaptionButton label="Minimize" onClick={() => withWindow((w) => w.minimize())}>
          <svg {...icon} aria-hidden><path d="M0 5.5h10" /></svg>
        </CaptionButton>
        <CaptionButton
          label={maximized ? "Restore" : "Maximize"}
          onClick={() => withWindow((w) => w.toggleMaximize())}
        >
          {maximized ? (
            <svg {...icon} aria-hidden>
              <path d="M2.5 2.5v-2h7v7h-2M0.5 2.5h7v7h-7z" />
            </svg>
          ) : (
            <svg {...icon} aria-hidden><rect x="0.5" y="0.5" width="9" height="9" /></svg>
          )}
        </CaptionButton>
        <CaptionButton label="Close" danger onClick={() => withWindow((w) => w.close())}>
          <svg {...icon} aria-hidden><path d="M0 0l10 10M10 0L0 10" /></svg>
        </CaptionButton>
      </div>
    </div>
  );
}
