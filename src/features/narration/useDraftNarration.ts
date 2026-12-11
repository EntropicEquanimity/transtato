import { useCallback, useEffect, useRef, useState } from "react";
import { getSetting, type Paragraph } from "@/lib/ipc";
import { voiceSettingKey } from "./useNarration";

/** Turns a Markdown draft into plain text for speaking: no footnotes, markup or separators. */
export function stripForSpeech(draft: string): string {
  return draft
    .replace(/\[mfn\][\s\S]*?\[\/mfn\]/gi, "")
    .split(/\r?\n/)
    .filter((line) => !/^\s*([-*_])(\s*\1){2,}\s*$/.test(line))
    .map((line) =>
      line
        .replace(/^\s{0,3}#{1,6}\s+/, "")
        .replace(/^\s*>\s?/, "")
        .replace(/^\s*[-*+]\s+/, "")
    )
    .join("\n")
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/(\*\*|__)(.+?)\1/gs, "$2")
    .replace(/(\*|_)(.+?)\1/gs, "$2")
    .replace(/~~(.+?)~~/gs, "$1")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/[ \t]+/g, " ")
    .replace(/\n{2,}/g, "\n")
    .trim();
}

/** English voices Windows offers, in the order it lists them. */
export function englishVoices(voices: SpeechSynthesisVoice[]): SpeechSynthesisVoice[] {
  return voices.filter((v) => v.lang.toLowerCase().replace("_", "-").split("-")[0] === "en");
}

/** The chosen voice by name, else the first en-US, en-GB, then any English voice. */
export function pickEnglishVoice(voices: SpeechSynthesisVoice[], chosen = "windows"): SpeechSynthesisVoice | null {
  const en = englishVoices(voices);
  const tag = (v: SpeechSynthesisVoice) => v.lang.toLowerCase().replace("_", "-");
  return (
    en.find((v) => chosen !== "windows" && v.name === chosen) ??
    en.find((v) => tag(v) === "en-us") ??
    en.find((v) => tag(v) === "en-gb") ??
    en[0] ??
    null
  );
}

function synth(): SpeechSynthesis | null {
  return typeof window !== "undefined" && "speechSynthesis" in window ? window.speechSynthesis : null;
}

/** Reads the English drafts aloud with a Windows English voice. Paragraphs without a draft are skipped. */
export function useDraftNarration() {
  const [speakingId, setSpeakingId] = useState<number | null>(null);
  const [missingVoice, setMissingVoice] = useState(false);
  const run = useRef(0);

  const stop = useCallback(() => {
    run.current += 1;
    synth()?.cancel();
    setSpeakingId(null);
  }, []);

  const play = useCallback(async (paragraphs: Paragraph[]) => {
    const mine = ++run.current;
    synth()?.cancel();
    let choice = "windows";
    try {
      choice = await getSetting<string>(voiceSettingKey("en"), "windows");
    } catch {
      /* use the default voice */
    }
    if (mine !== run.current) return;
    const items = paragraphs
      .map((p) => ({ id: p.id, text: p.draft ? stripForSpeech(p.draft) : "" }))
      .filter((p) => p.text !== "");
    const s = synth();
    if (!s) {
      setMissingVoice(true);
      return;
    }
    const start = (voices: SpeechSynthesisVoice[]) => {
      if (mine !== run.current) return;
      const voice = pickEnglishVoice(voices, choice);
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
