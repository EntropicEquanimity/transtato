import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";
import type { ChapterRow, ChapterStatus, NovelSummary } from "@/lib/ipc";
import * as ipc from "@/lib/ipc";
import LibraryPage from "./LibraryPage";

vi.mock("@/lib/ipc", () => ({
  listNovels: vi.fn(),
  listChapters: vi.fn(),
  createNovel: vi.fn(),
  updateNovel: vi.fn(),
  deleteNovel: vi.fn(),
  deleteChapter: vi.fn(),
  saveSummary: vi.fn(),
  getSummary: vi.fn(),
}));

const novels: NovelSummary[] = [
  { id: 1, titleSrc: "问道无声", titleEn: "The Soundless Way", sourceLang: "zh", site: "Qidian", bookUrlPrefix: null, updatedAt: "2026-12-10", status: "inProgress", acronym: "", wpCategory: "", wpTags: [], chapterType: "Chapter", chaptersTotal: 43, chaptersDone: 12 },
];
const mk = (id: number, status: ChapterStatus): ChapterRow => ({
  id, novelId: 1, number: id, titleSrc: "章", titleEn: `Title ${id}`, url: null,
  status, rawVersion: 1, updatedAt: "2026-12-10T10:00:00", part: null, kind: "chapter", novelTitle: "The Soundless Way",
});
const chapters = [
  mk(11, "ready"),
  mk(12, "drafted"),
  mk(13, "raw"),
  { ...mk(118, "raw"), number: 118, part: 2 },
];

function Where() {
  return <div data-testid="where">{useLocation().pathname}</div>;
}

function setup() {
  vi.mocked(ipc.listNovels).mockResolvedValue(novels);
  vi.mocked(ipc.listChapters).mockImplementation(async (_n, status) =>
    chapters.filter((c) => !status || c.status === status)
  );
  vi.mocked(ipc.createNovel).mockResolvedValue({ ...novels[0], id: 2 });
  vi.mocked(ipc.deleteNovel).mockResolvedValue(undefined);
  vi.mocked(ipc.deleteChapter).mockResolvedValue(undefined);
  vi.mocked(ipc.getSummary).mockResolvedValue(null);
  render(
    <MemoryRouter initialEntries={["/library"]}>
      <Routes>
        <Route path="/library" element={<LibraryPage />} />
        <Route path="/translate/:id" element={<Where />} />
      </Routes>
    </MemoryRouter>
  );
}

