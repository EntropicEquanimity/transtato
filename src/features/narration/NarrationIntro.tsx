import { langNames } from "./useNarration";
import type { Lang } from "@/lib/ipc";

export default function NarrationIntro({
  lang,
  missingVoice,
  onClose,
}: {
  lang: Lang;
  missingVoice: boolean;
  onClose: () => void;
}) {
  return (
    <div
      role="dialog"
      aria-label="Read aloud"
      className="max-w-[760px] mb-[10px] p-[14px] rounded-[10px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[14px] text-[var(--tt-text)] flex flex-col gap-[8px]"
    >
      <p className="font-semibold">Read aloud</p>
      <p>
        This reads the original text aloud with Windows' voices. Use Read draft to hear the English drafts.
        Better voices can be downloaded in Settings → Narration.
      </p>
      {missingVoice && (
        <p role="alert" className="text-[var(--tt-ink)]">
          Windows has no {langNames[lang]} voice. Add one in Windows Settings → Time & Language → Speech.
        </p>
      )}
      <div>
        <button
          type="button"
          onClick={onClose}
          className="px-[12px] py-[6px] rounded-[8px] border border-[var(--tt-border)] text-[var(--tt-text)]"
        >
          Got it
        </button>
      </div>
    </div>
  );
}
