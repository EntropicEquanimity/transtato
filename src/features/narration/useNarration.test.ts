import { act, renderHook } from "@testing-library/react";
import { useNarration, voiceFor } from "./useNarration";
import * as ipc from "@/lib/ipc";
import type { Paragraph } from "@/lib/ipc";

const v = (lang: string, name = lang) => ({ lang, name }) as SpeechSynthesisVoice;
const para = (id: number, text: string): Paragraph => ({
  id, chapterId: 1, rawVersion: 1, idx: id, text, draft: "English draft", staleDraft: false,
});

vi.mock("@/lib/ipc", async (orig) => ({
  ...(await orig<typeof import("@/lib/ipc")>()),
  narrate: vi.fn(),
}));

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
  it("prefers zh-TW for zhHant", async () => {
    expect(voiceFor("zhHant", voices)?.lang).toBe("zh-TW");
  });
  it("null when no match", async () => {
    expect(voiceFor("ko", voices)).toBeNull();
  });
});

describe("useNarration", () => {
  it("play speaks paragraphs in order and reports speakingId", async () => {
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "one"), para(2, "two")], "zh"); });
    expect(spoken.map((s) => s.text)).toEqual(["one"]);
    expect(result.current.speakingId).toBe(1);
    act(() => spoken[0].onend?.());
    expect(spoken.map((s) => s.text)).toEqual(["one", "two"]);
    expect(result.current.speakingId).toBe(2);
    act(() => spoken[1].onend?.());
    expect(result.current.speakingId).toBeNull();
  });
  it("stop cancels", async () => {
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "one"), para(2, "two")], "zh"); });
    act(() => result.current.stop());
    expect(cancel).toHaveBeenCalled();
    expect(result.current.speakingId).toBeNull();
    act(() => spoken[0].onend?.());
    expect(spoken).toHaveLength(1);
  });
  it("missingVoice when no voice", async () => {
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "one")], "ko"); });
    expect(result.current.missingVoice).toBe(true);
    expect(spoken).toHaveLength(0);
  });
});

describe("useNarration with a downloaded voice", () => {
  let audios: { src: string; played: boolean; paused: boolean; onended?: () => void; onerror?: () => void }[];
  beforeEach(() => {
    audios = [];
    localStorage.setItem("tt:narrationVoice.zh", JSON.stringify("piper-zh-chaowen"));
    class FakeAudio {
      src: string;
      played = false;
      paused = false;
      onended?: () => void;
      onerror?: () => void;
      constructor(src: string) {
        this.src = src;
        audios.push(this);
      }
      play() {
        this.played = true;
        return Promise.resolve();
      }
      pause() {
        this.paused = true;
      }
    }
    vi.stubGlobal("Audio", FakeAudio);
    URL.createObjectURL = vi.fn(() => "blob:fake");
    URL.revokeObjectURL = vi.fn();
    vi.mocked(ipc.narrate).mockReset();
    vi.mocked(ipc.narrate).mockResolvedValue("AQID");
  });
  afterEach(() => localStorage.clear());

  it("decodes the base64 audio into a WAV blob", async () => {
    const made: Blob[] = [];
    URL.createObjectURL = vi.fn((b: Blob | MediaSource) => {
      made.push(b as Blob);
      return "blob:x";
    });
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "one")], "zh"); });
    expect(made[0].size).toBe(3);
    expect(made[0].type).toBe("audio/wav");
  });

  it("narrates each paragraph, prefetching the next, and never uses Windows speech", async () => {
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "one"), para(2, "two")], "zh"); });
    expect(ipc.narrate).toHaveBeenNthCalledWith(1, "one", "piper-zh-chaowen", "zh");
    expect(ipc.narrate).toHaveBeenCalledTimes(2); // next paragraph fetched while the first plays
    expect(audios).toHaveLength(1);
    expect(audios[0].played).toBe(true);
    expect(result.current.speakingId).toBe(1);
    await act(async () => { audios[0].onended?.(); });
    expect(audios).toHaveLength(2);
    expect(result.current.speakingId).toBe(2);
    await act(async () => { audios[1].onended?.(); });
    expect(result.current.speakingId).toBeNull();
    expect(spoken).toHaveLength(0);
  });

  it("stop pauses the audio and ends the run", async () => {
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "one"), para(2, "two")], "zh"); });
    act(() => result.current.stop());
    expect(audios[0].paused).toBe(true);
    expect(result.current.speakingId).toBeNull();
    await act(async () => { audios[0].onended?.(); });
    expect(audios).toHaveLength(1);
  });

  it("reports an error when the voice fails", async () => {
    vi.mocked(ipc.narrate).mockRejectedValue({ message: "boom" });
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "one")], "zh"); });
    expect(result.current.error).toBe("boom");
    expect(result.current.speakingId).toBeNull();
  });

  it("a language left on Windows voice does not call narrate", async () => {
    const { result } = renderHook(() => useNarration());
    await act(async () => { await result.current.play([para(1, "ichi")], "ja"); });
    expect(ipc.narrate).not.toHaveBeenCalled();
    expect(spoken).toHaveLength(1);
  });
});
