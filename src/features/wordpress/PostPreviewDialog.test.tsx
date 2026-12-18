import userEvent from "@testing-library/user-event";
import { act, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import PostPreviewDialog from "./PostPreviewDialog";
import type { PostPlan } from "./post";
import { onWpFillResult, wpCreatePost, type FillResult } from "./wpApi";

vi.mock("@/lib/ipc", () => ({
  showView: vi.fn(),
  getSetting: vi.fn(),
  setSetting: vi.fn(),
  tabNew: vi.fn(),
}));
vi.mock("./wpApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./wpApi")>()),
  wpCreatePost: vi.fn(),
  onWpFillResult: vi.fn(),
}));

/** Captures the fill-result listener so a test can deliver a result. */
function captureResult() {
  const box: { send: (r: FillResult) => void; unlisten: ReturnType<typeof vi.fn<() => void>> } = {
    send: () => {},
    unlisten: vi.fn<() => void>(),
  };
  vi.mocked(onWpFillResult).mockImplementation(async (cb) => {
    box.send = cb;
    return box.unlisten;
  });
  return box;
}

const plan: PostPlan = {
  title: "Chapter 5: Five", slug: "tc-chapter-5", category: "TC", tags: ["a", "b"],
  chapterType: "Chapter", chapterNumber: 5, chapterPart: null, content: "Hello",
  notes: ["Set the novel's acronym to fill in the slug."],
};

function setup() {
  render(
    <MemoryRouter initialEntries={["/translate/1"]}>
      <Routes>
        <Route path="/translate/1" element={<PostPreviewDialog plan={plan} onCancel={() => {}} />} />
        <Route path="/browse" element={<p>Browse page</p>} />
      </Routes>
    </MemoryRouter>
  );
}

