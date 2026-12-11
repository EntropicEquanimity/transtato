import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import type { ToastPayload } from "@/lib/ipc";
import type { ToastState } from "./GrabToast";
import ToastView from "./ToastView";

vi.mock("@/lib/ipc", () => ({
  toastCurrent: vi.fn(),
  onToastState: vi.fn(),
  toastResize: vi.fn(),
  toastAction: vi.fn(),
}));

const saved: ToastState = {
  kind: "saved",
  chapterId: 77,
  chapterNumber: 13,
  paragraphs: 4,
  novelTitle: null,
};

let push: (p: ToastPayload<ToastState> | null) => void = () => {};

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.toastCurrent).mockResolvedValue({ toast: saved, theme: "light" });
  vi.mocked(ipc.onToastState).mockImplementation(async (cb) => {
    push = cb as typeof push;
    return () => {};
  });
  vi.mocked(ipc.toastResize).mockResolvedValue(undefined);
  vi.mocked(ipc.toastAction).mockResolvedValue(undefined);
});

describe("ToastView", () => {
  it("shows the current pop-up with its theme on a transparent page", async () => {
    render(<ToastView />);
    expect(await screen.findByText("Chapter 13 grabbed", {}, { timeout: 5000 })).toBeInTheDocument();
    // The theme and background are set in effects; wait for them under a busy test run.
    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("light");
      expect(document.body.style.background).toBe("transparent");
    });
  });

  it("reports the card's size", async () => {
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockReturnValue({ width: 360, height: 129.4 } as DOMRect);
    render(<ToastView />);
    await waitFor(() => expect(ipc.toastResize).toHaveBeenCalledWith(360, 130));
    rect.mockRestore();
  });

  it("sends button presses back to the Browse page", async () => {
    render(<ToastView />);
    await userEvent.click(await screen.findByRole("button", { name: "Translate now" }));
    expect(ipc.toastAction).toHaveBeenCalledWith({ kind: "translate", chapterId: 77 });
    await userEvent.click(screen.getByRole("button", { name: "Keep browsing" }));
    expect(ipc.toastAction).toHaveBeenLastCalledWith({ kind: "close" });
    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(ipc.toastAction).toHaveBeenLastCalledWith({ kind: "close" });
  });

  it("follows updates and empties when the pop-up is hidden", async () => {
    render(<ToastView />);
    await screen.findByText("Chapter 13 grabbed");
    act(() => push({ toast: { kind: "error", message: "Nope." }, theme: "dark" }));
    expect(screen.getByText("Couldn't grab this page")).toBeInTheDocument();
    act(() => push(null));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("asks to close after 5 seconds, as the pop-up always has", async () => {
    vi.useFakeTimers();
    try {
      render(<ToastView />);
      await act(async () => {}); // let toastCurrent resolve
      expect(screen.getByRole("status")).toBeInTheDocument();
      act(() => vi.advanceTimersByTime(5000));
      expect(ipc.toastAction).toHaveBeenCalledWith({ kind: "close" });
    } finally {
      vi.useRealTimers();
    }
  });
});
