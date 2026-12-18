import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import type { Chapter, EngineInfo, Paragraph, TranslationEvent } from "@/lib/ipc";
import TranslatePanel from "./TranslatePanel";
import { prefillDraft } from "./draftPlan";

vi.mock("@/lib/ipc", () => ({
  getSetting: vi.fn(),
  setSetting: vi.fn(),
  listEngines: vi.fn(),
  translate: vi.fn(),
  onTranslation: vi.fn(),
  saveDrafts: vi.fn(),
  setChapterStatus: vi.fn(),
  guessTermSource: vi.fn(),
  listNovels: vi.fn(),
  addGlossaryTerm: vi.fn(),
  getGlossary: vi.fn(),
}));

const eng = (id: string, name: string, order: number, enabled = true): EngineInfo => ({
  id, name, needsKey: false, hasKey: false, enabled, order, color: "#5CC8B8", freeNote: null,
});
const engines = [eng("google_free", "Google Translate", 1), eng("deepl", "DeepL", 2), eng("bing_free", "Bing", 3, false)];
const chapter: Chapter = {
  id: 1, novelId: 1, number: 1, titleSrc: "章", titleEn: "One", url: null, status: "raw", rawVersion: 1, updatedAt: "", part: null, kind: "chapter",
};
const para = (id: number): Paragraph => ({
  id, chapterId: 1, rawVersion: 1, idx: id, text: `src ${id}`, draft: null, staleDraft: false,
});

let rerenderWith: (sel: Paragraph[]) => void = () => {};
let emit: (e: TranslationEvent) => void = () => {};

/** Delivers events, then lets the hook's per-frame batching apply them. */
async function emitAndFlush(...events: TranslationEvent[]) {
  await act(async () => {
    events.forEach((e) => emit(e));
    await new Promise((r) => requestAnimationFrame(() => r(null)));
  });
}

function setup(selected = [para(1), para(2)], onInserted = vi.fn(), settings: Record<string, unknown> = {}) {
  vi.mocked(ipc.getSetting).mockImplementation(async (k: string, d: unknown) =>
    (k === "googleNoticeSeen" ? true : k in settings ? settings[k] : d) as never
  );
  vi.mocked(ipc.setSetting).mockResolvedValue(undefined);
  vi.mocked(ipc.listEngines).mockResolvedValue(engines);
  vi.mocked(ipc.translate).mockResolvedValue(undefined);
  vi.mocked(ipc.saveDrafts).mockResolvedValue(undefined);
  vi.mocked(ipc.setChapterStatus).mockResolvedValue(undefined);
  vi.mocked(ipc.onTranslation).mockImplementation(async (cb) => {
    emit = cb;
    return () => {};
  });
  const ui = (sel: Paragraph[]) => (
    <MemoryRouter>
      <TranslatePanel chapter={chapter} selected={sel} onInserted={onInserted} onClose={() => {}} />
    </MemoryRouter>
  );
  const { rerender } = render(ui(selected));
  rerenderWith = (sel) => rerender(ui(sel));
  return onInserted;
}