describe("LibraryPage", () => {
  it("renders novel cards with progress text", async () => {
    setup();
    expect(await screen.findByText("The Soundless Way", { selector: "span" })).toBeInTheDocument();
    expect(screen.getByText("12 of 43 done")).toBeInTheDocument();
  });

  it("Ready filter shows only Ready rows", async () => {
    const user = userEvent.setup();
    setup();
    expect(await screen.findByText(/Title 12/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ready" }));
    expect(await screen.findByText(/Title 11/)).toBeInTheDocument();
    expect(screen.queryByText(/Title 12/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Title 13/)).not.toBeInTheDocument();
  });

  it("clicking a chapter row opens it in Translate", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByText(/Title 12/));
    expect(screen.getByTestId("where")).toHaveTextContent("/translate/12");
  });

  it("Add novel dialog calls createNovel with the entered values", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(screen.getByRole("button", { name: "+ Add novel" }));
    const dialog = screen.getByRole("dialog");
    await user.type(within(dialog).getByLabelText("Source title"), "星を数える魔女");
    await user.type(within(dialog).getByLabelText("English title"), "The Witch Who Counts Stars");
    await user.selectOptions(within(dialog).getByLabelText("Language"), "ja");
    await user.type(within(dialog).getByLabelText("Site"), "Kakuyomu");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(ipc.createNovel).toHaveBeenCalledWith({
      titleSrc: "星を数える魔女",
      titleEn: "The Witch Who Counts Stars",
      sourceLang: "ja",
      site: "Kakuyomu",
      bookUrlPrefix: null,
    });
  });

  it("clicking a novel filters chapters", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("button", { name: /Show chapters of The Soundless Way/ }));
    await waitFor(() => expect(ipc.listChapters).toHaveBeenLastCalledWith(1, null));
    await user.click(screen.getByRole("button", { name: "All novels" }));
    await waitFor(() => expect(ipc.listChapters).toHaveBeenLastCalledWith(null, null));
  });

  it("deleting a novel asks first", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("button", { name: /Menu for The Soundless Way/ }));
    await user.click(screen.getByRole("menuitem", { name: "Delete" }));
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent(
      "Delete The Soundless Way and its 43 chapters? Daily backups can bring it back."
    );
    expect(ipc.deleteNovel).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(ipc.deleteNovel).toHaveBeenCalledWith(1));
  });

  it("status badge shows In-Progress by default", async () => {
    setup();
    expect(await screen.findByText("In-Progress")).toBeInTheDocument();
  });

  it("chapter row shows part", async () => {
    setup();
    expect(await screen.findByText(/118 · Part 2/)).toBeInTheDocument();
  });

  it("deletes the only chapter via its menu", async () => {
    const user = userEvent.setup();
    setup();
    vi.mocked(ipc.listChapters).mockResolvedValue([chapters[0]]);
    await user.click(await screen.findByRole("button", { name: "Ready" }));
    await user.click(await screen.findByRole("button", { name: "Menu for chapter 11" }));
    const menu = screen.getByRole("menu");
    expect(menu.style.position).toBe("fixed");
    await user.click(within(menu).getByRole("menuitem", { name: "Delete" }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(ipc.deleteChapter).toHaveBeenCalledWith(11));
  });

  it("selects two chapters and deletes them without opening a row", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("checkbox", { name: "Select chapter 11" }));
    await user.click(screen.getByRole("checkbox", { name: "Select chapter 12" }));
    expect(screen.queryByTestId("where")).not.toBeInTheDocument();
    expect(screen.getByText("2 selected")).toBeInTheDocument();
    const bar = screen.getByText("2 selected").parentElement as HTMLElement;
    await user.click(within(bar).getByRole("button", { name: "Delete" }));
    expect(within(screen.getByRole("dialog")).getByText(/Delete 2 chapters\?/)).toBeInTheDocument();
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(ipc.deleteChapter).toHaveBeenCalledTimes(2));
    expect(ipc.deleteChapter).toHaveBeenCalledWith(11);
    expect(ipc.deleteChapter).toHaveBeenCalledWith(12);
    await waitFor(() => expect(screen.queryByText("2 selected")).not.toBeInTheDocument());
  });

  it("select-all checks every row, clear selection and filter change reset it", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("checkbox", { name: "Select all chapters" }));
    expect(screen.getByText("4 selected")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear selection" }));
    expect(screen.queryByText("4 selected")).not.toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "Select chapter 13" }));
    await user.click(screen.getByRole("button", { name: "Ready" }));
    await waitFor(() => expect(screen.queryByText("1 selected")).not.toBeInTheDocument());
  });

  it("shows Add summary for a selected novel without one and Edit summary text with one", async () => {
    const user = userEvent.setup();
    setup();
    expect(screen.queryByRole("button", { name: "Add summary" })).not.toBeInTheDocument();
    await user.click(await screen.findByText("The Soundless Way", { selector: "span" }));
    expect(await screen.findByRole("button", { name: "Add summary" })).toBeInTheDocument();
  });

  it("a summary row reads Summary and has summary labels", async () => {
    const user = userEvent.setup();
    setup();
    vi.mocked(ipc.listChapters).mockResolvedValue([
      { ...mk(50, "raw"), number: 0, titleEn: "", titleSrc: "", kind: "summary" },
    ]);
    vi.mocked(ipc.getSummary).mockResolvedValue({ ...mk(50, "raw"), number: 0, kind: "summary" });
    await user.click(await screen.findByText("The Soundless Way", { selector: "span" }));
    expect(await screen.findByRole("checkbox", { name: "Select summary" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit summary text" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Menu for summary" })).toBeInTheDocument();
    expect(screen.getByText("Summary")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Menu for summary" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete" }));
    expect(screen.getByText("Delete the summary page? Daily backups can bring it back.")).toBeInTheDocument();
  });

  it("button reads Edit summary text even when the listed rows hide the summary", async () => {
    const user = userEvent.setup();
    setup();
    vi.mocked(ipc.getSummary).mockResolvedValue({ ...mk(50, "raw"), number: 0, kind: "summary" });
    await user.click(await screen.findByText("The Soundless Way", { selector: "span" }));
    expect(await screen.findByRole("button", { name: "Edit summary text" })).toBeInTheDocument();
    expect(ipc.getSummary).toHaveBeenCalledWith(1);
  });
});
