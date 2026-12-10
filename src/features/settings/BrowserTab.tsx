import { useEffect, useState } from "react";
import { forgetLogins, getSetting, setSetting } from "@/lib/ipc";

export default function BrowserTab() {
  const [forgetOnClose, setForgetOnClose] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    getSetting<boolean>("forgetLoginsOnClose", false).then(setForgetOnClose);
  }, []);

  function toggle() {
    const next = !forgetOnClose;
    setForgetOnClose(next);
    setSetting("forgetLoginsOnClose", next).catch(() => {});
  }

  async function forgetNow() {
    try {
      await forgetLogins();
      setNote("Done. You are signed out of every site in the built-in browser.");
    } catch {
      setNote("Couldn't do that just now. Try again.");
    }
  }

  return (
    <div className="max-w-[760px] flex flex-col gap-[16px]">
      <p className="text-[13px] text-[var(--tt-muted)]">
        The built-in browser remembers your sign-ins so you don't have to log in every time.
      </p>
      <div className="flex items-center gap-[12px] p-[14px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)]">
        <span className="flex-1 text-[14px]">Forget my logins when I close the app</span>
        <button
          type="button"
          role="switch"
          aria-checked={forgetOnClose}
          aria-label="Forget my logins when I close the app"
          onClick={toggle}
          className={`w-[38px] h-[22px] rounded-full relative ${
            forgetOnClose ? "bg-[var(--tt-accent)]" : "bg-[var(--tt-border)]"
          }`}
        >
          <span
            className="absolute top-[3px] w-[16px] h-[16px] rounded-full bg-[var(--tt-bg)] transition-all"
            style={{ left: forgetOnClose ? 19 : 3 }}
          />
        </button>
      </div>
      <div>
        <button
          type="button"
          onClick={forgetNow}
          className="px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px]"
        >
          Forget logins now
        </button>
        {note && (
          <p role="status" className="text-[13px] mt-[8px]">
            {note}
          </p>
        )}
      </div>
    </div>
  );
}
