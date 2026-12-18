import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import type { GrabDone, ToastAction } from "@/lib/ipc";
import BrowsePage from "./BrowsePage";

vi.mock("@/lib/ipc", async (orig) => ({
  ...(await orig<typeof import("@/lib/ipc")>()),
  browserCurrent: vi.fn(),
  grab: vi.fn(),
  listBookmarks: vi.fn(),
  onBatchProgress: vi.fn(),
  saveGrab: vi.fn(),
  saveGrabSummary: vi.fn(),
  stopGrab: vi.fn(),
  onBrowserTitle: vi.fn(),
  onBrowserUrl: vi.fn(),
  onTabsChanged: vi.fn(),
  onToastAction: vi.fn(),
  setBrowserTop: vi.fn(),
  showView: vi.fn(),
  tabList: vi.fn(),
  toastShow: vi.fn(),
  toastHide: vi.fn(),
}));

// The page's own chrome isn't under test here: a Grab button stands in for the toolbar.
vi.mock("./TabStrip", () => ({ default: () => null }));
vi.mock("./BookmarksBar", () => ({ default: () => null }));
vi.mock("./BrowserToolbar", () => ({
  default: ({ onGrab }: { onGrab: (kind: "chapter" | "summary") => void }) => (
    <>
      <button type="button" onClick={() => onGrab("chapter")}>
        Grab
      </button>
      <button type="button" onClick={() => onGrab("summary")}>
        Grab summary
      </button>
    </>
  ),
}));

function Where() {
  return <div data-testid="where">{useLocation().pathname}</div>;
}

const done: GrabDone = {
  result: { url: "https://example-novels.test/1", title: "One", paragraphs: ["a", "b", "c"] },
  verdict: { kind: "ok" },
  chapter: { id: 77, number: 13 },
  novelTitle: "Invented Novel",
} as unknown as GrabDone;

let fireAction: (a: ToastAction) => void = () => {};

function setup() {
  return render(
    <MemoryRouter initialEntries={["/browse"]}>
      <Routes>
        <Route path="/browse" element={<BrowsePage />} />
        <Route path="/translate/:id" element={<Where />} />
      </Routes>
    </MemoryRouter>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  document.documentElement.dataset.theme = "green";
  vi.mocked(ipc.browserCurrent).mockResolvedValue(null);
  vi.mocked(ipc.listBookmarks).mockResolvedValue([]);
  vi.mocked(ipc.tabList).mockResolvedValue([]);
  vi.mocked(ipc.showView).mockResolvedValue(undefined);
  vi.mocked(ipc.setBrowserTop).mockResolvedValue(undefined);
  vi.mocked(ipc.toastShow).mockResolvedValue(undefined);
  vi.mocked(ipc.toastHide).mockResolvedValue(undefined);
  vi.mocked(ipc.grab).mockResolvedValue(done);
  for (const f of [ipc.onBatchProgress, ipc.onBrowserTitle, ipc.onBrowserUrl, ipc.onTabsChanged]) {
    vi.mocked(f).mockResolvedValue(() => {});
  }
  vi.mocked(ipc.onToastAction).mockImplementation(async (cb) => {
    fireAction = cb;
    return () => {};
  });
});

const savedToast = {
  kind: "saved",
  chapterId: 77,
  chapterNumber: 13,
  paragraphs: 3,
  novelTitle: "Invented Novel",
};

const longDone = {
  ...done,
  chapter: null,
  novelId: 5,
  charCount: 12345,
  splitParts: 3,
} as unknown as GrabDone;

describe("BrowsePage split question", () => {
  beforeEach(() => {
    vi.mocked(ipc.grab).mockResolvedValue(longDone);
    vi.mocked(ipc.saveGrab).mockResolvedValue({ id: 78, number: 14 } as never);
  });

  it("asks before saving a long chapter, and hides the page view meanwhile", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    expect(await screen.findByText(/This chapter is long \(12,345 characters\)\. Split it into 3 parts\?/)).toBeInTheDocument();
    expect(ipc.saveGrab).not.toHaveBeenCalled();
    await waitFor(() => expect(ipc.showView).toHaveBeenLastCalledWith("app"));
  });

  it("Split into 3 parts saves with split true", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await userEvent.click(await screen.findByRole("button", { name: "Split into 3 parts" }));
    await waitFor(() =>
      expect(ipc.saveGrab).toHaveBeenCalledWith(5, longDone.result, null, true),
    );
    await waitFor(() => expect(ipc.showView).toHaveBeenLastCalledWith("browse"));
  });

  it("Keep as one chapter saves with split false", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await userEvent.click(await screen.findByRole("button", { name: "Keep as one chapter" }));
    await waitFor(() =>
      expect(ipc.saveGrab).toHaveBeenCalledWith(5, longDone.result, null, false),
    );
  });

  it("Cancel saves nothing", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(ipc.saveGrab).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});

