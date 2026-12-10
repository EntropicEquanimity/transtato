import { useEffect, useState } from "react";
import { getSetting, goBack, setSetting } from "@/lib/ipc";
import UpdateCheck from "./UpdateCheck";

type UpdateMode = "Tell" | "Auto" | "Off";

const modes: { id: UpdateMode; label: string; desc: string }[] = [
  { id: "Tell", label: "Tell me when there is an update", desc: "You choose when to install it." },
  { id: "Auto", label: "Update automatically", desc: "Installs the next time the app restarts." },
  { id: "Off", label: "Never check", desc: "You can still check by hand." },
];

export default function UpdatesTab() {
  const [mode, setMode] = useState<UpdateMode>("Tell");
  const [beta, setBeta] = useState(false);
  const [backMessage, setBackMessage] = useState<string | null>(null);

  useEffect(() => {
    getSetting<UpdateMode>("updateMode", "Tell").then(setMode);
    getSetting<boolean>("betaUpdates", false).then(setBeta);
  }, []);

  function chooseMode(m: UpdateMode) {
    setMode(m);
    setSetting("updateMode", m).catch(() => {});
  }
  function toggleBeta() {
    const next = !beta;
    setBeta(next);
    setSetting("betaUpdates", next).catch(() => {});
  }

  async function doGoBack() {
    if (!window.confirm("Go back to the previous version? Transtato will close and install it.")) return;
    try {
      await goBack();
    } catch (e) {
      setBackMessage((e as { message?: string })?.message ?? "Couldn't go back.");
    }
  }

  return (
    <div className="max-w-[760px] flex flex-col gap-[16px]">
      <fieldset className="flex flex-col gap-[10px]">
        <legend className="text-[15px] font-semibold mb-[6px]">How to handle updates</legend>
        {modes.map((m) => (
          <label key={m.id} className="flex items-start gap-[10px] text-[14px]">
            <input
              type="radio"
              name="updateMode"
              checked={mode === m.id}
              onChange={() => chooseMode(m.id)}
              className="mt-[4px]"
            />
            <span>
              {m.label}
              <span className="block text-[12px] text-[var(--tt-muted)]">{m.desc}</span>
            </span>
          </label>
        ))}
      </fieldset>
      <div className="flex items-center gap-[12px] p-[14px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)]">
        <span className="flex-1 text-[14px]">
          Also offer early versions
          <span className="block text-[12px] text-[var(--tt-muted)]">
            Early versions have new features first but may have more bugs.
          </span>
        </span>
        <button
          type="button"
          role="switch"
          aria-checked={beta}
          aria-label="Also offer early versions"
          onClick={toggleBeta}
          className={`w-[38px] h-[22px] rounded-full relative ${beta ? "bg-[var(--tt-accent)]" : "bg-[var(--tt-border)]"}`}
        >
          <span
            className="absolute top-[3px] w-[16px] h-[16px] rounded-full bg-[var(--tt-bg)] transition-all"
            style={{ left: beta ? 19 : 3 }}
          />
        </button>
      </div>
      <UpdateCheck />
      <div>
        <button
          type="button"
          onClick={doGoBack}
          className="px-[12px] py-[7px] rounded-[8px] border border-[var(--tt-border)] text-[13px]"
        >
          Go back to the previous version
        </button>
        <p className="text-[12px] text-[var(--tt-muted)] mt-[6px]">
          Installs the version before this one. Your library is kept; if the older version can't read it, your
          backup from before the update is put back.
        </p>
        {backMessage && <p className="text-[13px] mt-[6px]">{backMessage}</p>}
      </div>
    </div>
  );
}
