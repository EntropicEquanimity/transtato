import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Paragraph } from "@/lib/ipc";
import ChapterView from "./ChapterView";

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
        <ChapterView paragraphs={paras} selected={[]} showDrafts onSelect={() => {}} />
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
      <ChapterView paragraphs={paras} selected={[1]} showDrafts onSelect={onSelect} />
    );
    expect(screen.getByText("My draft")).toBeInTheDocument();
    expect(screen.getByText("The source text changed since this draft")).toBeInTheDocument();
    expect(screen.getByText("Paragraph 1").closest("button")).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(screen.getByText("Paragraph 0"));
    expect(onSelect).toHaveBeenCalledWith(0, false);
    fireEvent.click(screen.getByText("Paragraph 1"), { shiftKey: true });
    expect(onSelect).toHaveBeenLastCalledWith(1, true);
    rerender(<ChapterView paragraphs={paras} selected={[]} showDrafts={false} onSelect={onSelect} />);
    expect(screen.queryByText("My draft")).toBeNull();
  });
});
