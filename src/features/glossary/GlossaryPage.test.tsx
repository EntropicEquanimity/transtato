import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import type { GlossaryInfo, GlossaryTerm } from "@/lib/ipc";
import GlossaryPage from "./GlossaryPage";

vi.mock("@/lib/ipc", () => ({
  listNovels: vi.fn(),
  getSetting: vi.fn(),
  setSetting: vi.fn(),
  getChapter: vi.fn(),
  getGlossary: vi.fn(),
  setGlossarySheet: vi.fn(),
  syncGlossary: vi.fn(),
  addGlossaryTerm: vi.fn(),
  updateGlossaryTerm: vi.fn(),
  deleteGlossaryTerm: vi.fn(),
  setTermSwap: vi.fn(),
  moveGlossaryTerm: vi.fn(),
  exportNewTerms: vi.fn(),
}));

const term = (
  id: number,
  source: string,
  target: string,
  origin: "sheet" | "local",
  extra: Partial<GlossaryTerm> = {}
): GlossaryTerm => ({
  id, scope: "novel", novelId: 1, category: "", source, aliases: [], target, otherTargets: [], forms: [source],
  notes: "", details: "", chapters: "", gender: "", origin, swap: "auto", swapsNow: true, checks: [],
  overridesGlobal: false, overridden: false, ...extra,
});
const info = (
  terms: GlossaryTerm[],
  sheetUrl = "https://docs.google.com/spreadsheets/d/x",
  globalTerms: GlossaryTerm[] = [],
  novelId: number | null = 1
): GlossaryInfo => ({
  novelId, sheetUrl, syncedAt: null, columns: ["source", "english"], layout: "flat", terms, globalTerms,
});
const globalTerm = (id: number, source: string, target: string, extra: Partial<GlossaryTerm> = {}) =>
  term(id, source, target, "local", { scope: "global", novelId: null, ...extra });

function setup(i: GlossaryInfo, settings: Record<string, unknown> = {}) {
  vi.mocked(ipc.listNovels).mockResolvedValue([{ id: 1, titleSrc: "书", titleEn: "Book" } as never]);
  vi.mocked(ipc.getSetting).mockImplementation((async (k: string) => settings[k] ?? null) as never);
  vi.mocked(ipc.getGlossary).mockResolvedValue(i);
  render(<GlossaryPage />);
}
const rowOf = (text: string) => screen.getByText(text).closest("tr") as HTMLElement;

