import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import ImportDialog from "./ImportDialog";

vi.mock("@/lib/ipc", () => ({
  createNovel: vi.fn(),
  importFile: vi.fn(),
  nextChapterNumber: vi.fn(),
  pickImportFile: vi.fn(),
  saveRawChapterSplit: vi.fn(),
}));

const novel = { id: 7, titleSrc: "问道无声", titleEn: "The Soundless Way", sourceLang: "zh" as const, site: "", bookUrlPrefix: null, updatedAt: "", status: "inProgress" as const, acronym: "", wpCategory: "", wpTags: [], chapterType: "Chapter", chaptersTotal: 3, chaptersDone: 0 };

describe("ImportDialog", () => {
  beforeEach(() => {
    vi.mocked(ipc.nextChapterNumber).mockResolvedValue(4);
    vi.mocked(ipc.saveRawChapterSplit).mockResolvedValue([] as never);
  });

  it("pasted text becomes one chapter with split paragraphs", async () => {
    const onDone = vi.fn();
    render(<ImportDialog novels={[novel]} onDone={onDone} onCancel={() => {}} />);
    await userEvent.click(screen.getByRole("tab", { name: "Paste text" }));
    await userEvent.type(screen.getByLabelText("Chapter text"), "第一段{Enter}{Enter}第二段");
    expect(screen.getByText("2 paragraphs found.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Import" }));
    await vi.waitFor(() => expect(onDone).toHaveBeenCalledWith(1));
    expect(ipc.saveRawChapterSplit).toHaveBeenCalledTimes(1);
    expect(ipc.saveRawChapterSplit).toHaveBeenCalledWith(7, 4, "", null, ["第一段", "第二段"]);
  });

  it("a file with several chapters gets increasing numbers in a new novel", async () => {
    vi.mocked(ipc.pickImportFile).mockResolvedValue("C:\\books\\a.epub");
    vi.mocked(ipc.importFile).mockResolvedValue({
      title: "新书",
      chapters: [{ title: "A", paragraphs: ["x"] }, { title: "B", paragraphs: ["y"] }],
    });
    vi.mocked(ipc.createNovel).mockResolvedValue({ ...novel, id: 9 });
    vi.mocked(ipc.nextChapterNumber).mockResolvedValue(1);
    const onDone = vi.fn();
    render(<ImportDialog novels={[]} onDone={onDone} onCancel={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "Choose a file…" }));
    expect(await screen.findByText(/found 2 chapters/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Import" }));
    await vi.waitFor(() => expect(onDone).toHaveBeenCalledWith(2));
    expect(ipc.createNovel).toHaveBeenCalledWith(expect.objectContaining({ titleSrc: "新书" }));
    expect(ipc.saveRawChapterSplit).toHaveBeenNthCalledWith(1, 9, 1, "A", null, ["x"]);
    expect(ipc.saveRawChapterSplit).toHaveBeenNthCalledWith(2, 9, 2, "B", null, ["y"]);
  });
});
