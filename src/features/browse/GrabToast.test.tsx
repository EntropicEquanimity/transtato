import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import GrabToast, { type ToastState } from "./GrabToast";

const onTranslate = vi.fn();

function setup(toast: ToastState) {
  const onClose = vi.fn();
  onTranslate.mockClear();
  render(<GrabToast toast={toast} onClose={onClose} onTranslate={onTranslate} />);
  return onClose;
}

const saved: ToastState = {
  kind: "saved",
  chapterId: 77,
  chapterNumber: 13,
  paragraphs: 4,
  novelTitle: "问道无声",
};

describe("GrabToast", () => {
  afterEach(() => vi.useRealTimers());

  it("closes after 5 seconds", () => {
    vi.useFakeTimers();
    const onClose = setup(saved);
    act(() => vi.advanceTimersByTime(4999));
    expect(onClose).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("pauses while hovered", () => {
    vi.useFakeTimers();
    const onClose = setup(saved);
    fireEvent.mouseEnter(screen.getByRole("status"));
    act(() => vi.advanceTimersByTime(10000));
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.mouseLeave(screen.getByRole("status"));
    act(() => vi.advanceTimersByTime(5000));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("says what was grabbed", () => {
    setup(saved);
    expect(screen.getByText("Chapter 13 grabbed")).toBeInTheDocument();
    expect(screen.getByText("4 paragraphs · no garbled text · added to 问道无声")).toBeInTheDocument();
  });

  it("Translate now asks to open the chapter", async () => {
    setup(saved);
    await userEvent.click(screen.getByRole("button", { name: "Translate now" }));
    expect(onTranslate).toHaveBeenCalledWith(77);
  });

  it("Keep browsing dismisses", async () => {
    const onClose = setup(saved);
    await userEvent.click(screen.getByRole("button", { name: "Keep browsing" }));
    expect(onClose).toHaveBeenCalled();
  });

  it("a garbled grab warns and offers no Translate now", () => {
    setup({ kind: "garbled", reason: "This page hides its text with a special font." });
    expect(screen.getByText("Scrambled text: nothing was saved")).toBeInTheDocument();
    expect(screen.getByText("This page hides its text with a special font.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Translate now" })).not.toBeInTheDocument();
  });

  it("a finished batch says how many and why it stopped", () => {
    setup({ kind: "batch", progress: { done: 3, total: 10, stoppedReason: "noNextUrl", finished: true } });
    expect(screen.getByText("Grabbed 3 of 10 chapters")).toBeInTheDocument();
    expect(screen.getByText("There was no next-chapter link to follow.")).toBeInTheDocument();
  });
});