describe("BrowsePage leaving during a batch", () => {
  it("stops the batch when the page unmounts while it runs", async () => {
    let progress: (p: ipc.BatchProgress) => void = () => {};
    vi.mocked(ipc.onBatchProgress).mockImplementation(async (cb) => {
      progress = cb;
      return () => {};
    });
    vi.mocked(ipc.stopGrab).mockResolvedValue(undefined);
    const view = setup();
    await waitFor(() => expect(ipc.onBatchProgress).toHaveBeenCalled());
    act(() => progress({ done: 1, total: 5, finished: false }));
    view.unmount();
    expect(ipc.stopGrab).toHaveBeenCalled();
  });

  it("does not call stop when nothing is running", async () => {
    const view = setup();
    await waitFor(() => expect(ipc.onBatchProgress).toHaveBeenCalled());
    view.unmount();
    expect(ipc.stopGrab).not.toHaveBeenCalled();
  });
});

describe("BrowsePage pop-up", () => {
  it("sends a grab's pop-up to the pop-up view with the theme, and never shrinks the page", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await waitFor(() =>
      expect(ipc.toastShow).toHaveBeenCalledWith({ toast: savedToast, theme: "green", accent: {} }),
    );
    for (const call of vi.mocked(ipc.setBrowserTop).mock.calls) expect(call).toHaveLength(2);
    // The card itself is no longer drawn in the main webview.
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("a close from the pop-up view hides it", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await waitFor(() => expect(ipc.toastShow).toHaveBeenCalled());
    vi.mocked(ipc.toastHide).mockClear();
    act(() => fireAction({ kind: "close" }));
    await waitFor(() => expect(ipc.toastHide).toHaveBeenCalled());
  });

  it("Translate now in the pop-up view opens the chapter and hides the pop-up", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await waitFor(() => expect(ipc.toastShow).toHaveBeenCalled());
    vi.mocked(ipc.toastHide).mockClear();
    act(() => fireAction({ kind: "translate", chapterId: 77 }));
    expect(screen.getByTestId("where")).toHaveTextContent("/translate/77");
    await waitFor(() => expect(ipc.toastHide).toHaveBeenCalled());
  });

  it("pop-up commands run in order, so a hide can't overtake the next show", async () => {
    const order: string[] = [];
    let releaseHide: () => void = () => {};
    vi.mocked(ipc.toastHide).mockImplementation(
      () =>
        new Promise<void>((r) => {
          order.push("hide");
          releaseHide = r;
        }),
    );
    vi.mocked(ipc.toastShow).mockImplementation(async () => {
      order.push("show");
    });
    setup();
    await waitFor(() => expect(order).toEqual(["hide"])); // the initial "no pop-up"
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await new Promise((r) => setTimeout(r, 10));
    expect(order).toEqual(["hide"]);
    releaseHide();
    await waitFor(() => expect(order[order.length - 1]).toBe("show"));
  });
});

describe("BrowsePage summary grab", () => {
  const summaryDone = { ...done, chapter: null, novelId: 5, splitParts: null } as unknown as GrabDone;

  it("saves a known novel's page as its summary, never as a chapter", async () => {
    vi.mocked(ipc.grab).mockResolvedValue(summaryDone);
    vi.mocked(ipc.saveGrabSummary).mockResolvedValue({ id: 90, number: 0 } as never);
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab summary" }));
    await waitFor(() => expect(ipc.saveGrabSummary).toHaveBeenCalledWith(5, summaryDone.result, null));
    expect(ipc.grab).toHaveBeenCalledWith(true);
    expect(ipc.saveGrab).not.toHaveBeenCalled();
    await waitFor(() =>
      expect(ipc.toastShow).toHaveBeenLastCalledWith(
        expect.objectContaining({ toast: expect.objectContaining({ kind: "saved", summary: true, chapterId: 90 }) }),
      ),
    );
  });
});
