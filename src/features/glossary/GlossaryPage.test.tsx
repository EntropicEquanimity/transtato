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
  importGlossaryFile: vi.fn(),
  importGlossaryText: vi.fn(),
  exportGlossaryFile: vi.fn(),
  pickGlossaryFile: vi.fn(),
  pickGlossarySavePath: vi.fn(),
  addGlossaryTerm: vi.fn(),
  updateGlossaryTerm: vi.fn(),
  deleteGlossaryTerm: vi.fn(),
  setTermSwap: vi.fn(),
  moveGlossaryTerm: vi.fn(),
  deleteGlossaryTerms: vi.fn(),
  updateGlossaryTerms: vi.fn(),
  moveGlossaryTerms: vi.fn(),
}));

const term = (
  id: number,
  source: string,
  target: string,
  extra: Partial<GlossaryTerm> = {}
): GlossaryTerm => ({
  id, scope: "novel", novelId: 1, category: "", source, aliases: [], target, otherTargets: [], forms: [source],
  notes: "", details: "", chapters: "", gender: "", swap: "auto", swapsNow: true, checks: [],
  overridesGlobal: false, overridden: false, ...extra,
});
const info = (
  terms: GlossaryTerm[],
  globalTerms: GlossaryTerm[] = [],
  novelId: number | null = 1
): GlossaryInfo => ({
  novelId, terms, globalTerms,
});
const globalTerm = (id: number, source: string, target: string, extra: Partial<GlossaryTerm> = {}) =>
  term(id, source, target, { scope: "global", novelId: null, ...extra });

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
    setup(info([term(1, "林凡", "Lin Fan"), term(2, "青云宗", "Azure Sect")]));
    expect(await screen.findByText("林凡")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Search terms"), "azure");
    expect(screen.queryByText("林凡")).not.toBeInTheDocument();
    expect(screen.getByText("青云宗")).toBeInTheDocument();
  });

  it("shows aliases and other options, and no sheet controls", async () => {
    setup(info([term(1, "林凡", "Lin Fan", { aliases: ["凡哥"], otherTargets: ["Fan"] })]));
    await screen.findByText("林凡");
    expect(screen.getByText("凡哥")).toBeInTheDocument();
    expect(screen.getByText("Fan")).toBeInTheDocument();
    for (const name of ["Sync", "Save", "Copy new terms"]) expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
    expect(screen.queryByLabelText(/Google Sheet link/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Last synced|Never synced|Columns used|Anyone with the link/)).not.toBeInTheDocument();
    expect(screen.queryByText("Sheet")).not.toBeInTheDocument();
    expect(screen.queryByText("Not in sheet")).not.toBeInTheDocument();
    expect(screen.getByText(/saved on this computer/)).toBeInTheDocument();
  });

  it("every term has Edit and Delete", async () => {
    setup(info([term(1, "林凡", "Lin Fan"), term(2, "叶", "Ye")]));
    await screen.findByText("林凡");
    expect(screen.getAllByRole("button", { name: "Edit" })).toHaveLength(2);
    expect(screen.getAllByRole("button", { name: "Delete" })).toHaveLength(2);
  });

  it("adds a term", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    vi.mocked(ipc.addGlossaryTerm).mockResolvedValue(term(3, "叶", "Ye"));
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

  it("Import file picks a file, imports it and shows the counts", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    vi.mocked(ipc.pickGlossaryFile).mockResolvedValue("C:\\g.csv");
    vi.mocked(ipc.importGlossaryFile).mockResolvedValue({ added: 28, updated: 3, skipped: 2, layout: "standard" });
    await screen.findByText("林凡");
    vi.mocked(ipc.getGlossary).mockClear();
    await userEvent.click(screen.getByRole("button", { name: "Import file…" }));
    expect(ipc.importGlossaryFile).toHaveBeenCalledWith(1, "C:\\g.csv");
    expect(await screen.findByText("Imported: 28 added, 3 updated, 2 skipped.")).toBeInTheDocument();
    expect(ipc.getGlossary).toHaveBeenCalledWith(1);
  });

  it("Import file does nothing when the dialog is cancelled and shows an error when the import fails", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    vi.mocked(ipc.pickGlossaryFile).mockResolvedValueOnce(null);
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Import file…" }));
    expect(ipc.importGlossaryFile).not.toHaveBeenCalled();
    vi.mocked(ipc.pickGlossaryFile).mockResolvedValue("C:\\bad.csv");
    vi.mocked(ipc.importGlossaryFile).mockRejectedValue({ kind: "invalid", message: "This file isn't saved as UTF-8 text." });
    await userEvent.click(screen.getByRole("button", { name: "Import file…" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("This file isn't saved as UTF-8 text.");
  });

  it("Paste from spreadsheet imports the pasted text", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    vi.mocked(ipc.importGlossaryText).mockResolvedValue({ added: 1, updated: 0, skipped: 0, layout: "flat" });
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Paste from spreadsheet" }));
    const dlg = screen.getByRole("dialog");
    expect(within(dlg).getByText(/Copy cells in Google Sheets or Excel, including the header row/)).toBeInTheDocument();
    expect(within(dlg).getByRole("button", { name: "Import" })).toBeDisabled();
    await userEvent.click(within(dlg).getByLabelText("Cells"));
    await userEvent.paste("Original Term\tEnglish\n叶\tYe");
    await userEvent.click(within(dlg).getByRole("button", { name: "Import" }));
    expect(ipc.importGlossaryText).toHaveBeenCalledWith(1, "Original Term\tEnglish\n叶\tYe");
    expect(await screen.findByText("Imported: 1 added, 0 updated, 0 skipped.")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("a failed paste import keeps the dialog open with the error", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    vi.mocked(ipc.importGlossaryText).mockRejectedValue({ kind: "invalid", message: "Couldn't find the columns." });
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Paste from spreadsheet" }));
    const dlg = screen.getByRole("dialog");
    await userEvent.click(within(dlg).getByLabelText("Cells"));
    await userEvent.paste("hello");
    await userEvent.click(within(dlg).getByRole("button", { name: "Import" }));
    expect(await within(dlg).findByRole("alert")).toHaveTextContent("Couldn't find the columns.");
  });

  it("Export CSV asks where to save, then writes the file", async () => {
    setup(info([term(2, "叶", "Ye")]));
    vi.mocked(ipc.pickGlossarySavePath).mockResolvedValue("C:\\out.csv");
    vi.mocked(ipc.exportGlossaryFile).mockResolvedValue(1);
    await screen.findByText("叶");
    await userEvent.click(screen.getByRole("button", { name: "Export CSV…" }));
    expect(ipc.pickGlossarySavePath).toHaveBeenCalledWith("Book-glossary.csv");
    expect(ipc.exportGlossaryFile).toHaveBeenCalledWith(1, "C:\\out.csv");
    expect(await screen.findByText("Exported 1 term.")).toBeInTheDocument();
  });

  it("Export CSV names the global glossary file after global", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    await screen.findByText("林凡");
    vi.mocked(ipc.getGlossary).mockResolvedValue(info([], [], null));
    await userEvent.selectOptions(screen.getByLabelText("Glossary for"), "All novels (global)");
    await screen.findByText(/No global terms yet/);
    vi.mocked(ipc.pickGlossarySavePath).mockResolvedValue(null);
    await userEvent.click(screen.getByRole("button", { name: "Export CSV…" }));
    expect(ipc.pickGlossarySavePath).toHaveBeenCalledWith("global-glossary.csv");
    expect(ipc.exportGlossaryFile).not.toHaveBeenCalled();
  });

  it("the global scope loads the glossary with null and shows its empty state", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    await screen.findByText("林凡");
    vi.mocked(ipc.getGlossary).mockResolvedValue(info([], [], null));
    await userEvent.selectOptions(screen.getByLabelText("Glossary for"), "All novels (global)");
    expect(ipc.getGlossary).toHaveBeenLastCalledWith(null);
    expect(await screen.findByText(/No global terms yet/)).toBeInTheDocument();
  });

  it("lists global terms after a divider and marks overrides", async () => {
    setup(
      info(
        [term(1, "林凡", "Lin Fan", { overridesGlobal: true })],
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
    setup(info([term(1, "林凡", "Lin Fan", { swapsNow: false })]));
    vi.mocked(ipc.setTermSwap).mockResolvedValue(term(1, "林凡", "Lin Fan", { swap: "on" }));
    await screen.findByText("林凡");
    const row = within(rowOf("林凡"));
    expect(row.getByRole("button", { name: "Auto · doesn't swap" })).toBeInTheDocument();
    await userEvent.click(row.getByRole("button", { name: "On" }));
    expect(ipc.setTermSwap).toHaveBeenCalledWith(1, "on");
  });

  it("Needs a look shows only terms with checks and their reasons", async () => {
    setup(info([term(1, "林凡", "Lin Fan"), term(2, "妻子", "wife", { checks: ["Common word"] })]));
    await screen.findByText("林凡");
    expect(screen.getByText("Common word")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Needs a look" }));
    expect(screen.queryByText("林凡")).not.toBeInTheDocument();
    expect(screen.getByText("妻子")).toBeInTheDocument();
    expect(screen.getByText("Common word")).toBeInTheDocument();
  });

  it("the Swapped filter shows only terms that swap now", async () => {
    setup(info([term(1, "林凡", "Lin Fan"), term(2, "妻子", "wife", { swapsNow: false })]));
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Swapped" }));
    expect(screen.queryByText("妻子")).not.toBeInTheDocument();
    expect(screen.getByText("林凡")).toBeInTheDocument();
  });

  it("the Applies to select moves a novel term to global", async () => {
    setup(info([term(2, "叶", "Ye")]));
    vi.mocked(ipc.moveGlossaryTerm).mockResolvedValue(globalTerm(2, "叶", "Ye"));
    await screen.findByText("叶");
    const sel = screen.getByLabelText("Applies to 叶");
    expect(sel).toHaveValue("1");
    expect(screen.queryByRole("button", { name: "Make global" })).not.toBeInTheDocument();
    await userEvent.selectOptions(sel, "Global");
    expect(ipc.moveGlossaryTerm).toHaveBeenCalledWith(2, null);
  });

  it("the Applies to select on a global term moves it into a novel", async () => {
    setup(info([term(2, "叶", "Ye")]));
    await screen.findByText("叶");
    vi.mocked(ipc.getGlossary).mockResolvedValue(info([globalTerm(5, "轻功", "Qinggong")], [], null));
    await userEvent.selectOptions(screen.getByLabelText("Glossary for"), "All novels (global)");
    await screen.findByText("轻功");
    expect(screen.getByLabelText("Applies to 轻功")).toHaveValue("global");
    vi.mocked(ipc.moveGlossaryTerm).mockResolvedValue(term(5, "轻功", "Qinggong"));
    await userEvent.selectOptions(screen.getByLabelText("Applies to 轻功"), "Book");
    expect(ipc.moveGlossaryTerm).toHaveBeenCalledWith(5, 1);
  });

  it("explains global versus novel terms under the scope picker", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    expect(await screen.findByText(/Global terms apply to every novel\. When a novel has its own term/)).toBeInTheDocument();
  });

  it("the term form has a category dropdown with the built-ins, used categories and (none)", async () => {
    setup(info([term(1, "林凡", "Lin Fan", { category: "Sect" })]));
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Add term" }));
    const dlg = screen.getByRole("dialog");
    const options = within(within(dlg).getByLabelText("Category")).getAllByRole("option").map((o) => o.textContent);
    expect(options).toEqual([
      "(none)", "Character", "Location", "Organization", "Title/Rank", "Concept", "Object", "Monster",
      "System Message", "Story Title", "Sect", "Add category…",
    ]);
    await userEvent.selectOptions(within(dlg).getByLabelText("Category"), "Title/Rank");
    await userEvent.type(within(dlg).getByLabelText("Source"), "叶");
    await userEvent.type(within(dlg).getByLabelText("English"), "Ye");
    await userEvent.click(within(dlg).getByRole("button", { name: "Save" }));
    expect(ipc.addGlossaryTerm).toHaveBeenCalledWith(1, expect.objectContaining({ category: "Title/Rank" }));
  });

  it("Add category… saves a custom category and selects it", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]), { glossaryCategories: '["Sect"]' });
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Add term" }));
    const dlg = screen.getByRole("dialog");
    await vi.waitFor(() => expect(within(dlg).getByRole("option", { name: "Sect" })).toBeInTheDocument());
    await userEvent.selectOptions(within(dlg).getByLabelText("Category"), "Add category…");
    await userEvent.type(within(dlg).getByLabelText("New category"), "Technique");
    await userEvent.click(within(dlg).getByRole("button", { name: "Add" }));
    expect(ipc.setSetting).toHaveBeenCalledWith("glossaryCategories", '["Sect","Technique"]');
    expect(within(dlg).getByLabelText("Category")).toHaveValue("Technique");
    expect(within(dlg).getByRole("option", { name: "Technique" })).toBeInTheDocument();
  });

  it("changing Applies to in the form moves an edited term", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]));
    vi.mocked(ipc.updateGlossaryTerm).mockResolvedValue(term(1, "林凡", "Lin Fan"));
    vi.mocked(ipc.moveGlossaryTerm).mockResolvedValue(globalTerm(1, "林凡", "Lin Fan"));
    await screen.findByText("林凡");
    await userEvent.click(screen.getByRole("button", { name: "Edit" }));
    const dlg = screen.getByRole("dialog");
    expect(within(dlg).getByLabelText("Applies to")).toHaveValue("1");
    await userEvent.selectOptions(within(dlg).getByLabelText("Applies to"), "All novels (global)");
    await userEvent.click(within(dlg).getByRole("button", { name: "Save" }));
    expect(ipc.updateGlossaryTerm).toHaveBeenCalledWith(1, expect.objectContaining({ source: "林凡" }));
    expect(ipc.moveGlossaryTerm).toHaveBeenCalledWith(1, null);
  });

  it("selecting rows shows the bulk bar; delete asks first", async () => {
    setup(info([term(1, "林凡", "Lin Fan"), term(2, "叶", "Ye"), term(3, "青云宗", "Azure Sect")]));
    vi.mocked(ipc.deleteGlossaryTerms).mockResolvedValue(2);
    await screen.findByText("林凡");
    expect(screen.queryByText(/selected$/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByLabelText("Select 林凡"));
    await userEvent.click(screen.getByLabelText("Select 叶"));
    expect(screen.getByText("2 selected")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Delete selected" }));
    const dlg = screen.getByRole("dialog");
    expect(within(dlg).getByText("Delete 2 terms? This can't be undone.")).toBeInTheDocument();
    await userEvent.click(within(dlg).getByRole("button", { name: "Delete" }));
    expect(ipc.deleteGlossaryTerms).toHaveBeenCalledWith([1, 2]);
    await vi.waitFor(() => expect(screen.queryByText(/selected$/)).not.toBeInTheDocument());
  });

  it("the header checkbox selects only the rows shown, and Clear selection clears", async () => {
    setup(info([term(1, "林凡", "Lin Fan"), term(2, "青云宗", "Azure Sect")]));
    await screen.findByText("林凡");
    await userEvent.type(screen.getByLabelText("Search terms"), "azure");
    await userEvent.click(screen.getByLabelText("Select all"));
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Clear selection" }));
    expect(screen.queryByText(/selected$/)).not.toBeInTheDocument();
  });

  it("bulk category, swap and scope call the bulk commands and clear the selection", async () => {
    setup(info([term(1, "林凡", "Lin Fan"), term(2, "叶", "Ye")]));
    vi.mocked(ipc.updateGlossaryTerms).mockResolvedValue(2);
    vi.mocked(ipc.moveGlossaryTerms).mockResolvedValue(2);
    await screen.findByText("林凡");
    await userEvent.click(screen.getByLabelText("Select all"));
    await userEvent.selectOptions(screen.getByLabelText("Set category for selected"), "Monster");
    expect(ipc.updateGlossaryTerms).toHaveBeenCalledWith([1, 2], { category: "Monster" });
    await vi.waitFor(() => expect(screen.queryByText(/selected$/)).not.toBeInTheDocument());
    await userEvent.click(screen.getByLabelText("Select all"));
    await userEvent.click(within(screen.getByRole("group", { name: "Swap selected" })).getByRole("button", { name: "Off" }));
    expect(ipc.updateGlossaryTerms).toHaveBeenLastCalledWith([1, 2], { swap: "off" });
    await vi.waitFor(() => expect(screen.queryByText(/selected$/)).not.toBeInTheDocument());
    await userEvent.click(screen.getByLabelText("Select all"));
    await userEvent.selectOptions(screen.getByLabelText("Applies to selected"), "All novels (global)");
    expect(ipc.moveGlossaryTerms).toHaveBeenCalledWith([1, 2], null);
  });

  it("the swap switch reads and writes the glossarySwap setting", async () => {
    setup(info([term(1, "林凡", "Lin Fan")]), { glossarySwap: "false" });
    await screen.findByText("林凡");
    const sw = screen.getByRole("switch", { name: /Swap terms into the text/ });
    await vi.waitFor(() => expect(sw).not.toBeChecked());
    await userEvent.click(sw);
    expect(ipc.setSetting).toHaveBeenCalledWith("glossarySwap", "true");
    expect(sw).toBeChecked();
  });
});
