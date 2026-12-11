import { useCallback, useEffect, useState } from "react";
import {
  getSetting,
  narrationDownload,
  narrationRemove,
  narrationStatus,
  onNarrationProgress,
  setSetting,
  type Lang,
  type NarrationStatus,
  type NarrationVoice,
} from "@/lib/ipc";
import { langNames, voiceSettingKey } from "@/features/narration/useNarration";
import { englishVoices, pickEnglishVoice } from "@/features/narration/useDraftNarration";

const LANGS: Lang[] = ["zh", "zhHant", "ja", "ko"];

export function formatMb(bytes: number): string {
  return `${Math.max(1, Math.round(bytes / 1_000_000))} MB`;
}

export default function NarrationTab() {
  const [status, setStatus] = useState<NarrationStatus | null>(null);
  const [choice, setChoice] = useState<Partial<Record<Lang, string>>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [enVoices, setEnVoices] = useState<SpeechSynthesisVoice[]>([]);
  const [enChoice, setEnChoice] = useState("windows");

  const refresh = useCallback(async () => {
    try {
      setStatus(await narrationStatus());
    } catch {
      setError("Couldn't read the voice list.");
    }
  }, []);

  useEffect(() => {
    void refresh();
    LANGS.forEach((l) => {
      getSetting<string>(voiceSettingKey(l), "windows").then((v) => setChoice((c) => ({ ...c, [l]: v })));
    });
    const un = onNarrationProgress((p) => setProgress({ done: p.done, total: p.total }));
    return () => {
      void un.then((f) => f());
    };
  }, [refresh]);

  useEffect(() => {
    const s = typeof window !== "undefined" && "speechSynthesis" in window ? window.speechSynthesis : null;
    if (!s) return;
    const load = () => setEnVoices(englishVoices(s.getVoices()));
    load();
    s.addEventListener?.("voiceschanged", load);
    getSetting<string>(voiceSettingKey("en"), "windows").then(setEnChoice).catch(() => {});
    return () => s.removeEventListener?.("voiceschanged", load);
  }, []);

  function pickEnglish(value: string) {
    setEnChoice(value);
    setSetting(voiceSettingKey("en"), value).catch(() => {});
  }

  function pick(lang: Lang, value: string) {
    setChoice((c) => ({ ...c, [lang]: value }));
    setSetting(voiceSettingKey(lang), value).catch(() => {});
  }

  async function download(v: NarrationVoice) {
    setBusy(v.id);
    setError(null);
    setProgress({ done: 0, total: 1 });
    try {
      await narrationDownload(v.id);
    } catch (e) {
      setError((e as { message?: string })?.message ?? "The download didn't finish. Try again.");
    }
    setBusy(null);
    setProgress(null);
    await refresh();
  }

  async function remove(v: NarrationVoice) {
    setError(null);
    try {
      await narrationRemove(v.id);
      // A language can't keep reading with a voice that is gone.
      for (const l of v.languages) if (choice[l] === v.id) pick(l, "windows");
    } catch {
      setError("Couldn't remove that voice.");
    }
    await refresh();
  }

  const voices = status?.voices ?? [];
  const runtimeNote =
    status && !status.runtimeInstalled
      ? `The first voice also downloads the voice engine (${formatMb(status.runtimeSizeBytes)}).`
      : null;

  return (
    <div className="max-w-[760px] flex flex-col gap-[16px]">
      <p className="text-[13px] text-[var(--tt-muted)]">
        Read aloud uses your Windows voices by default. You can download better voices here. Nothing is downloaded
        until you click Download, and everything is stored on this computer.
      </p>

      <section aria-label="Voice for each language" className="flex flex-col gap-[8px]">
        <h2 className="text-[15px] font-semibold">Voice for each language</h2>
        {LANGS.map((lang) => {
          const options = voices.filter((v) => v.installed && v.languages.includes(lang));
          return (
            <label key={lang} className="flex items-center gap-[12px] p-[10px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)]">
              <span className="w-[200px] text-[14px]">{langNames[lang]}</span>
              <select
                aria-label={`Voice for ${langNames[lang]}`}
                value={choice[lang] ?? "windows"}
                onChange={(e) => pick(lang, e.target.value)}
                className="flex-1 px-[8px] py-[6px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-bg)] text-[var(--tt-text)]"
              >
                <option value="windows">Windows voice</option>
                {options.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name}
                  </option>
                ))}
              </select>
            </label>
          );
        })}
      </section>

      <section aria-label="English voice for drafts" className="flex flex-col gap-[8px]">
        <h2 className="text-[15px] font-semibold">English voice for drafts</h2>
        {enVoices.length === 0 ? (
          <p role="status" className="text-[13px] text-[var(--tt-muted)]">
            Windows has no English voice. Add one in Windows Settings → Time &amp; Language → Speech.
          </p>
        ) : (
          <label className="flex items-center gap-[12px] p-[10px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)]">
            <span className="w-[200px] text-[14px]">Read draft</span>
            <select
              aria-label="English voice for drafts"
              value={enVoices.some((v) => v.name === enChoice) ? enChoice : "windows"}
              onChange={(e) => pickEnglish(e.target.value)}
              className="flex-1 px-[8px] py-[6px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-bg)] text-[var(--tt-text)]"
            >
              <option value="windows">Default ({pickEnglishVoice(enVoices)?.name})</option>
              {enVoices.map((v) => (
                <option key={v.voiceURI} value={v.name}>
                  {v.name} ({v.lang})
                </option>
              ))}
            </select>
          </label>
        )}
      </section>

      <section aria-label="Downloadable voices" className="flex flex-col gap-[8px]">
        <h2 className="text-[15px] font-semibold">Downloadable voices</h2>
        {runtimeNote && <p className="text-[13px] text-[var(--tt-muted)]">{runtimeNote}</p>}
        {voices.map((v) => {
          const mine = busy === v.id;
          const pct = mine && progress ? Math.min(100, Math.round((progress.done / Math.max(1, progress.total)) * 100)) : 0;
          return (
            <div key={v.id} className="p-[14px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)] flex flex-col gap-[6px]">
              <div className="flex items-center gap-[12px]">
                <div className="flex-1">
                  <p className="text-[14px] font-semibold">{v.name}</p>
                  <p className="text-[12px] text-[var(--tt-muted)]">
                    {v.languages.map((l) => langNames[l]).join(", ")} · {formatMb(v.sizeBytes)} · {v.licence}
                  </p>
                </div>
                {v.installed ? (
                  <button
                    type="button"
                    onClick={() => void remove(v)}
                    className="px-[12px] py-[6px] rounded-[8px] border border-[var(--tt-border)] text-[13px]"
                  >
                    Remove {v.name}
                  </button>
                ) : (
                  <button
                    type="button"
                    disabled={busy !== null}
                    onClick={() => void download(v)}
                    className="px-[12px] py-[6px] rounded-[8px] border border-[var(--tt-border)] text-[13px] disabled:opacity-50"
                  >
                    {mine ? "Downloading…" : `Download ${v.name}`}
                  </button>
                )}
              </div>
              <p className="text-[12px] text-[var(--tt-muted)]">{v.licenceNote}</p>
              {mine && (
                <div role="progressbar" aria-label={`Downloading ${v.name}`} aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100} className="h-[6px] rounded-full bg-[var(--tt-border)] overflow-hidden">
                  <div className="h-full bg-[var(--tt-accent)]" style={{ width: `${pct}%` }} />
                </div>
              )}
            </div>
          );
        })}
      </section>
      {error && (
        <p role="alert" className="text-[13px] text-[var(--tt-ink)]">
          {error}
        </p>
      )}
    </div>
  );
}
