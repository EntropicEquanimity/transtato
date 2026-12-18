import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import type { Chapter, Paragraph } from "@/lib/ipc";
import ChapterView from "./ChapterView";

vi.mock("@/lib/ipc", () => ({ updateChapterMeta: vi.fn(), getSetting: vi.fn().mockResolvedValue(true), setSetting: vi.fn() }));

const chap: Chapter = {
  id: 1, novelId: 1, number: 5, titleSrc: "第五章", titleEn: "Five", url: null,
  status: "raw", rawVersion: 1, updatedAt: "", part: null, kind: "chapter",
};
const mk = (i: number, extra: Partial<Paragraph> = {}): Paragraph => ({
  id: i + 1, chapterId: 1, rawVersion: 1, idx: i, text: `Paragraph ${i}`, draft: null, staleDraft: false, ...extra,
});

beforeAll(() => {
  // jsdom has no layout: give every element a size so the list can measure.
  Object.defineProperty(HTMLElement.prototype, "offsetHeight", { configurable: true, get: () => 100 });
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 760 });
  Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 700 });
  Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 760 });
});

describe("ChapterView", () => {
  it("renders 500 paragraphs with fewer than 100 in the DOM", () => {
    const paras = Array.from({ length: 500 }, (_, i) => mk(i));
    render(
      <div style={{ height: 700 }}>
        <ChapterView chapter={chap} onChapterChange={() => {}} paragraphs={paras} selected={[]} showDrafts showRaws sourceLang="zh" onSelect={() => {}} />
      </div>
    );
    const n = screen.getAllByRole("button").length;
    expect(n).toBeGreaterThan(0);
    expect(n).toBeLessThan(100);
  });

  it("flags stale drafts, hides drafts on request and reports clicks", async () => {
    const paras = [mk(0, { draft: "My draft", staleDraft: true }), mk(1)];
    const onSelect = vi.fn();
    const { rerender } = render(
      <ChapterView chapter={chap} onChapterChange={() => {}} paragraphs={paras} selected={[1]} showDrafts showRaws sourceLang="zh" onSelect={onSelect} />
    );
    expect(screen.getByText("My draft")).toBeInTheDocument();
    expect(screen.getByText("The source text changed since this draft")).toBeInTheDocument();
    expect(screen.getByText("Paragraph 1").closest("button")).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(screen.getByText("Paragraph 0"));
    expect(onSelect).toHaveBeenCalledWith(0, false);
    fireEvent.click(screen.getByText("Paragraph 1"), { shiftKey: true });
    expect(onSelect).toHaveBeenLastCalledWith(1, true);
    rerender(<ChapterView chapter={chap} onChapterChange={() => {}} paragraphs={paras} selected={[]} showDrafts={false} showRaws sourceLang="zh" onSelect={onSelect} />);
    expect(screen.queryByText("My draft")).toBeNull();
  });

  it("title row is the first child of the chapter view", () => {
    render(
      <div style={{ height: 700 }}>
        <ChapterView chapter={chap} onChapterChange={() => {}} paragraphs={[mk(0)]} selected={[]} showDrafts showRaws sourceLang="zh" onSelect={() => {}} />
      </div>
    );
    const scroller = screen.getByTestId("chapter-scroll");
    const first = scroller.firstElementChild as HTMLElement;
    expect(first).toHaveAttribute("data-testid", "title-row");
    expect(first).toHaveTextContent("第五章");
    expect(screen.getByLabelText("English title")).toHaveValue("Five");
    expect(screen.getByLabelText("Chapter number")).toHaveValue(5);
    expect(screen.getByLabelText("Part")).toHaveValue(null);
  });

  it("a summary shows a Summary label and no number or part inputs", () => {
    render(
      <div style={{ height: 700 }}>
        <ChapterView chapter={{ ...chap, number: 0, kind: "summary" }} onChapterChange={() => {}} paragraphs={[mk(0)]} selected={[]} showDrafts showRaws sourceLang="zh" onSelect={() => {}} />
      </div>
    );
    expect(screen.queryByLabelText("Chapter number")).toBeNull();
    expect(screen.queryByLabelText("Part")).toBeNull();
    expect(screen.getByTestId("title-row")).toHaveTextContent("Summary");
    expect(screen.getByLabelText("English title")).toBeInTheDocument();
  });

  it("editing English title saves on blur", async () => {
    const onChange = vi.fn();
    vi.mocked(ipc.updateChapterMeta).mockResolvedValue({ ...chap, titleEn: "Five!" });
    render(
      <div style={{ height: 700 }}>
        <ChapterView chapter={chap} onChapterChange={onChange} paragraphs={[mk(0)]} selected={[]} showDrafts showRaws sourceLang="zh" onSelect={() => {}} />
      </div>
    );
    const input = screen.getByLabelText("English title");
    await userEvent.clear(input);
    await userEvent.type(input, "Five!");
    await userEvent.tab();
    await vi.waitFor(() => expect(ipc.updateChapterMeta).toHaveBeenCalledWith(1, { titleEn: "Five!" }));
    await vi.waitFor(() => expect(onChange).toHaveBeenCalledWith({ ...chap, titleEn: "Five!" }));
  });

  it("duplicate number/part shows an error and keeps the old value", async () => {
    vi.mocked(ipc.updateChapterMeta).mockRejectedValue({ kind: "duplicate", message: "Chapter 6 already exists." });
    render(
      <div style={{ height: 700 }}>
        <ChapterView chapter={chap} onChapterChange={() => {}} paragraphs={[mk(0)]} selected={[]} showDrafts showRaws sourceLang="zh" onSelect={() => {}} />
      </div>
    );
    const num = screen.getByLabelText("Chapter number");
    await userEvent.clear(num);
    await userEvent.type(num, "6");
    await userEvent.tab();
    expect(await screen.findByRole("alert")).toHaveTextContent("Chapter 6 already exists.");
    expect(num).toHaveValue(5);
  });
});