describe("PostPreviewDialog", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(ipc.getSetting).mockImplementation(async (_k, fallback) => fallback);
    vi.mocked(ipc.setSetting).mockResolvedValue(undefined);
    vi.mocked(ipc.showView).mockResolvedValue(undefined);
    vi.mocked(wpCreatePost).mockResolvedValue(undefined);
  });

  it("opens with built plan", () => {
    setup();
    expect(screen.getByLabelText("Title")).toHaveValue("Chapter 5: Five");
    expect(screen.getByLabelText("Slug")).toHaveValue("tc-chapter-5");
    expect(screen.getByLabelText(/^Tags/)).toHaveValue("a, b");
    expect(screen.getByText("Set the novel's acronym to fill in the slug.")).toBeInTheDocument();
    expect(screen.getByLabelText("Content preview")).toHaveTextContent("Hello");
  });

  it("a summary plan hides number and part and sends null", async () => {
    const summaryPlan: PostPlan = { ...plan, title: "Summary", slug: "tc-summary", chapterNumber: null };
    render(
      <MemoryRouter initialEntries={["/translate/1"]}>
        <Routes>
          <Route path="/translate/1" element={<PostPreviewDialog plan={summaryPlan} onCancel={() => {}} />} />
          <Route path="/browse" element={<p>Browse page</p>} />
        </Routes>
      </MemoryRouter>
    );
    expect(screen.queryByLabelText("Chapter number")).toBeNull();
    expect(screen.queryByLabelText("Chapter part")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    await waitFor(() => expect(wpCreatePost).toHaveBeenCalled());
    expect(vi.mocked(wpCreatePost).mock.calls[0][0]).toMatchObject({ chapterNumber: null, chapterPart: null });
  });

  it("edits are passed to wpCreatePost", async () => {
    vi.mocked(wpCreatePost).mockResolvedValue(undefined);
    vi.mocked(ipc.showView).mockResolvedValue(undefined);
    setup();
    const title = screen.getByLabelText("Title");
    await userEvent.clear(title);
    await userEvent.type(title, "New title");
    await userEvent.clear(screen.getByLabelText(/^Tags/));
    await userEvent.type(screen.getByLabelText(/^Tags/), "x, y");
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    await waitFor(() => expect(wpCreatePost).toHaveBeenCalled());
    expect(vi.mocked(wpCreatePost).mock.calls[0][0]).toMatchObject({ title: "New title", tags: ["x", "y"] });
  });

  it("Go switches to Browse", async () => {
    const order: string[] = [];
    vi.mocked(wpCreatePost).mockImplementation(async () => void order.push("create"));
    vi.mocked(ipc.showView).mockImplementation(async () => void order.push("show"));
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    expect(await screen.findByText("Browse page")).toBeInTheDocument();
    expect(order).toEqual(["create", "show"]);
    expect(ipc.showView).toHaveBeenCalledWith("browse");
  });

  it("shows an error and stays open when posting fails", async () => {
    vi.mocked(wpCreatePost).mockRejectedValue("No luck");
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No luck");
    expect(ipc.showView).not.toHaveBeenCalled();
  });

  it("offers the three choices, open by default", async () => {
    setup();
    expect(screen.getByRole("group", { name: "When I create the post" })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /Open it to check/ })).toBeChecked();
    expect(screen.getByRole("radio", { name: /Save a draft quietly/ })).not.toBeChecked();
    expect(screen.getByRole("radio", { name: /Save a draft and open it/ })).not.toBeChecked();
    expect(screen.getByText("Saves it as a draft on WordPress. No tab opens.")).toBeInTheDocument();
    expect(ipc.getSetting).toHaveBeenCalledWith("wpPostMode", "open");
  });

  it("remembers the saved choice and stores a new one", async () => {
    vi.mocked(ipc.getSetting).mockResolvedValue("draftOpen");
    setup();
    await waitFor(() => expect(screen.getByRole("radio", { name: /Save a draft and open it/ })).toBeChecked());
    await userEvent.click(screen.getByRole("radio", { name: /Save a draft quietly/ }));
    expect(ipc.setSetting).toHaveBeenCalledWith("wpPostMode", "draft");
  });

  it("ignores an unknown stored choice", async () => {
    vi.mocked(ipc.getSetting).mockResolvedValue("publish");
    setup();
    await waitFor(() => expect(ipc.getSetting).toHaveBeenCalled());
    expect(screen.getByRole("radio", { name: /Open it to check/ })).toBeChecked();
  });

  it("passes the mode in the plan", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    await waitFor(() => expect(wpCreatePost).toHaveBeenCalled());
    expect(vi.mocked(wpCreatePost).mock.calls[0][0]).toMatchObject({ mode: "open" });
  });

  it("draft: stays here, then says the draft was saved and can open it", async () => {
    const box = captureResult();
    vi.mocked(ipc.tabNew).mockResolvedValue({ id: 1, url: "", title: "", active: true, loaded: false });
    setup();
    await userEvent.click(screen.getByRole("radio", { name: /Save a draft quietly/ }));
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    await waitFor(() => expect(wpCreatePost).toHaveBeenCalled());
    expect(vi.mocked(wpCreatePost).mock.calls[0][0]).toMatchObject({ mode: "draft" });
    expect(await screen.findByText("Saving the draft to WordPress…")).toBeInTheDocument();
    expect(ipc.showView).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    const editUrl = "https://example.test/wp-admin/post.php?post=9&action=edit";
    act(() =>
      box.send({
        filled: ["Title"], missing: ["Tags not found: x"], loginNeeded: false,
        saved: true, postId: 9, editUrl, mode: "draft",
      })
    );
    const notice = await screen.findByRole("alert", { name: "Draft saved to WordPress" });
    expect(notice).toHaveTextContent("Couldn't fill: Tags not found: x.");
    expect(box.unlisten).toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Open draft" }));
    expect(ipc.tabNew).toHaveBeenCalledWith(editUrl, false);
    expect(await screen.findByText("Browse page")).toBeInTheDocument();
  });

  it("draft: says what failed", async () => {
    const box = captureResult();
    vi.mocked(ipc.getSetting).mockResolvedValue("draft");
    setup();
    await waitFor(() => expect(screen.getByRole("radio", { name: /Save a draft quietly/ })).toBeChecked());
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    await screen.findByText("Saving the draft to WordPress…");
    act(() =>
      box.send({
        filled: ["Title"], missing: ["Not saved: WordPress refused the save"], loginNeeded: false,
        saved: false, mode: "draft",
      })
    );
    const notice = await screen.findByRole("alert", { name: "Couldn't save the draft" });
    expect(notice).toHaveTextContent("WordPress refused the save.");
    expect(screen.queryByRole("button", { name: "Open draft" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Close" })).toBeEnabled();
  });

  it("draft: asks to log in and offers WordPress in a tab", async () => {
    const box = captureResult();
    vi.mocked(ipc.getSetting).mockResolvedValue("draft");
    vi.mocked(ipc.tabNew).mockResolvedValue({ id: 1, url: "", title: "", active: true, loaded: false });
    setup();
    await waitFor(() => expect(screen.getByRole("radio", { name: /Save a draft quietly/ })).toBeChecked());
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    await screen.findByText("Saving the draft to WordPress…");
    act(() =>
      box.send({
        filled: [], missing: [], loginNeeded: true, mode: "draft",
        loginUrl: "https://example.test/wp-admin/",
      })
    );
    expect(await screen.findByRole("alert", { name: "Log in to WordPress" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Open WordPress to log in" }));
    expect(ipc.tabNew).toHaveBeenCalledWith("https://example.test/wp-admin/", false);
  });

  it("draftOpen: goes to Browse once saved (the tab is opened for it)", async () => {
    const box = captureResult();
    vi.mocked(ipc.getSetting).mockResolvedValue("draftOpen");
    setup();
    await waitFor(() => expect(screen.getByRole("radio", { name: /Save a draft and open it/ })).toBeChecked());
    await userEvent.click(screen.getByRole("button", { name: "Create post" }));
    await screen.findByText("Saving the draft to WordPress…");
    act(() =>
      box.send({
        filled: ["Title"], missing: [], loginNeeded: false, saved: true, postId: 9,
        editUrl: "https://example.test/wp-admin/post.php?post=9&action=edit", mode: "draftOpen",
      })
    );
    expect(await screen.findByText("Browse page")).toBeInTheDocument();
    expect(ipc.showView).toHaveBeenCalledWith("browse");
    expect(ipc.tabNew).not.toHaveBeenCalled();
  });
});
