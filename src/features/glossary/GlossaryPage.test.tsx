import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import type { GlossaryInfo, GlossaryTerm } from "@/lib/ipc";
import GlossaryPage from "./GlossaryPage";

vi.mock("@/lib/ipc", () => ({
  listNovels: vi.fn(),
  getSetting: vi.fn(),
  getChapter: vi.fn(),
  getGlossary: vi.fn(),
  setGlossarySheet: vi.fn(),
  syncGlossary: vi.fn(),
  addGlossaryTerm: vi.fn(),
  updateGlossaryTerm: vi.fn(),
  deleteGlossaryTerm: vi.fn(),
  exportNewTerms: vi.fn(),
}));

const term = (id: number, source: string, target: string, origin: "sheet" | "local"): GlossaryTerm => ({
  id, novelId: 1, source, target, notes: "", category: "", gender: "", origin,
});
const info = (terms: GlossaryTerm[], sheetUrl = "https://docs.google.com/spreadsheets/d/x"): GlossaryInfo => ({
  novelId: 1, sheetUrl, syncedAt: null, columns: ["source", "english"], terms,
});

function setup(i: GlossaryInfo) {
  vi.mocked(ipc.listNovels).mockResolvedValue([{ id: 1, titleSrc: "书", titleEn: "Book" } as never]);
  vi.mocked(ipc.getSetting).mockResolvedValue(null as never);
  vi.mocked(ipc.getGlossary).mockResolvedValue(i);
  render(<GlossaryPage />);
}

describe("GlossaryPage", () => {
  beforeEach(() => vi.clearAllMocks());

  it("renders terms and filters by search", async () => {
    setup(info([term(1, "林凡", "Lin Fan", "sheet"), term(2, "青云宗", "Azure Sect", "sheet")]));
    expect(await screen.findByText("林凡")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Search terms"), "azure");
    expect(screen.queryByText("林凡")).not.toBeInTheDocument();
    expect(screen.getByText("青云宗")).toBeInTheDocument();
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
    await userEvent.type(within(dlg).getByLabelText("Source"), "叶");
    await userEvent.type(within(dlg).getByLabelText("English"), "Ye");
    await userEvent.type(within(dlg).getByLabelText("Notes"), "friend");
    await userEvent.click(within(dlg).getByRole("button", { name: "Save" }));
    expect(ipc.addGlossaryTerm).toHaveBeenCalledWith(1, {
      source: "叶", target: "Ye", notes: "friend", category: "", gender: "",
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
});
