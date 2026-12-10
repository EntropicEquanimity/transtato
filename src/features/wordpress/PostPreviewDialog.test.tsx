import userEvent from "@testing-library/user-event";
import { render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import * as ipc from "@/lib/ipc";
import PostPreviewDialog from "./PostPreviewDialog";
import type { PostPlan } from "./post";
import { wpCreatePost } from "./wpApi";

vi.mock("@/lib/ipc", () => ({ showView: vi.fn() }));
vi.mock("./wpApi", () => ({ wpCreatePost: vi.fn() }));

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
  beforeEach(() => vi.clearAllMocks());

  it("opens with built plan", () => {
    setup();
    expect(screen.getByLabelText("Title")).toHaveValue("Chapter 5: Five");
    expect(screen.getByLabelText("Slug")).toHaveValue("tc-chapter-5");
    expect(screen.getByLabelText(/^Tags/)).toHaveValue("a, b");
    expect(screen.getByText("Set the novel's acronym to fill in the slug.")).toBeInTheDocument();
    expect(screen.getByLabelText("Content preview")).toHaveTextContent("Hello");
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
});
