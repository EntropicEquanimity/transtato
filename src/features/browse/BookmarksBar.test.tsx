import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import BookmarksBar from "./BookmarksBar";

vi.mock("@/lib/ipc", () => ({
  openUrl: vi.fn(),
  getSetting: vi.fn(),
  setSetting: vi.fn(),
  addBookmark: vi.fn(),
  deleteBookmark: vi.fn(),
  renameBookmark: vi.fn(),
  moveBookmark: vi.fn(),
  makeFolderFromDrop: vi.fn(),
}));

const marks: ipc.Bookmark[] = [
  { id: 1, parentId: null, kind: "link", title: "Patreon", url: "https://www.patreon.com/", position: 0 },
  { id: 2, parentId: null, kind: "folder", title: "Raw sites", url: null, position: 1 },
  { id: 3, parentId: 2, kind: "link", title: "Qidian", url: "https://www.qidian.com/", position: 0 },
  { id: 4, parentId: 2, kind: "link", title: "Syosetu", url: "https://syosetu.com/", position: 1 },
];

function setup() {
  vi.mocked(ipc.getSetting).mockResolvedValue(false);
  vi.mocked(ipc.openUrl).mockResolvedValue();
  vi.mocked(ipc.addBookmark).mockResolvedValue(marks[0]);
  const onChanged = vi.fn();
  render(
    <BookmarksBar marks={marks} page={{ url: "https://example.test/a", title: "A page" }} onChanged={onChanged} />
  );
  return onChanged;
}

describe("BookmarksBar", () => {
  beforeEach(() => vi.clearAllMocks());

  it("shows the folder tip until a folder has been made", async () => {
    setup();
    expect(await screen.findByText(/drag a bookmark onto another/i)).toBeInTheDocument();
  });

  it("clicking a link opens it in the built-in browser", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Patreon" }));
    expect(ipc.openUrl).toHaveBeenCalledWith("https://www.patreon.com/");
  });

  it("the folder button opens a menu listing its children", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: /Raw sites/ }));
    const menu = screen.getByRole("menu", { name: "Raw sites" });
    expect(menu).toHaveTextContent("Qidian");
    expect(menu).toHaveTextContent("Syosetu");
    await userEvent.click(screen.getByRole("menuitem", { name: /Syosetu/ }));
    expect(ipc.openUrl).toHaveBeenCalledWith("https://syosetu.com/");
  });

  it("Ctrl+D bookmarks the open page", async () => {
    const onChanged = setup();
    await userEvent.keyboard("{Control>}d{/Control}");
    await waitFor(() => expect(ipc.addBookmark).toHaveBeenCalledWith("A page", "https://example.test/a", null));
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
  });

  it("right-click then Delete removes a bookmark", async () => {
    const onChanged = setup();
    await userEvent.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: "Patreon" }) });
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(ipc.deleteBookmark).toHaveBeenCalledWith(1);
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
  });
});
