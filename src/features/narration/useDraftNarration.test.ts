import { act, renderHook } from "@testing-library/react";
import { englishVoices, pickEnglishVoice, stripForSpeech, useDraftNarration } from "./useDraftNarration";
import type { Paragraph } from "@/lib/ipc";

vi.mock("@/lib/ipc", async (orig) => ({
  ...(await orig<typeof import("@/lib/ipc")>()),
  getSetting: vi.fn(async (_k: string, d: unknown) => d),
}));

const v = (lang: string, name = lang) => ({ lang, name }) as SpeechSynthesisVoice;
const para = (id: number, draft: string | null): Paragraph => ({
  id, chapterId: 1, rawVersion: 1, idx: id, text: "原文", draft, staleDraft: false,
});

describe("stripForSpeech", () => {
  it("drops footnotes, separators and Markdown marks", () => {
    expect(stripForSpeech("He **ran**[mfn]A note\nspanning lines[/mfn] home.")).toBe("He ran home.");
    expect(stripForSpeech("One\n---\nTwo")).toBe("One\nTwo");
    expect(stripForSpeech("# Title\n*soft* and _more_ [link](http://x.y)")).toBe("Title\nsoft and more link");
    expect(stripForSpeech("[mfn]only a note[/mfn]")).toBe("");
  });
});

describe("pickEnglishVoice", () => {
  it("defaults to en-US, then en-GB, and honours a chosen name", () => {
    const list = [v("zh-CN"), v("en-AU", "Au"), v("en-GB", "Gb"), v("en-US", "Us")];
    expect(englishVoices(list)).toHaveLength(3);
    expect(pickEnglishVoice(list)?.name).toBe("Us");
    expect(pickEnglishVoice([v("en-AU", "Au"), v("en-GB", "Gb")])?.name).toBe("Gb");
    expect(pickEnglishVoice(list, "Au")?.name).toBe("Au");
    expect(pickEnglishVoice([v("zh-CN")])).toBeNull();
  });
});

describe("useDraftNarration", () => {
  let spoken: { text: string; onend?: () => void }[];
  let voices: SpeechSynthesisVoice[];
  const cancel = vi.fn();
  beforeEach(() => {
    spoken = [];
    voices = [v("en-US")];
    cancel.mockClear();
    vi.stubGlobal(
      "SpeechSynthesisUtterance",
      class {
        constructor(public text: string) {}
      }
    );
    Object.defineProperty(window, "speechSynthesis", {
      configurable: true,
      value: { getVoices: () => voices, speak: (u: never) => spoken.push(u), cancel, addEventListener() {}, removeEventListener() {} },
    });
  });

  it("reads drafts in turn, skipping paragraphs without one, and stops", async () => {
    const { result } = renderHook(() => useDraftNarration());
    await act(async () => {
      await result.current.play([para(1, "First[mfn]x[/mfn]"), para(2, null), para(3, "Third")]);
    });
    expect(spoken.map((u) => u.text)).toEqual(["First"]);
    expect(result.current.speakingId).toBe(1);
    act(() => spoken[0].onend?.());
    expect(spoken.map((u) => u.text)).toEqual(["First", "Third"]);
    expect(result.current.speakingId).toBe(3);
    act(() => result.current.stop());
    expect(result.current.speakingId).toBeNull();
    expect(cancel).toHaveBeenCalled();
  });

  it("flags a missing English voice", async () => {
    voices = [v("zh-CN")];
    const { result } = renderHook(() => useDraftNarration());
    await act(async () => {
      await result.current.play([para(1, "Hi")]);
    });
    expect(result.current.missingVoice).toBe(true);
    expect(spoken).toHaveLength(0);
  });
});