describe("TranslatePanel", () => {
  it("shows one Google Translate card and no highlights by default", async () => {
    setup([para(1)]);
    expect(await screen.findByText("Google Translate")).toBeInTheDocument();
    await vi.waitFor(() => expect(ipc.translate).toHaveBeenCalledWith([1], ["google_free"]));
    await emitAndFlush({ engineId: "google_free", paragraphId: 1, text: "The boy did" });
    expect(screen.getAllByTestId("engine-card")).toHaveLength(1);
    expect(document.querySelector("mark")).toBeNull();
  });

  it("flags glossary terms the engine ignored, deduped across paragraphs", async () => {
    setup([para(1), para(2)]);
    await screen.findByText("Google Translate");
    await emitAndFlush(
      { engineId: "google_free", paragraphId: 1, text: "One", glossaryMisses: ["林凡", "青云宗"] },
      { engineId: "google_free", paragraphId: 2, text: "Two", glossaryMisses: ["林凡"] }
    );
    expect(screen.getByText("Ignored glossary: 林凡, 青云宗")).toBeInTheDocument();
  });

  it("underlines glossary targets that were swapped into the source", async () => {
    setup([para(1)]);
    await screen.findByText("Google Translate");
    await emitAndFlush({
      engineId: "google_free",
      paragraphId: 1,
      text: "Then lin fan left",
      glossaryUsed: ["Lin Fan"],
    });
    const hit = screen.getByTitle("From your glossary");
    expect(hit).toHaveTextContent("lin fan");
    expect(hit.className).toContain("decoration-dotted");
  });

  it("2 engines from Settings shows 2 cards with highlights", async () => {
    setup([para(1)], vi.fn(), { enginesShown: 2 });
    await screen.findByText("Google Translate");
    await vi.waitFor(() => expect(ipc.translate).toHaveBeenCalledWith([1], ["google_free", "deepl"]));
    await emitAndFlush(
      { engineId: "google_free", paragraphId: 1, text: "The boy did" },
      { engineId: "deepl", paragraphId: 1, text: "The man did" }
    );
    expect(screen.getAllByTestId("engine-card")).toHaveLength(2);
    expect(Array.from(document.querySelectorAll("mark")).map((m) => m.textContent?.trim())).toEqual(["boy", "man"]);
  });

  it("diff highlights off renders no marks", async () => {
    setup([para(1)], vi.fn(), { diffHighlights: false, enginesShown: 2 });
    await screen.findByText("Google Translate");
    await vi.waitFor(() => expect(ipc.translate).toHaveBeenCalledWith([1], ["google_free", "deepl"]));
    await emitAndFlush(
      { engineId: "google_free", paragraphId: 1, text: "The boy did" },
      { engineId: "deepl", paragraphId: 1, text: "The man did" }
    );
    expect(screen.getAllByTestId("engine-card")).toHaveLength(2);
    expect(document.querySelector("mark")).toBeNull();
  });

  it("keeps results that arrived and explains a blocked Google", async () => {
    setup([para(1), para(2)]);
    await screen.findByText("Google Translate");
    await emitAndFlush(
      { engineId: "google_free", paragraphId: 1, text: "Kept" },
      { engineId: "google_free", paragraphId: 2, error: { kind: "blocked", message: "x" } }
    );
    expect(screen.getByText("Kept")).toBeInTheDocument();
    expect(screen.getByText("Google Translate isn't responding right now")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Set up DeepL" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Set up Gemini" })).toBeInTheDocument();
  });

  it("Insert splits the draft on blank lines and marks the chapter drafted", async () => {
    const onInserted = setup([para(1), para(2)]);
    await screen.findByText("Google Translate");
    await userEvent.type(screen.getByLabelText("YOUR DRAFT"), "First{Enter}{Enter}Second");
    await userEvent.click(screen.getByRole("button", { name: "Insert into chapter" }));
    await vi.waitFor(() => expect(onInserted).toHaveBeenCalled());
    expect(ipc.saveDrafts).toHaveBeenCalledWith([
      { paragraphId: 1, text: "First", sourceEngine: null },
      { paragraphId: 2, text: "Second", sourceEngine: null },
    ]);
    expect(ipc.setChapterStatus).toHaveBeenCalledWith(1, "drafted");
  });

  it("asks, then puts everything in the first paragraph when the counts differ; Use fills the box", async () => {
    setup([para(1), para(2)]);
    await screen.findByText("Google Translate");
    await emitAndFlush(
      { engineId: "google_free", paragraphId: 1, text: "One" },
      { engineId: "google_free", paragraphId: 2, text: "Two" }
    );
    const card = screen.getByTestId("engine-card");
    await userEvent.click(within(card).getByRole("button", { name: "Use Google Translate" }));
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("One\n\nTwo");
    await userEvent.type(screen.getByLabelText("YOUR DRAFT"), "{Enter}{Enter}Three");
    await userEvent.click(screen.getByRole("button", { name: "Insert into chapter" }));
    await userEvent.click(screen.getByRole("button", { name: "Put it all in the first paragraph" }));
    await vi.waitFor(() => expect(ipc.saveDrafts).toHaveBeenCalled());
    expect(ipc.saveDrafts).toHaveBeenCalledWith([
      { paragraphId: 1, text: "One\n\nTwo\n\nThree", sourceEngine: "google_free" },
    ]);
  });

  it("panel has no engines-at-once control", async () => {
    setup([para(1)]);
    await screen.findByText("Google Translate");
    for (const n of ["1", "2", "3", "4"]) {
      expect(screen.queryByRole("button", { name: n })).toBeNull();
    }
  });

  it("draft box min height grows with selection", async () => {
    setup([para(1)]);
    await screen.findByText("Google Translate");
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveAttribute("rows", "6");
  });

  it("draft box rows grow with 4 paragraphs and cap at 24", async () => {
    setup([para(1), para(2), para(3), para(4)]);
    await screen.findByText("Google Translate");
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveAttribute("rows", "12");
  });

  it("draft box is capped at 24 rows", async () => {
    setup(Array.from({ length: 12 }, (_, i) => para(i + 1)));
    await screen.findByText("Google Translate");
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveAttribute("rows", "24");
  });

  it("selected paragraphs with drafts fill the draft box", async () => {
    setup([{ ...para(1), draft: "A" }, { ...para(2), draft: "B" }]);
    await screen.findByText("Google Translate");
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("── ¶ 1 ──\nA\n\n── ¶ 2 ──\nB");
  });

  it("toolbar bold wraps the selection and Ctrl+B works", async () => {
    setup([para(1)]);
    await screen.findByText("Google Translate");
    const box = screen.getByLabelText("YOUR DRAFT") as HTMLTextAreaElement;
    await userEvent.type(box, "word");
    box.setSelectionRange(0, 4);
    await userEvent.click(screen.getByRole("button", { name: "Bold" }));
    expect(box).toHaveValue("**word**");
    box.setSelectionRange(2, 6);
    await userEvent.keyboard("{Control>}i{/Control}");
    expect(box).toHaveValue("***word***");
  });
});

