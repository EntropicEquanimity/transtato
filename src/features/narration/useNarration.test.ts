import { act, renderHook } from "@testing-library/react";
import { useNarration, voiceFor } from "./useNarration";
import type { Paragraph } from "@/lib/ipc";

const v = (lang: string, name = lang) => ({ lang, name }) as SpeechSynthesisVoice;
const para = (id: number, text: string): Paragraph => ({
  id, chapterId: 1, rawVersion: 1, idx: id, text, draft: "English draft", staleDraft: false,
});

let spoken: { text: string; onstart?: () => void; onend?: () => void }[];
let voices: SpeechSynthesisVoice[];
const cancel = vi.fn();

beforeEach(() => {
  spoken = [];
  voices = [v("en-US"), v("zh-CN"), v("zh-TW"), v("ja-JP")];
  cancel.mockClear();
  class Utt {
    text: string;
    voice: unknown;
    lang = "";
    onstart?: () => void;
    onend?: () => void;
    onerror?: () => void;
    constructor(t: string) {
      this.text = t;
    }
  }
  vi.stubGlobal("SpeechSynthesisUtterance", Utt);
  Object.defineProperty(window, "speechSynthesis", {
    configurable: true,
    value: {
      getVoices: () => voices,
      speak: (u: (typeof spoken)[number]) => spoken.push(u),
      cancel,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    },
  });
});
afterEach(() => vi.unstubAllGlobals());

describe("voiceFor", () => {
  it("picks zh-CN for zh", () => {
    expect(voiceFor("zh", voices)?.lang).toBe("zh-CN");
  });
  it("prefers zh-TW for zhHant", () => {
    expect(voiceFor("zhHant", voices)?.lang).toBe("zh-TW");
  });
  it("null when no match", () => {
    expect(voiceFor("ko", voices)).toBeNull();
  });
});

describe("useNarration", () => {
  it("play speaks paragraphs in order and reports speakingId", () => {
    const { result } = renderHook(() => useNarration());
    act(() => result.current.play([para(1, "one"), para(2, "two")], "zh"));
    expect(spoken.map((s) => s.text)).toEqual(["one"]);
    expect(result.current.speakingId).toBe(1);
    act(() => spoken[0].onend?.());
    expect(spoken.map((s) => s.text)).toEqual(["one", "two"]);
    expect(result.current.speakingId).toBe(2);
    act(() => spoken[1].onend?.());
    expect(result.current.speakingId).toBeNull();
  });
  it("stop cancels", () => {
    const { result } = renderHook(() => useNarration());
    act(() => result.current.play([para(1, "one"), para(2, "two")], "zh"));
    act(() => result.current.stop());
    expect(cancel).toHaveBeenCalled();
    expect(result.current.speakingId).toBeNull();
    act(() => spoken[0].onend?.());
    expect(spoken).toHaveLength(1);
  });
  it("missingVoice when no voice", () => {
    const { result } = renderHook(() => useNarration());
    act(() => result.current.play([para(1, "one")], "ko"));
    expect(result.current.missingVoice).toBe(true);
    expect(spoken).toHaveLength(0);
  });
});
