import { useCallback, useEffect, useRef, useState } from "react";
import type { Lang, Paragraph } from "@/lib/ipc";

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

function synth(): SpeechSynthesis | null {
  return typeof window !== "undefined" && "speechSynthesis" in window ? window.speechSynthesis : null;
}

export function useNarration() {
  const [speakingId, setSpeakingId] = useState<number | null>(null);
  const [missingVoice, setMissingVoice] = useState(false);
  const run = useRef(0);

  const stop = useCallback(() => {
    run.current += 1;
    synth()?.cancel();
    setSpeakingId(null);
  }, []);

  const play = useCallback((paragraphs: Paragraph[], lang: Lang) => {
    const s = synth();
    if (!s) {
      setMissingVoice(true);
      return;
    }
    const start = (voices: SpeechSynthesisVoice[]) => {
      const voice = voiceFor(lang, voices);
      if (!voice) {
        setMissingVoice(true);
        return;
      }
      setMissingVoice(false);
      s.cancel();
      const mine = ++run.current;
      const items = paragraphs.filter((p) => p.text.trim() !== "");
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
  }, []);

  useEffect(
    () => () => {
      run.current += 1;
      synth()?.cancel();
    },
    []
  );

  return { play, stop, speakingId, missingVoice };
}
