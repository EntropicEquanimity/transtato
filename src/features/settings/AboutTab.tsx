import { useEffect, useState } from "react";
import { appVersion, openExternal } from "@/lib/ipc";
import logo from "@/assets/transtato-logo.png";
import UpdateCheck from "./UpdateCheck";

export const SPONSOR_URL = "https://www.instagram.com/buildwithliann/";
export const REPO_URL = "https://github.com/EntropicEquanimity/transtato";

export default function AboutTab() {
  const [version, setVersion] = useState("0.1.0");

  useEffect(() => {
    appVersion().then(setVersion).catch(() => {});
  }, []);

  const link = (url: string, text: string) => (
    <a
      href={url}
      onClick={(e) => {
        e.preventDefault();
        openExternal(url);
      }}
      className="text-[var(--tt-ink)] underline"
    >
      {text}
    </a>
  );

  return (
    <div className="max-w-[760px] flex flex-col gap-[16px]">
      <img src={logo} alt="Transtato" className="max-w-[220px] w-full h-auto" />
      <div className="flex items-center gap-[14px] p-[16px] rounded-[12px] bg-[var(--tt-panel)] border border-[var(--tt-border)]">
        <div
          aria-hidden
          className="w-[44px] h-[44px] rounded-[12px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] font-bold flex items-center justify-center text-[22px]"
        >
          T
        </div>
        <div className="flex-1">
          <div className="text-[16px] font-semibold">Transtato</div>
          <div className="text-[13px] text-[var(--tt-muted)]">Version {version}</div>
        </div>
        <UpdateCheck label="Check for updates" />
      </div>

      <p className="text-[13px] text-[var(--tt-muted)]">
        Transtato works with text only: webtoons, manga and manhwa aren't supported.
      </p>

      <div className="p-[16px] rounded-[12px] bg-[var(--tt-panel)] border border-[var(--tt-border)] flex flex-col gap-[4px]">
        <span className="text-[11px] tracking-wider text-[var(--tt-muted)]">SPONSORED BY</span>
        <span className="text-[16px] font-semibold">Sponsored by Build with Liann</span>
        <span className="text-[13px] text-[var(--tt-muted)]">
          Transtato is free and open source thanks to its sponsor.
        </span>
        <span className="text-[13px]">{link(SPONSOR_URL, SPONSOR_URL)}</span>
      </div>

      <div className="p-[16px] rounded-[12px] bg-[var(--tt-panel)] border border-[var(--tt-border)] flex flex-col gap-[8px]">
        <h2 className="text-[15px] font-semibold">Credits</h2>
        <p className="text-[13px] text-[var(--tt-muted)] leading-[1.6]">
          Built with Tauri and Mozilla Readability. Dictionaries: CC-CEDICT and JMdict (CC BY-SA 4.0). Fonts: Inter and
          Noto Sans SC (SIL Open Font License).
        </p>
        <p className="text-[13px] text-[var(--tt-muted)] leading-[1.6]">
          Licensed under GPL-3.0. Source code: {link(REPO_URL, "github.com/EntropicEquanimity/transtato")}
        </p>
      </div>
    </div>
  );
}
