import userEvent from "@testing-library/user-event";
import { render, screen } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import type { Chapter } from "@/lib/ipc";
import TranslatePage from "./TranslatePage";

vi.mock("@/lib/ipc", () => ({
  getSetting: vi.fn(),
  setSetting: vi.fn(),
  getChapter: vi.fn(),
  listEngines: vi.fn(),
  translate: vi.fn(),
  onTranslation: vi.fn(),
  saveDrafts: vi.fn(),
  setChapterStatus: vi.fn(),
  updateChapterMeta: vi.fn(),
  chapterAsText: vi.fn(),
  exportChapter: vi.fn(),
  pickFolder: vi.fn(),
  getNovel: vi.fn().mockResolvedValue(undefined),
  showView: vi.fn(),
}));

const chapter: Chapter = {
  id: 7, novelId: 1, number: 7, titleSrc: "第七章", titleEn: "Seven", url: null,
  status: "raw", rawVersion: 1, updatedAt: "", part: null, kind: "chapter",
};

function setup(settings: Record<string, unknown>, path = "/translate") {
  vi.mocked(ipc.getSetting).mockImplementation(async (k: string, d: unknown) =>
    (k in settings ? settings[k] : d) as never
  );
  vi.mocked(ipc.setSetting).mockResolvedValue(undefined);
  vi.mocked(ipc.listEngines).mockResolvedValue([]);
  vi.mocked(ipc.onTranslation).mockResolvedValue(() => {});
  render(
    <MemoryRouter initialEntries={[path]}>
      <Routes>
        <Route path="/translate/:chapterId?" element={<TranslatePage />} />
      </Routes>
    </MemoryRouter>
  );
}

describe("TranslatePage reopen", () => {
  beforeEach(() => vi.clearAllMocks());

  it("opens last chapter", async () => {
    vi.mocked(ipc.getChapter).mockResolvedValue({ chapter, paragraphs: [] });
    setup({ lastChapterId: 7 });
    expect(await screen.findByDisplayValue("Seven")).toBeInTheDocument();
    expect(ipc.getChapter).toHaveBeenCalledWith(7);
    expect(ipc.setSetting).toHaveBeenCalledWith("lastChapterId", 7);
  });

  it("deleted last chapter shows picker and clears the setting", async () => {
    vi.mocked(ipc.getChapter).mockRejectedValue({ kind: "notFound", message: "gone" });
    setup({ lastChapterId: 7 });
    expect(await screen.findByText(/Pick a chapter to translate/)).toBeInTheDocument();
    await vi.waitFor(() => expect(ipc.setSetting).toHaveBeenCalledWith("lastChapterId", null));
  });

  it("toggle off shows picker", async () => {
    setup({ lastChapterId: 7, reopenLastChapter: false });
    expect(await screen.findByText(/Pick a chapter to translate/)).toBeInTheDocument();
    expect(ipc.getChapter).not.toHaveBeenCalled();
  });
});

describe("TranslatePage summary", () => {
  beforeEach(() => vi.clearAllMocks());

  it("heading reads Summary", async () => {
    vi.mocked(ipc.getChapter).mockResolvedValue({
      chapter: { ...chapter, number: 0, kind: "summary" },
      paragraphs: [],
    });
    setup({}, "/translate/7");
    expect(await screen.findByRole("heading", { level: 1, name: "Summary" })).toBeInTheDocument();
  });

  it("a normal chapter still has number and part inputs", async () => {
    vi.mocked(ipc.getChapter).mockResolvedValue({ chapter, paragraphs: [] });
    setup({}, "/translate/7");
    expect(await screen.findByLabelText("Chapter number")).toBeInTheDocument();
    expect(screen.getByLabelText("Part")).toBeInTheDocument();
  });
});

describe("TranslatePage whole chapter", () => {
  beforeEach(() => vi.clearAllMocks());

  it("shows the Google notice before translating with google_free", async () => {
    const para = { id: 1, chapterId: 7, rawVersion: 1, idx: 0, text: "src", draft: null, staleDraft: false };
    vi.mocked(ipc.getChapter).mockResolvedValue({ chapter, paragraphs: [para] });
    vi.mocked(ipc.translate).mockResolvedValue(undefined);
    setup({ googleNoticeSeen: false }, "/translate/7");
    vi.mocked(ipc.listEngines).mockResolvedValue([
      { id: "google_free", name: "Google Translate", needsKey: false, hasKey: false, enabled: true, order: 1, color: "#000", freeNote: null },
    ]);
    await userEvent.click(await screen.findByRole("button", { name: "Translate whole chapter" }));
    await userEvent.click(await screen.findByRole("button", { name: "Translate" }));
    expect(await screen.findByText("About the free Google Translate")).toBeInTheDocument();
    expect(ipc.translate).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    await vi.waitFor(() => expect(ipc.translate).toHaveBeenCalledWith([1], ["google_free"]));
  });
});

describe("TranslatePage new post", () => {
  beforeEach(() => vi.clearAllMocks());

  it("post preview uses the just-edited title", async () => {
    const para = { id: 1, chapterId: 7, rawVersion: 1, idx: 0, text: "src", draft: "A draft", staleDraft: false };
    const edited = { ...chapter, titleEn: "Edited" };
    let saved = false;
    vi.mocked(ipc.getChapter).mockImplementation(async () => ({ chapter: saved ? edited : chapter, paragraphs: [para] }));
    vi.mocked(ipc.updateChapterMeta).mockImplementation(
      () => new Promise((res) => setTimeout(() => { saved = true; res(edited); }, 30))
    );
    vi.mocked(ipc.getNovel).mockResolvedValue({
      id: 1, titleSrc: "", titleEn: "N", sourceLang: "zh", site: "", bookUrlPrefix: null, updatedAt: "",
      status: "inProgress", acronym: "nv", wpCategory: "c", wpTags: [], chapterType: "",
    });
    setup({}, "/translate/7");
    const title = await screen.findByDisplayValue("Seven");
    await userEvent.clear(title);
    await userEvent.type(title, "Edited");
    await userEvent.click(await screen.findByRole("button", { name: "Create new post" }));
    expect(await screen.findByDisplayValue("Chapter 7: Edited")).toBeInTheDocument();
  });
});

describe("TranslatePage hide raws", () => {
  beforeAll(() => {
    // jsdom has no layout: give every element a size so the list can measure.
    Object.defineProperty(HTMLElement.prototype, "offsetHeight", { configurable: true, get: () => 100 });
    Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 760 });
    Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 700 });
    Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 760 });
  });
  beforeEach(() => vi.clearAllMocks());

  it("hides the source text, keeps empty paragraphs clickable, and excludes hide drafts", async () => {
    const mk = (id: number, draft: string | null) => ({
      id, chapterId: 7, rawVersion: 1, idx: id, text: `源文${id}`, draft, staleDraft: false,
    });
    vi.mocked(ipc.getChapter).mockResolvedValue({ chapter, paragraphs: [mk(1, "Draft one"), mk(2, null)] });
    setup({ lastChapterId: 7 });
    const user = userEvent.setup();
    expect(await screen.findByText("源文1")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Hide raws" }));
    expect(screen.queryByText("源文1")).toBeNull();
    expect(screen.getByText("Draft one")).toBeInTheDocument();
    expect(screen.getByText("(no draft yet)")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Hide drafts" }));
    expect(screen.getByText("源文1")).toBeInTheDocument();
    expect(screen.queryByText("Draft one")).toBeNull();
    expect(screen.getByRole("button", { name: "Hide raws" })).toBeInTheDocument();
  });
});