describe("TranslatePanel draft box and selection changes", () => {
  it("selection change refills when untouched", async () => {
    setup([{ ...para(1), draft: "A" }]);
    await screen.findByText("Google Translate");
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("A");
    act(() => rerenderWith([{ ...para(2), draft: "B" }]));
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("B");
    expect(screen.queryByText(/You have unsaved text/)).toBeNull();
  });

  it("selection change keeps unsaved typed text", async () => {
    setup([{ ...para(1), draft: "A" }]);
    await screen.findByText("Google Translate");
    await userEvent.type(screen.getByLabelText("YOUR DRAFT"), " more");
    act(() => rerenderWith([{ ...para(2), draft: "B" }]));
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("A more");
    expect(
      screen.getByText("You have unsaved text. Insert it, or Clear to load the selected drafts.")
    ).toBeInTheDocument();
  });

  it("clear refills from selection", async () => {
    setup([{ ...para(1), draft: "A" }]);
    await screen.findByText("Google Translate");
    await userEvent.type(screen.getByLabelText("YOUR DRAFT"), " more");
    act(() => rerenderWith([{ ...para(2), draft: "B" }]));
    await userEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("B");
    expect(screen.queryByText(/You have unsaved text/)).toBeNull();
  });
});

describe("prefillDraft", () => {
  it("prefillDraft puts each draft under a marker", () => {
    expect(prefillDraft([{ ...para(1), draft: "A" }, { ...para(2), draft: "B" }])).toBe(
      "── ¶ 1 ──\nA\n\n── ¶ 2 ──\nB"
    );
  });
  it("prefillDraft empty when none", () => {
    expect(prefillDraft([para(1), para(2)])).toBe("");
  });
  it("prefillDraft keeps positions for partial drafts", () => {
    expect(prefillDraft([para(1), { ...para(2), draft: "B" }])).toBe("── ¶ 1 ──\n\n\n── ¶ 2 ──\nB");
  });
  it("prefillDraft gives one paragraph its plain draft", () => {
    expect(prefillDraft([{ ...para(1), draft: "A" }])).toBe("A");
  });
});

