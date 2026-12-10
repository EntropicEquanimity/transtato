import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import type { EngineInfo } from "@/lib/ipc";
import { ThemeProvider } from "@/theme/ThemeProvider";
import { engineGuides } from "./engineGuides";
import EngineSetupGuide from "./EngineSetupGuide";
import EnginesTab from "./EnginesTab";
import AppearanceTab from "./AppearanceTab";
import ExportTab from "./ExportTab";
import AboutTab from "./AboutTab";

vi.mock("@/lib/ipc", () => ({
  getSetting: vi.fn(async (_k: string, d: unknown) => d),
  setSetting: vi.fn(async () => undefined),
  listEngines: vi.fn(),
  getUsage: vi.fn(async () => []),
  setEngineKey: vi.fn(async () => ({ saved: true })),
  setEngineConfig: vi.fn(async () => undefined),
  setEngineEnabled: vi.fn(async () => undefined),
  setEngineOrder: vi.fn(async () => undefined),
  testEngine: vi.fn(),
  openUrl: vi.fn(async () => undefined),
  showView: vi.fn(async () => undefined),
  forgetLogins: vi.fn(),
  appVersion: vi.fn(async () => "0.1.0"),
  openExternal: vi.fn(),
}));

const ids = [
  "google_free", "bing_free", "deepl", "gemini", "google_cloud", "azure",
  "claude", "openai", "deepseek", "openrouter", "local",
];
const eng = (id: string, name: string, order: number, over: Partial<EngineInfo> = {}): EngineInfo => ({
  id, name, needsKey: id !== "google_free" && id !== "bing_free" && id !== "local", hasKey: false,
  enabled: false, order, color: "#5CC8B8", freeNote: null, ...over,
});
const deepl = eng("deepl", "DeepL", 3);
const local = eng("local", "Local model", 11);

beforeEach(() => {
  vi.mocked(ipc.testEngine).mockReset();
  vi.mocked(ipc.setSetting).mockClear();
});

describe("engineGuides", () => {
  it("covers every engine id", () => {
    for (const id of ids) {
      expect(engineGuides[id], id).toBeDefined();
      expect(engineGuides[id].cost).not.toBe("");
    }
  });
});

describe("EngineSetupGuide", () => {
  const renderGuide = (e: EngineInfo) =>
    render(
      <MemoryRouter>
        <EngineSetupGuide engine={e} onClose={() => {}} onSaved={() => {}} />
      </MemoryRouter>
    );

  it("deepl shows signup URL and a password key field", () => {
    renderGuide(deepl);
    expect(screen.getByText(engineGuides.deepl.signupUrl)).toBeInTheDocument();
    expect(screen.getByLabelText("Key")).toHaveAttribute("type", "password");
  });

  it("local shows a base URL and no key field", () => {
    renderGuide(local);
    expect(screen.getByLabelText("Address")).toBeInTheDocument();
    expect(screen.queryByLabelText("Key")).toBeNull();
  });

  it("Test key shows success", async () => {
    vi.mocked(ipc.testEngine).mockResolvedValue({ ok: true });
    renderGuide(deepl);
    await userEvent.type(screen.getByLabelText("Key"), "abc");
    await userEvent.click(screen.getByRole("button", { name: "Test key" }));
    expect(await screen.findByText(/It works/)).toBeInTheDocument();
    expect(ipc.setEngineKey).toHaveBeenCalledWith("deepl", "abc");
  });

  it("Test key shows a plain error", async () => {
    vi.mocked(ipc.testEngine).mockRejectedValue({ kind: "badKey", message: "DeepL didn't accept that key." });
    renderGuide(deepl);
    await userEvent.type(screen.getByLabelText("Key"), "abc");
    await userEvent.click(screen.getByRole("button", { name: "Test key" }));
    expect(await screen.findByText("DeepL didn't accept that key.")).toBeInTheDocument();
  });
});

describe("EnginesTab", () => {
  it("opens the guide from the setup query", async () => {
    vi.mocked(ipc.listEngines).mockResolvedValue([eng("google_free", "Google Translate", 1, { enabled: true }), deepl]);
    render(
      <MemoryRouter initialEntries={["/settings/engines?setup=deepl"]}>
        <EnginesTab />
      </MemoryRouter>
    );
    expect(await screen.findByRole("region", { name: "Set up DeepL" })).toBeInTheDocument();
    expect(screen.getByText("Unofficial")).toBeInTheDocument();
    expect(screen.getByText("Needs key")).toBeInTheDocument();
  });
});

describe("AppearanceTab", () => {
  it("click saves the theme", async () => {
    render(
      <ThemeProvider>
        <AppearanceTab />
      </ThemeProvider>
    );
    await userEvent.click(screen.getByRole("button", { name: "Green theme" }));
    expect(ipc.setSetting).toHaveBeenCalledWith("theme", "green");
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("green"));
  });
});

describe("ExportTab", () => {
  it("example names follow the format", async () => {
    render(<ExportTab />);
    expect(screen.getByTestId("examples-oneFile")).toHaveTextContent("Ch12 - Twenty Years.docx");
    await userEvent.click(screen.getByRole("button", { name: ".md" }));
    expect(screen.getByTestId("examples-oneFile")).toHaveTextContent("Ch12 - Twenty Years.md");
    expect(screen.getByTestId("examples-split")).toHaveTextContent("Ch12 - Twenty Years - raw.md");
    expect(ipc.setSetting).toHaveBeenCalledWith("exportFormat", "md");
  });
});

describe("AboutTab", () => {
  it("contains the sponsor URL", () => {
    render(<AboutTab />);
    expect(screen.getByText("https://www.instagram.com/buildwithliann/")).toBeInTheDocument();
    expect(screen.getByText(/Sponsored by Build with Liann/, { selector: "span.font-semibold" })).toBeInTheDocument();
  });
});