describe("GlossaryPage", () => {
  beforeEach(() => vi.clearAllMocks());

  it("renders terms and filters by search", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet"), term(2, "青云宗", "Azure Sect", "sheet")]));
    expect(await screen.findByText("林凡")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Search terms"), "azure");
    expect(screen.queryByText("林凡")).not.toBeInTheDocument();
    expect(screen.getByText("青云宗")).toBeInTheDocument();
  });

  it("shows the layout name and aliases / other options", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet", { aliases: ["凡哥"], otherTargets: ["Fan"] })]));
    await screen.findByText("林凡");
    expect(screen.getByText(/Flat sheet/)).toBeInTheDocument();
    expect(screen.getByText("凡哥")).toBeInTheDocument();
    expect(screen.getByText("Fan")).toBeInTheDocument();
  });

  it("only local rows have Edit and Delete", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet"), term(2, "叶", "Ye", "local")]));
    await screen.findByText("林凡");
    expect(screen.getAllByRole("button", { name: "Edit" })).toHaveLength(1);
    expect(screen.getByText("Not in sheet")).toBeInTheDocument();
    expect(screen.getByText("Sheet")).toBeInTheDocument();
  });

  it("adds a term", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet")]));
    vi.mocked(ipc.addGlossaryTerm).mockResolvedValue(term(3, "叶", "Ye", "local"));
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Add term" }));
    const dlg = screen.getByRole("dialog");
    expect(within(dlg).getByText("Separate other spellings with /")).toBeInTheDocument();
    expect(within(dlg).getByText("Put other acceptable wordings after a /")).toBeInTheDocument();
    await userEvent.type(within(dlg).getByLabelText("Source"), "叶");
    await userEvent.type(within(dlg).getByLabelText("English"), "Ye");
    await userEvent.type(within(dlg).getByLabelText("Notes"), "friend");
    await userEvent.type(within(dlg).getByLabelText("Details"), "d");
    await userEvent.type(within(dlg).getByLabelText("Chapters"), "1-5");
    await userEvent.click(within(dlg).getByRole("button", { name: "Save" }));
    expect(ipc.addGlossaryTerm).toHaveBeenCalledWith(1, {
      source: "叶", target: "Ye", notes: "friend", category: "", gender: "", details: "d", chapters: "1-5",
    });
  });

  it("syncs and shows the error on failure", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet")]));
    vi.mocked(ipc.syncGlossary).mockRejectedValue({ kind: "network", message: "Share the sheet publicly." });
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Sync" }));
    expect(ipc.syncGlossary).toHaveBeenCalledWith(1);
    expect(await screen.findByRole("alert")).toHaveTextContent("Share the sheet publicly.");
  });

  it("disables Sync without a link", async () => {
    setup(info([], ""));
    await screen.findByText(/No terms yet/);
    expect(screen.getByRole("button", { name: "Sync" })).toBeDisabled();
  });

  it("copies new terms", async () => {
    setup(info([term(2, "叶", "Ye", "local")]));
    vi.mocked(ipc.exportNewTerms).mockResolvedValue("叶\tYe\t\t\t\n");
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    await screen.findByText("叶");
    await userEvent.click(screen.getByRole("button", { name: "Copy new terms" }));
    expect(ipc.exportNewTerms).toHaveBeenCalledWith(1);
    expect(writeText).toHaveBeenCalledWith("叶\tYe\t\t\t\n");
    expect(await screen.findByText(/Copied 1 term/)).toBeInTheDocument();
  });

  it("the global scope loads the glossary with null and shows its empty state", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet")]));
    await screen.findByText("林凡");
    vi.mocked(ipc.getGlossary).mockResolvedValue(info([], "", [], null));
    await userEvent.selectOptions(screen.getByLabelText("Glossary for"), "All novels (global)");
    expect(ipc.getGlossary).toHaveBeenLastCalledWith(null);
    expect(await screen.findByText(/No global terms yet/)).toBeInTheDocument();
  });

  it("lists global terms after a divider and marks overrides", async () => {
    setup(
      info(
        [term(1, "林凡", "Lin Fan", "sheet", { overridesGlobal: true })],
        "x",
        [globalTerm(2, "轻功", "Qinggong"), globalTerm(3, "林凡", "Lin Fan G", { overridden: true })]
      )
    );
    await screen.findByText("轻功");
    expect(screen.getByText("Global terms")).toBeInTheDocument();
    expect(screen.getByText("Overrides global")).toBeInTheDocument();
    expect(screen.getByText("Overridden here")).toBeInTheDocument();
    expect(within(rowOf("轻功")).getByText("Global")).toBeInTheDocument();
    expect(within(rowOf("轻功")).queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
    for (const b of within(rowOf("轻功")).getAllByRole("button")) expect(b).toBeDisabled();
  });

  it("the swap control calls set_term_swap and Auto shows its resolved state", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet", { swapsNow: false })]));
    vi.mocked(ipc.setTermSwap).mockResolvedValue(term(1, "林凡", "Lin Fan", "sheet", { swap: "on" }));
    await screen.findByText("林凡");
    const row = within(rowOf("林凡"));
    expect(row.getByRole("button", { name: "Auto · doesn't swap" })).toBeInTheDocument();
    await userEvent.click(row.getByRole("button", { name: "On" }));
    expect(ipc.setTermSwap).toHaveBeenCalledWith(1, "on");
  });

  it("Needs a look shows only terms with checks and their reasons", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet"), term(2, "妻子", "wife", "sheet", { checks: ["Common word"] })]));
    await screen.findByText("林凡");
    expect(screen.getByText("Common word")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Needs a look" }));
    expect(screen.queryByText("林凡")).not.toBeInTheDocument();
    expect(screen.getByText("妻子")).toBeInTheDocument();
    expect(screen.getByText("Common word")).toBeInTheDocument();
  });

  it("the Swapped filter shows only terms that swap now", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet"), term(2, "妻子", "wife", "sheet", { swapsNow: false })]));
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Swapped" }));
    expect(screen.queryByText("妻子")).not.toBeInTheDocument();
    expect(screen.getByText("林凡")).toBeInTheDocument();
  });

  it("Make global moves a novel term to null", async () => {
    setup(info([term(2, "叶", "Ye", "local")]));
    vi.mocked(ipc.moveGlossaryTerm).mockResolvedValue(globalTerm(2, "叶", "Ye"));
    await screen.findByText("叶");
    await userEvent.click(screen.getByRole("button", { name: "Make global" }));
    expect(ipc.moveGlossaryTerm).toHaveBeenCalledWith(2, null);
  });

  it("Move to… on a global term moves it into a novel", async () => {
    setup(info([term(2, "叶", "Ye", "local")]));
    await screen.findByText("叶");
    vi.mocked(ipc.getGlossary).mockResolvedValue(info([globalTerm(5, "轻功", "Qinggong")], "", [], null));
    await userEvent.selectOptions(screen.getByLabelText("Glossary for"), "All novels (global)");
    await screen.findByText("轻功");
    vi.mocked(ipc.moveGlossaryTerm).mockResolvedValue(term(5, "轻功", "Qinggong", "local"));
    await userEvent.selectOptions(screen.getByLabelText("Move 轻功 to…"), "Book");
    expect(ipc.moveGlossaryTerm).toHaveBeenCalledWith(5, 1);
  });

  it("the swap switch reads and writes the glossarySwap setting", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet")]), { glossarySwap: "false" });
    await screen.findByText("林凡");
    const sw = screen.getByRole("switch", { name: /Swap terms into the text/ });
    await vi.waitFor(() => expect(sw).not.toBeChecked());
    await userEvent.click(sw);
    expect(ipc.setSetting).toHaveBeenCalledWith("glossarySwap", "true");
    expect(sw).toBeChecked();
  });
});
