import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { getSetting, setSetting } from "@/lib/ipc";

/**
 * One-time notice shown the first time the free Google Translate runs.
 * Calls onContinue straight away if it was already seen.
 */
export default function GoogleNotice({ onContinue }: { onContinue: () => void }) {
  const navigate = useNavigate();
  const [show, setShow] = useState(false);

  useEffect(() => {
    let live = true;
    getSetting<boolean>("googleNoticeSeen", false).then((seen) => {
      if (!live) return;
      if (seen) onContinue();
      else setShow(true);
    });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function markSeen() {
    try {
      await setSetting("googleNoticeSeen", true);
    } catch {
      /* the notice just shows again next time */
    }
  }

  async function cont() {
    await markSeen();
    setShow(false);
    onContinue();
  }

  async function setup(which: "deepl" | "gemini") {
    await markSeen();
    navigate(`/settings/engines?setup=${which}`);
  }

  if (!show) return null;
  const btn = "px-[14px] py-[8px] rounded-[9px] border border-[var(--tt-border)]";
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="gn-h"
        className="w-[460px] max-w-[92vw] flex flex-col gap-[12px] p-[22px] rounded-[14px] bg-[var(--tt-panel)] border border-[var(--tt-border)] text-[var(--tt-text)]"
      >
        <h2 id="gn-h" className="text-[18px] font-semibold">
          About the free Google Translate
        </h2>
        <p className="text-[14px] leading-[1.6] text-[var(--tt-muted)]">
          This is an unofficial way of using Google Translate. It may stop working at any time, and
          it goes against Google's terms of use. It's fine to try, but for steady work we suggest
          setting up DeepL or Gemini.
        </p>
        <div className="flex flex-wrap justify-end gap-[10px]">
          <button type="button" className={btn} onClick={() => setup("deepl")}>
            Set up DeepL
          </button>
          <button type="button" className={btn} onClick={() => setup("gemini")}>
            Set up Gemini
          </button>
          <button
            type="button"
            onClick={cont}
            className="px-[14px] py-[8px] rounded-[9px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold"
          >
            Continue
          </button>
        </div>
      </div>
    </div>
  );
}
