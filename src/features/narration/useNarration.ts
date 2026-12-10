import { useCallback, useEffect, useRef, useState } from "react";
import { getSetting, narrate, type Lang, type Paragraph } from "@/lib/ipc";

const prefixes: Record<Lang, string[]> = {
  zh: ["zh-cn", "zh-sg", "zh"],
  zhHant: ["zh-tw", "zh-hk", "zh-mo"],
  ja: ["ja"],
  ko: ["ko"],
  en: ["en"],
};

export const langNames: Record<Lang, string> = {
  zh: "Chinese",
  zhHant: "Chinese (Traditional)",
  ja: "Japanese",
  ko: "Korean",
  en: "English",
};

/** Picks a voice for the novel's language, or null when Windows has none. */
export function voiceFor(lang: Lang, voices: SpeechSynthesisVoice[]): SpeechSynthesisVoice | null {
  const tags = voices.map((v) => ({ v, tag: v.lang.toLowerCase().replace("_", "-") }));
  for (const want of prefixes[lang]) {
    const hit = tags.find((t) => t.tag === want || t.tag.startsWith(`${want}-`));
    if (hit) return hit.v;
  }
  // Traditional Chinese falls back to any Chinese voice.
  if (lang === "zhHant") {
    const any = tags.find((t) => t.tag === "zh" || t.tag.startsWith("zh-"));
    if (any) return any.v;
  }
  return null;
}

/** Decodes base64 audio into a WAV blob. */
export function base64ToBlob(b64: string, type = "audio/wav"): Blob {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return new Blob([bytes as BlobPart], { type });
}

function synth(): SpeechSynthesis | null {
  return typeof window !== "undefined" && "speechSynthesis" in window ? window.speechSynthesis : null;
}

/** The setting that holds the chosen voice for a language: "windows" or a downloaded voice id. */
export const voiceSettingKey = (lang: Lang) => `narrationVoice.${lang}`;

export function useNarration() {
  const [speakingId, setSpeakingId] = useState<number | null>(null);
  const [missingVoice, setMissingVoice] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = useRef(0);
  const audio = useRef<{ el: HTMLAudioElement; url: string } | null>(null);

  const dropAudio = useCallback(() => {
    const a = audio.current;
    audio.current = null;
    if (!a) return;
    a.el.onended = null;
    a.el.onerror = null;
    a.el.pause();
    URL.revokeObjectURL(a.url);
  }, []);

  const stop = useCallback(() => {
    run.current += 1;
    synth()?.cancel();
    dropAudio();
    setSpeakingId(null);
  }, [dropAudio]);

  /** Reads with a downloaded voice: one paragraph at a time, fetching the next while this one plays. */
  const playLocal = useCallback(
    (items: Paragraph[], lang: Lang, voiceId: string, mine: number) => {
      const fetchUrl = (i: number) => {
        const p = narrate(items[i].text, voiceId, lang).then((b) =>
          URL.createObjectURL(base64ToBlob(b))
        );
        p.catch(() => {}); // a prefetch nobody awaits must not be an unhandled rejection
        return p;
      };
      const fail = (e: unknown) => {
        if (mine !== run.current) return;
        setError((e as { message?: string })?.message ?? "The downloaded voice couldn't read this.");
        setSpeakingId(null);
      };
      let pending: Promise<string> | null = null;
      const at = async (i: number): Promise<void> => {
        if (mine !== run.current) return;
        if (i >= items.length) {
          setSpeakingId(null);
          return;
        }
        setSpeakingId(items[i].id);
        let url: string;
        try {
          url = await (pending ?? fetchUrl(i));
        } catch (e) {
          return fail(e);
        }
        pending = null;
        if (mine !== run.current) {
          URL.revokeObjectURL(url);
          return;
        }
        if (i + 1 < items.length) pending = fetchUrl(i + 1);
        dropAudio();
        const el = new Audio(url);
        audio.current = { el, url };
        el.onended = () => {
          dropAudio();
          void at(i + 1);
        };
        el.onerror = () => fail(new Error("The audio couldn't be played."));
        el.play().catch(fail);
      };
      void at(0);
    },
    [dropAudio]
  );

  const play = useCallback(
    async (paragraphs: Paragraph[], lang: Lang) => {
      const mine = ++run.current;
      synth()?.cancel();
      dropAudio();
      setError(null);
      let choice = "windows";
      try {
        choice = await getSetting<string>(voiceSettingKey(lang), "windows");
      } catch {
        /* fall back to the Windows voice */
      }
      if (mine !== run.current) return;
      const items = paragraphs.filter((p) => p.text.trim() !== "");
      if (choice !== "windows") {
        setMissingVoice(false);
        return playLocal(items, lang, choice, mine);
      }
      const s = synth();
      if (!s) {
        setMissingVoice(true);
        return;
      }
      const start = (voices: SpeechSynthesisVoice[]) => {
        if (mine !== run.current) return;
        const voice = voiceFor(lang, voices);
        if (!voice) {
          setMissingVoice(true);
          return;
        }
        setMissingVoice(false);
        const speak = (i: number) => {
          if (mine !== run.current) return;
          if (i >= items.length) {
            setSpeakingId(null);
            return;
          }
          const u = new SpeechSynthesisUtterance(items[i].text);
          u.voice = voice;
          u.lang = voice.lang;
          u.onstart = () => {
            if (mine === run.current) setSpeakingId(items[i].id);
          };
          u.onend = () => speak(i + 1);
          u.onerror = () => {
            if (mine === run.current) setSpeakingId(null);
          };
          setSpeakingId(items[i].id);
          s.speak(u);
        };
        speak(0);
      };
      const now = s.getVoices();
      if (now.length > 0) return start(now);
      // Voices load asynchronously; wait once for them.
      const onVoices = () => {
        s.removeEventListener("voiceschanged", onVoices);
        start(s.getVoices());
      };
      s.addEventListener("voiceschanged", onVoices);
    },
    [dropAudio, playLocal]
  );

  useEffect(
    () => () => {
      run.current += 1;
      synth()?.cancel();
      dropAudio();
    },
    [dropAudio]
  );

  return { play, stop, speakingId, missingVoice, error };
}
