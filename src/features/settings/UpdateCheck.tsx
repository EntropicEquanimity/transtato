import { useState } from "react";
import { checkUpdate, installUpdate, type UpdateInfo } from "@/lib/ipc";

/** Check-now button plus its result (version, notes, Install). Shared by Updates and About. */
export default function UpdateCheck({ label = "Check now" }: { label?: string }) {
  const [busy, setBusy] = useState(false);
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  async function check() {
    setBusy(true);
    setMessage(null);
    setInfo(null);
    try {
      const u = await checkUpdate(true);
      if (u) setInfo(u);
      else setMessage("You're up to date.");
    } catch (e) {
      setMessage((e as { message?: string })?.message ?? "Couldn't check for updates.");
    }
    setBusy(false);
  }
  async function install() {
    setBusy(true);
    try {
      await installUpdate();
    } catch (e) {
      setBusy(false);
      setMessage((e as { message?: string })?.message ?? "The update couldn't be installed.");
    }
  }

  return (
    <div className="flex flex-col gap-[8px]">
      <div>
        <button
          type="button"
          onClick={check}
          disabled={busy}
          className="px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px] disabled:opacity-40"
        >
          {label}
        </button>
      </div>
      {message && <p className="text-[13px] text-[var(--tt-muted)]">{message}</p>}
      {info && (
        <div className="p-[14px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)] flex flex-col gap-[8px]">
          <div className="text-[14px] font-semibold">
            Transtato {info.version} is available (you have {info.current})
          </div>
          {info.notes && (
            <pre className="whitespace-pre-wrap text-[13px] text-[var(--tt-muted)] font-[inherit] max-h-[240px] overflow-auto">
              {info.notes}
            </pre>
          )}
          <div>
            <button
              type="button"
              onClick={install}
              disabled={busy}
              className="px-[12px] py-[7px] rounded-[8px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] text-[13px] disabled:opacity-50"
            >
              Install
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
