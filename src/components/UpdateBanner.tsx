import { useEffect, useState } from "react";
import { installUpdate, onUpdateReady, type UpdateInfo } from "@/lib/ipc";

export default function UpdateBanner() {
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const un = onUpdateReady(setUpdate);
    return () => {
      un.then((f) => f()).catch(() => {});
    };
  }, []);

  if (!update) return null;

  async function install() {
    setBusy(true);
    setError(null);
    try {
      await installUpdate();
    } catch (e) {
      setBusy(false);
      setError((e as { message?: string })?.message ?? "The update couldn't be installed.");
    }
  }

  return (
    <div
      role="status"
      className="fixed bottom-[16px] right-[16px] z-50 flex items-center gap-[12px] px-[16px] py-[12px] rounded-[12px] bg-[var(--tt-panel)] border border-[var(--tt-border)] shadow-lg text-[14px]"
    >
      <span>
        Update ready: Transtato {update.version} (you have {update.current})
        {error && <span className="block text-[12px] text-[var(--tt-muted)]">{error}</span>}
      </span>
      <button
        type="button"
        onClick={install}
        disabled={busy}
        className="px-[12px] py-[6px] rounded-[8px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] text-[13px] disabled:opacity-50"
      >
        {busy ? "Installing…" : "Install"}
      </button>
      <button
        type="button"
        onClick={() => setUpdate(null)}
        aria-label="Dismiss"
        className="px-[8px] py-[6px] text-[var(--tt-muted)] text-[13px]"
      >
        Not now
      </button>
    </div>
  );
}
