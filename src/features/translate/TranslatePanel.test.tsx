import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import type { Chapter, EngineInfo, Paragraph, TranslationEvent } from "@/lib/ipc";
import TranslatePanel, { prefillDraft } from "./TranslatePanel";

vi.mock("@/lib/ipc", () => ({
  getSetting: vi.fn(),
  setSetting: vi.fn(),
  listEngines: vi.fn(),
  translate: vi.fn(),
  onTranslation: vi.fn(),
  saveDrafts: vi.fn(),
  setChapterStatus: vi.fn(),
}));

const eng = (id: string, name: string, order: number, enabled = true): EngineInfo => ({
  id, name, needsKey: false, hasKey: false, enabled, order, color: "#5CC8B8", freeNote: null,
});
const engines = [eng("google_free", "Google Translate", 1), eng("deepl", "DeepL", 2), eng("bing_free", "Bing", 3, false)];
const chapter: Chapter = {
  id: 1, novelId: 1, number: 1, titleSrc: "章", titleEn: "One", url: null, status: "raw", rawVersion: 1, updatedAt: "", part: null,
};
const para = (id: number): Paragraph => ({
  id, chapterId: 1, rawVersion: 1, idx: id, text: `src ${id}`, draft: null, staleDraft: false,
});

let rerenderWith: (sel: Paragraph[]) => void = () => {};
let emit: (e: TranslationEvent) => void = () => {};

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
    act(() => emit({ engineId: "google_free", paragraphId: 1, text: "The boy did" }));
    expect(screen.getAllByTestId("engine-card")).toHaveLength(1);
    expect(document.querySelector("mark")).toBeNull();
  });

  it("2 engines from Settings shows 2 cards with highlights", async () => {
    setup([para(1)], vi.fn(), { enginesShown: 2 });
    await screen.findByText("Google Translate");
    await vi.waitFor(() => expect(ipc.translate).toHaveBeenCalledWith([1], ["google_free", "deepl"]));
    act(() => {
      emit({ engineId: "google_free", paragraphId: 1, text: "The boy did" });
      emit({ engineId: "deepl", paragraphId: 1, text: "The man did" });
    });
    expect(screen.getAllByTestId("engine-card")).toHaveLength(2);
    expect(Array.from(document.querySelectorAll("mark")).map((m) => m.textContent?.trim())).toEqual(["boy", "man"]);
  });

  it("diff highlights off renders no marks", async () => {
    setup([para(1)], vi.fn(), { diffHighlights: false, enginesShown: 2 });
    await screen.findByText("Google Translate");
    await vi.waitFor(() => expect(ipc.translate).toHaveBeenCalledWith([1], ["google_free", "deepl"]));
    act(() => {
      emit({ engineId: "google_free", paragraphId: 1, text: "The boy did" });
      emit({ engineId: "deepl", paragraphId: 1, text: "The man did" });
    });
    expect(screen.getAllByTestId("engine-card")).toHaveLength(2);
    expect(document.querySelector("mark")).toBeNull();
  });

  it("keeps results that arrived and explains a blocked Google", async () => {
    setup([para(1), para(2)]);
    await screen.findByText("Google Translate");
    act(() => {
      emit({ engineId: "google_free", paragraphId: 1, text: "Kept" });
      emit({ engineId: "google_free", paragraphId: 2, error: { kind: "blocked", message: "x" } });
    });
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

  it("puts everything in the first paragraph when the counts differ, and Use fills the box", async () => {
    setup([para(1), para(2)]);
    await screen.findByText("Google Translate");
    act(() => {
      emit({ engineId: "google_free", paragraphId: 1, text: "One" });
      emit({ engineId: "google_free", paragraphId: 2, text: "Two" });
    });
    const card = screen.getByTestId("engine-card");
    await userEvent.click(within(card).getByRole("button", { name: "Use Google Translate" }));
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("One\n\nTwo");
    await userEvent.type(screen.getByLabelText("YOUR DRAFT"), "{Enter}{Enter}Three");
    await userEvent.click(screen.getByRole("button", { name: "Insert into chapter" }));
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
    expect(screen.getByLabelText("YOUR DRAFT")).toHaveValue("A\n\nB");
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
  it("prefillDraft joins existing drafts", () => {
    expect(prefillDraft([{ ...para(1), draft: "A" }, { ...para(2), draft: "B" }])).toBe("A\n\nB");
  });
  it("prefillDraft empty when none", () => {
    expect(prefillDraft([para(1), para(2)])).toBe("");
  });
  it("prefillDraft keeps positions for partial drafts", () => {
    expect(prefillDraft([para(1), { ...para(2), draft: "B" }])).toBe("\n\nB");
    expect(prefillDraft([{ ...para(1), draft: "A" }, para(2), { ...para(3), draft: "C" }])).toBe("A\n\n\n\nC");
  });
});
