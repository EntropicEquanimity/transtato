import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import BrowserToolbar from "./BrowserToolbar";

vi.mock("@/lib/ipc", () => ({
  openUrl: vi.fn(),
  browserNav: vi.fn(),
  getSetting: vi.fn(),
}));

let limit: number | undefined;

function setup(url = "https://example-novels.test/book/2041/chapter/13", extra = {}, engine?: string) {
  vi.mocked(ipc.openUrl).mockResolvedValue();
  vi.mocked(ipc.browserNav).mockResolvedValue();
  vi.mocked(ipc.getSetting).mockImplementation((async (k: string, d: unknown) => (k === "splitLimit" ? (limit ?? d) : (engine ?? d))) as never);
  const props = {
    url,
    grabbing: false,
    batch: null,
    onGrab: vi.fn(),
    onGrabNext: vi.fn(),
    onStop: vi.fn(),
    ...extra,
  };
  render(<BrowserToolbar {...props} />);
  return props;
}

describe("BrowserToolbar", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    limit = undefined;
  });

  it("Enter in the address bar opens the typed address", async () => {
    setup("");
    const input = screen.getByLabelText("Address");
    await userEvent.type(input, "www.qidian.com{Enter}");
    expect(ipc.openUrl).toHaveBeenCalledWith("https://www.qidian.com");
  });

  it("typed words are searched with the default engine", async () => {
    setup("");
    await userEvent.type(screen.getByLabelText("Address"), "reborn chapter 5{Enter}");
    expect(ipc.openUrl).toHaveBeenCalledWith("https://duckduckgo.com/?q=reborn%20chapter%205");
  });

  it("searches with the engine chosen in settings", async () => {
    setup("", {}, "baidu");
    await waitFor(() => expect(ipc.getSetting).toHaveBeenCalledWith("searchEngine", "duckduckgo"));
    await userEvent.type(screen.getByLabelText("Address"), "重生{Enter}");
    expect(ipc.openUrl).toHaveBeenCalledWith("https://www.baidu.com/s?wd=%E9%87%8D%E7%94%9F");
  });

  it("typing without Enter does not navigate", async () => {
    setup("");
    await userEvent.type(screen.getByLabelText("Address"), "www.qidian.com");
    expect(ipc.openUrl).not.toHaveBeenCalled();
  });

  it("shows a padlock for https pages only", () => {
    setup("https://example-novels.test/a");
    expect(screen.getByRole("img", { name: "Secure page" })).toBeInTheDocument();
  });

  it("shows no padlock for http pages", () => {
    setup("http://example-novels.test/a");
    expect(screen.queryByRole("img", { name: "Secure page" })).not.toBeInTheDocument();
  });

  it("back, forward and reload drive the browser", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    await userEvent.click(screen.getByRole("button", { name: "Forward" }));
    await userEvent.click(screen.getByRole("button", { name: "Reload" }));
    expect(vi.mocked(ipc.browserNav).mock.calls).toEqual([["back"], ["forward"], ["reload"]]);
  });

  it("has a bookmark star placeholder", () => {
    setup();
    expect(document.querySelector("[data-bookmark-star]")).not.toBeNull();
  });

  it("Grab next… offers 5, 10 and 20", async () => {
    const props = setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab next…" }));
    const items = screen.getAllByRole("menuitem").map((b) => b.textContent);
    expect(items).toEqual(["5 chapters", "10 chapters", "20 chapters"]);
    await userEvent.click(screen.getByRole("menuitem", { name: "10 chapters" }));
    expect(props.onGrabNext).toHaveBeenCalledWith(10, true);
  });

  it("Grab next… has a split checkbox, on by default, passed to onGrabNext", async () => {
    const props = setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab next…" }));
    const box = await screen.findByRole("checkbox", { name: "Split long chapters into parts" });
    expect(box).toBeChecked();
    await userEvent.click(box);
    await userEvent.click(screen.getByRole("menuitem", { name: "5 chapters" }));
    expect(props.onGrabNext).toHaveBeenCalledWith(5, false);
  });

  it("hides the split checkbox when the split limit is 0", async () => {
    limit = 0;
    const props = setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab next…" }));
    await waitFor(() =>
      expect(screen.queryByRole("checkbox", { name: "Split long chapters into parts" })).not.toBeInTheDocument(),
    );
    await userEvent.click(screen.getByRole("menuitem", { name: "5 chapters" }));
    expect(props.onGrabNext).toHaveBeenCalledWith(5, false);
  });

  it("warns to stay on the page while a batch runs, and not otherwise", () => {
    setup(undefined, { batch: { done: 1, total: 5, finished: false } });
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Stay on this page until grabbing finishes — leaving it stops grabbing.",
    );
  });

  it("shows no stay-on-page notice when idle", () => {
    setup();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows Stop with progress while a batch runs", async () => {
    const props = setup(undefined, { batch: { done: 2, total: 5, finished: false } });
    await userEvent.click(screen.getByRole("button", { name: "Stop · 2 of 5" }));
    expect(props.onStop).toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Grab" })).toBeDisabled();
  });

  it("Grab asks what the page is, then calls onGrab with the answer", async () => {
    const props = setup();
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    expect(props.onGrab).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("menuitem", { name: "Chapter" }));
    expect(props.onGrab).toHaveBeenLastCalledWith("chapter");
    await userEvent.click(screen.getByRole("button", { name: "Grab" }));
    await userEvent.click(screen.getByRole("menuitem", { name: "Summary" }));
    expect(props.onGrab).toHaveBeenLastCalledWith("summary");
  });
});