describe("TranslatePanel insert round trip", () => {
  const insertBtn = () => screen.getByRole("button", { name: "Insert into chapter" });
  const boxEl = () => screen.getByLabelText("YOUR DRAFT") as HTMLTextAreaElement;
  function typeRaw(text: string) {
    fireEvent.change(boxEl(), { target: { value: text } });
  }

  it("insert with a gap keeps positions", async () => {
    setup([{ ...para(1), draft: "A" }, para(2), { ...para(3), draft: "C" }]);
    await screen.findByText("Google Translate");
    typeRaw(boxEl().value.replace("A", "A2").replace("C", "C2"));
    await userEvent.click(insertBtn());
    await vi.waitFor(() => expect(ipc.saveDrafts).toHaveBeenCalled());
    expect(ipc.saveDrafts).toHaveBeenCalledWith([
      { paragraphId: 1, text: "A2", sourceEngine: null },
      { paragraphId: 3, text: "C2", sourceEngine: null },
    ]);
  });

  it("an empty block never clears an existing draft", async () => {
    setup([{ ...para(1), draft: "A" }, { ...para(2), draft: "B" }]);
    await screen.findByText("Google Translate");
    typeRaw("── ¶ 1 ──\n\n\n── ¶ 2 ──\nB2");
    await userEvent.click(insertBtn());
    await vi.waitFor(() => expect(ipc.saveDrafts).toHaveBeenCalled());
    expect(ipc.saveDrafts).toHaveBeenCalledWith([{ paragraphId: 2, text: "B2", sourceEngine: null }]);
  });

  it("draft containing separator round trips", async () => {
    const a = "First\n\n---\n\nStill first";
    setup([{ ...para(1), draft: a }, { ...para(2), draft: "B" }]);
    await screen.findByText("Google Translate");
    await userEvent.click(insertBtn());
    await vi.waitFor(() => expect(ipc.saveDrafts).toHaveBeenCalled());
    expect(ipc.saveDrafts).toHaveBeenCalledWith([
      { paragraphId: 1, text: a, sourceEngine: null },
      { paragraphId: 2, text: "B", sourceEngine: null },
    ]);
  });

  it("mismatched block count asks before using first paragraph", async () => {
    setup([para(1), para(2)]);
    await screen.findByText("Google Translate");
    typeRaw("One\n\nTwo\n\nThree");
    await userEvent.click(insertBtn());
    expect(ipc.saveDrafts).not.toHaveBeenCalled();
    expect(
      screen.getByText(/This text has 3 blocks for 2 paragraphs\. Put it all in the first paragraph\?/)
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(ipc.saveDrafts).not.toHaveBeenCalled();
    await userEvent.click(insertBtn());
    await userEvent.click(screen.getByRole("button", { name: "Put it all in the first paragraph" }));
    await vi.waitFor(() => expect(ipc.saveDrafts).toHaveBeenCalled());
    expect(ipc.saveDrafts).toHaveBeenCalledWith([
      { paragraphId: 1, text: "One\n\nTwo\n\nThree", sourceEngine: null },
    ]);
  });

  it("markers are not saved", async () => {
    setup([{ ...para(1), draft: "A" }, { ...para(2), draft: "B" }]);
    await screen.findByText("Google Translate");
    await userEvent.click(insertBtn());
    await vi.waitFor(() => expect(ipc.saveDrafts).toHaveBeenCalled());
    for (const it of vi.mocked(ipc.saveDrafts).mock.calls[0][0]) expect(it.text).not.toMatch(/¶/);
  });
});

describe("TranslatePanel add to glossary", () => {
  const addBtn = () => screen.getByRole("button", { name: "Add to glossary" });

  async function showOutput() {
    setup([para(1)]);
    await screen.findByText("Google Translate");
    await emitAndFlush({ engineId: "google_free", paragraphId: 1, text: "Lin Fan left" });
  }
  function selectOutput() {
    const out = document.querySelector("[data-engine-output]")!;
    const range = document.createRange();
    range.selectNodeContents(out);
    const sel = window.getSelection()!;
    sel.removeAllRanges();
    sel.addRange(range);
    act(() => {
      document.dispatchEvent(new Event("selectionchange"));
    });
  }

  beforeEach(() => {
    vi.mocked(ipc.guessTermSource).mockResolvedValue("林凡");
    vi.mocked(ipc.listNovels).mockResolvedValue([
      { id: 1, titleSrc: "书", titleEn: "Book" } as never,
    ]);
    vi.mocked(ipc.addGlossaryTerm).mockResolvedValue({} as never);
    vi.mocked(ipc.getGlossary).mockResolvedValue({ terms: [], globalTerms: [] } as never);
  });

  it("is disabled until some translation text is selected", async () => {
    await showOutput();
    expect(addBtn()).toBeDisabled();
    expect(addBtn()).toHaveAttribute("title", "Select some of the translation first");
    selectOutput();
    expect(addBtn()).toBeEnabled();
  });

  it("opens prefilled with the English and the guessed Chinese, and saves to the novel", async () => {
    await showOutput();
    selectOutput();
    await userEvent.click(addBtn());
    expect(await screen.findByRole("heading", { name: "Add term" })).toBeInTheDocument();
    expect(ipc.guessTermSource).toHaveBeenCalledWith("Lin Fan left", "src 1");
    expect(screen.getByLabelText("Source")).toHaveValue("林凡");
    expect(screen.getByLabelText("English")).toHaveValue("Lin Fan left");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => expect(ipc.addGlossaryTerm).toHaveBeenCalled());
    const [scope, term] = vi.mocked(ipc.addGlossaryTerm).mock.calls[0];
    expect(scope).toBe(1);
    expect(term).toMatchObject({ source: "林凡", target: "Lin Fan left" });
    expect(await screen.findByText("Added to glossary", { selector: "span[aria-hidden]" })).toBeInTheDocument();
  });
});
