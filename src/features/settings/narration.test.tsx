import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import NarrationTab from "./NarrationTab";

vi.mock("@/lib/ipc", () => ({
  getSetting: vi.fn(async (_k: string, d: unknown) => d),
  setSetting: vi.fn(async () => undefined),
  narrationStatus: vi.fn(),
  narrationDownload: vi.fn(async () => undefined),
  narrationRemove: vi.fn(async () => undefined),
  onNarrationProgress: vi.fn(async () => () => {}),
}));

const voice = (over: Partial<ipc.NarrationVoice> = {}): ipc.NarrationVoice => ({
  id: "supertonic-3", name: "Japanese and Korean (Supertonic 3)", languages: ["ja", "ko"], sizeBytes: 128_774_318,
  installed: false, licence: "OpenRAIL-M (model), MIT (code)", licenceNote: "The model licence carries use restrictions.", ...over,
});
const zh: ipc.NarrationVoice = voice({ id: "piper-zh-chaowen", name: "Mandarin (Chaowen, Piper)", languages: ["zh", "zhHant"], sizeBytes: 14_011_298, licence: "CC0", licenceNote: "Free." });

beforeEach(() => {
  vi.mocked(ipc.narrationStatus).mockResolvedValue({ runtimeInstalled: false, runtimeSizeBytes: 28_718_737, voices: [zh, voice()] });
});

describe("NarrationTab", () => {
  it("lists voices with size and licence, and mentions the engine download", async () => {
    render(<NarrationTab />);
    expect(await screen.findByRole("button", { name: /Download Japanese and Korean/ })).toBeInTheDocument();
    expect(screen.getByText(/129 MB/)).toBeInTheDocument();
    expect(screen.getByText(/use restrictions/)).toBeInTheDocument();
    expect(screen.getByText(/voice engine \(29 MB\)/)).toBeInTheDocument();
  });

  it("downloads a voice and refreshes", async () => {
    render(<NarrationTab />);
    await userEvent.click(await screen.findByRole("button", { name: /Download Mandarin/ }));
    expect(ipc.narrationDownload).toHaveBeenCalledWith("piper-zh-chaowen");
    await waitFor(() => expect(ipc.narrationStatus).toHaveBeenCalledTimes(2));
  });

  it("offers an installed voice for its languages and saves the choice", async () => {
    vi.mocked(ipc.narrationStatus).mockResolvedValue({ runtimeInstalled: true, runtimeSizeBytes: 1, voices: [{ ...zh, installed: true }, voice()] });
    render(<NarrationTab />);
    const select = await screen.findByLabelText("Voice for Chinese");
    await waitFor(() => expect(select.querySelectorAll("option")).toHaveLength(2));
    await userEvent.selectOptions(select, "piper-zh-chaowen");
    expect(ipc.setSetting).toHaveBeenCalledWith("narrationVoice.zh", "piper-zh-chaowen");
    expect(screen.getByLabelText("Voice for Japanese").querySelectorAll("option")).toHaveLength(1);
  });

  it("removing a voice resets languages that used it to Windows voice", async () => {
    vi.mocked(ipc.getSetting).mockImplementation(async (k: string, d: unknown) => (k === "narrationVoice.zh" ? "piper-zh-chaowen" : d) as never);
    vi.mocked(ipc.narrationStatus).mockResolvedValue({ runtimeInstalled: true, runtimeSizeBytes: 1, voices: [{ ...zh, installed: true }, voice()] });
    render(<NarrationTab />);
    await userEvent.click(await screen.findByRole("button", { name: /Remove Mandarin/ }));
    expect(ipc.narrationRemove).toHaveBeenCalledWith("piper-zh-chaowen");
    expect(ipc.setSetting).toHaveBeenCalledWith("narrationVoice.zh", "windows");
  });
});
