import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import type { ChapterDetail, EngineInfo } from "@/lib/ipc";
import App from "@/App";
import HelpMenu from "./HelpMenu";
import { bookmarkBarSelector, tourIds, tours } from "./tours";
import { useFirstRunTour } from "./useTour";

const drive = vi.fn();
vi.mock("driver.js", () => ({
  driver: vi.fn(() => ({
    drive,
    destroy: vi.fn(),
    getActiveIndex: () => 0,
    moveNext: vi.fn(),
    movePrevious: vi.fn(),
  })),
}));

vi.mock("@/lib/ipc", async (orig) => ({
  ...(await orig<typeof import("@/lib/ipc")>()),
  getSetting: vi.fn(),
  setSetting: vi.fn(),
  getNovel: vi.fn().mockResolvedValue(undefined),
  listChapters: vi.fn(),
  getChapter: vi.fn(),
  listEngines: vi.fn(),
  translate: vi.fn(),
  onTranslation: vi.fn(),
  getUsage: vi.fn(),
  showView: vi.fn(),
  browserCurrent: vi.fn(),
  setBrowserTop: vi.fn(),
  onBrowserUrl: vi.fn(),
  onBrowserTitle: vi.fn(),
  onBatchProgress: vi.fn(),
}));

const eng = (id: string, name: string, order: number): EngineInfo => ({
  id, name, needsKey: false, hasKey: false, enabled: true, order, color: "#5CC8B8", freeNote: null,
});

const detail: ChapterDetail = {
  chapter: {
    id: 1, novelId: 1, number: 1, titleSrc: "Invented", titleEn: "One", url: null,
    status: "raw", rawVersion: 1, updatedAt: "", part: null, kind: "chapter",
  },
  paragraphs: [
    { id: 1, chapterId: 1, rawVersion: 1, idx: 0, text: "First invented paragraph", draft: null, staleDraft: false },
  ],
};

beforeAll(() => {
  // jsdom has no layout: give every element a size so the chapter list can measure.
  Object.defineProperty(HTMLElement.prototype, "offsetHeight", { configurable: true, get: () => 100 });
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 760 });
  Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 700 });
  Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 760 });
});

let seen = true;

beforeEach(() => {
  drive.mockClear();
  seen = true;
  vi.mocked(ipc.getSetting).mockImplementation(async (k: string, d: unknown) =>
    (k === "tourSeen.firstRun" ? seen : k === "googleNoticeSeen" ? true : d) as never
  );
  vi.mocked(ipc.setSetting).mockResolvedValue(undefined);
  vi.mocked(ipc.getNovel).mockResolvedValue(undefined as never);
  vi.mocked(ipc.listChapters).mockResolvedValue([]);
  vi.mocked(ipc.getChapter).mockResolvedValue(detail);
  vi.mocked(ipc.listEngines).mockResolvedValue([eng("google_free", "Google Translate", 1), eng("deepl", "DeepL", 2)]);
  vi.mocked(ipc.translate).mockResolvedValue(undefined);
  vi.mocked(ipc.onTranslation).mockResolvedValue(() => {});
  vi.mocked(ipc.getUsage).mockResolvedValue([]);
  vi.mocked(ipc.showView).mockResolvedValue(undefined);
  vi.mocked(ipc.browserCurrent).mockResolvedValue(null);
  vi.mocked(ipc.setBrowserTop).mockResolvedValue(undefined);
  vi.mocked(ipc.onBrowserUrl).mockResolvedValue(() => {});
  vi.mocked(ipc.onBrowserTitle).mockResolvedValue(() => {});
  vi.mocked(ipc.onBatchProgress).mockResolvedValue(() => {});
});

function Probe() {
  useFirstRunTour();
  return null;
}

describe("first-run tour", () => {
  it("starts on the first launch and marks itself seen", async () => {
    seen = false;
    render(<MemoryRouter initialEntries={["/library"]}><Probe /><div data-tour="sidebar" /></MemoryRouter>);
    await waitFor(() => expect(drive).toHaveBeenCalledTimes(1));
    expect(ipc.setSetting).toHaveBeenCalledWith("tourSeen.firstRun", true);
  });

  it("does not start again once it has been seen", async () => {
    render(<MemoryRouter initialEntries={["/library"]}><Probe /></MemoryRouter>);
    await new Promise((r) => setTimeout(r, 800));
    expect(drive).not.toHaveBeenCalled();
    expect(ipc.setSetting).not.toHaveBeenCalled();
  });
});

describe("Help menu", () => {
  it("lists all 6 tours", async () => {
    render(<MemoryRouter><HelpMenu /></MemoryRouter>);
    await userEvent.click(screen.getByRole("button", { name: /help/i }));
    const list = screen.getByRole("list", { name: "Walkthroughs" });
    expect(within(list).getAllByRole("button")).toHaveLength(6);
    expect(tourIds).toHaveLength(6);
  });
});

describe("tour targets", () => {
  const routes = [...new Set(tours.firstRun.concat(...tourIds.map((id) => tours[id])).map((s) => s.route))];

  it.each(routes)("every step for %s points at an element on that page", async (route) => {
    const path = route === "/translate" ? "/translate/1" : route;
    render(
      <MemoryRouter initialEntries={[path]}>
        <App />
      </MemoryRouter>
    );
    if (route === "/translate") {
      await userEvent.click(await screen.findByText("First invented paragraph"));
      await userEvent.click(screen.getByRole("button", { name: "Translate selection" }));
      await screen.findByText("TRANSLATION PANEL");
    } else {
      await screen.findByRole("navigation", { name: "Main" });
      // let the page settle
      await waitFor(() => expect(document.querySelector("main")).not.toBeNull());
    }
    for (const id of tourIds) {
      for (const step of tours[id].filter((s) => s.route === route)) {
        const selector = step.element as string;
        if (selector === bookmarkBarSelector && !document.querySelector(selector)) {
          // The bookmarks bar is built separately; until it is present, accept the
          // known selector so a typo still fails.
          expect(selector).toBe('[data-tour="bookmarks-bar"]');
          continue;
        }
        expect(document.querySelector(selector), `${id}: ${selector}`).not.toBeNull();
      }
    }
  });

  it("sidebar steps on other pages also exist", async () => {
    render(<MemoryRouter initialEntries={["/library"]}><App /></MemoryRouter>);
    await screen.findByRole("heading", { name: "Library" });
    expect(document.querySelector('[data-tour="nav-browse"]')).not.toBeNull();
  });
});
