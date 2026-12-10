import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";
import type { ChapterRow, ChapterStatus, NovelSummary } from "@/lib/ipc";
import * as ipc from "@/lib/ipc";
import LibraryPage from "./LibraryPage";

vi.mock("@/lib/ipc", () => ({
  listNovels: vi.fn(),
  listChapters: vi.fn(),
  createNovel: vi.fn(),
}));

const novels: NovelSummary[] = [
  { id: 1, titleSrc: "问道无声", titleEn: "The Soundless Way", sourceLang: "zh", site: "Qidian", bookUrlPrefix: null, updatedAt: "2026-12-10", status: "inProgress", acronym: "", wpCategory: "", wpTags: [], chapterType: "Chapter", chaptersTotal: 43, chaptersDone: 12 },
];
const mk = (id: number, status: ChapterStatus): ChapterRow => ({
  id, novelId: 1, number: id, titleSrc: "章", titleEn: `Title ${id}`, url: null,
  status, rawVersion: 1, updatedAt: "2026-12-10T10:00:00", part: null, novelTitle: "The Soundless Way",
});
const chapters = [mk(11, "ready"), mk(12, "drafted"), mk(13, "raw")];

function Where() {
  return <div data-testid="where">{useLocation().pathname}</div>;
}

function setup() {
  vi.mocked(ipc.listNovels).mockResolvedValue(novels);
  vi.mocked(ipc.listChapters).mockImplementation(async (_n, status) =>
    chapters.filter((c) => !status || c.status === status)
  );
  vi.mocked(ipc.createNovel).mockResolvedValue({ ...novels[0], id: 2 });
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
});
