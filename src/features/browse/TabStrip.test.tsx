import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import TabStrip from "./TabStrip";

let shortcut: ((a: ipc.TabShortcut) => void) | undefined;
let dndProps: { onDragEnd?: (e: unknown) => void } = {};
vi.mock("@dnd-kit/core", async (orig) => {
  const actual = await orig<typeof import("@dnd-kit/core")>();
  return {
    ...actual,
    DndContext: (props: { children: React.ReactNode; onDragEnd?: (e: unknown) => void }) => {
      dndProps = props;
      return <>{props.children}</>;
    },
  };
});

vi.mock("@/lib/ipc", () => ({
  tabNew: vi.fn(),
  tabClose: vi.fn(),
  tabActivate: vi.fn(),
  tabMove: vi.fn(),
  tabReopenClosed: vi.fn(),
  onTabShortcut: vi.fn(),
}));

const tab = (id: number, active = false, title = `Page ${id}`): ipc.TabInfo => ({
  id,
  url: `https://site${id}.test/`,
  title,
  active,
  loaded: true,
});
const tabs = [tab(1, true), tab(2), tab(3)];

describe("TabStrip", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(ipc.tabNew).mockResolvedValue(tab(9));
    vi.mocked(ipc.tabClose).mockResolvedValue([]);
    vi.mocked(ipc.tabActivate).mockResolvedValue();
    vi.mocked(ipc.tabMove).mockResolvedValue([]);
    vi.mocked(ipc.tabReopenClosed).mockResolvedValue(null);
    vi.mocked(ipc.onTabShortcut).mockImplementation(async (cb) => {
      shortcut = cb;
      return () => {};
    });
  });

  it("shows titles, or the host while loading", () => {
    render(<TabStrip tabs={[tab(1, true), tab(2, false, "")]} />);
    expect(screen.getByText("Page 1")).toBeInTheDocument();
    expect(screen.getByText("site2.test")).toBeInTheDocument();
  });

  it("plus opens a new tab", async () => {
    render(<TabStrip tabs={tabs} />);
    await userEvent.click(screen.getByRole("button", { name: /new tab/i }));
    expect(ipc.tabNew).toHaveBeenCalledWith(null, false);
  });

  it("clicking a tab activates it", async () => {
    render(<TabStrip tabs={tabs} />);
    await userEvent.click(screen.getByText("Page 2"));
    expect(ipc.tabActivate).toHaveBeenCalledWith(2);
  });

  it("the x button closes a tab", async () => {
    render(<TabStrip tabs={tabs} />);
    await userEvent.click(screen.getByRole("button", { name: "Close Page 3" }));
    expect(ipc.tabClose).toHaveBeenCalledWith(3);
  });

  it("middle-click closes a tab", () => {
    render(<TabStrip tabs={tabs} />);
    fireEvent(screen.getByText("Page 2"), new MouseEvent("auxclick", { bubbles: true, button: 1 }));
    expect(ipc.tabClose).toHaveBeenCalledWith(2);
  });

  it("Ctrl+T, Ctrl+W, Ctrl+Tab and Ctrl+Shift+T call the right commands", async () => {
    render(<TabStrip tabs={tabs} />);
    await userEvent.keyboard("{Control>}t{/Control}");
    expect(ipc.tabNew).toHaveBeenCalledWith(null, false);
    await userEvent.keyboard("{Control>}w{/Control}");
    expect(ipc.tabClose).toHaveBeenCalledWith(1);
    await userEvent.keyboard("{Control>}{Tab}{/Control}");
    expect(ipc.tabActivate).toHaveBeenLastCalledWith(2);
    await userEvent.keyboard("{Control>}{Shift>}{Tab}{/Shift}{/Control}");
    expect(ipc.tabActivate).toHaveBeenLastCalledWith(3); // wraps to the last
    await userEvent.keyboard("{Control>}{Shift>}T{/Shift}{/Control}");
    expect(ipc.tabReopenClosed).toHaveBeenCalled();
  });

  it("drag reorders", () => {
    render(<TabStrip tabs={tabs} />);
    dndProps.onDragEnd?.({ active: { id: 1 }, over: { id: 3 } });
    expect(ipc.tabMove).toHaveBeenCalledWith(1, 2);
  });

  it("runs the native tab-shortcut events like the keyboard shortcuts", async () => {
    render(<TabStrip tabs={tabs} />);
    await waitFor(() => expect(shortcut).toBeDefined());
    shortcut!("new");
    expect(ipc.tabNew).toHaveBeenCalledWith(null, false);
    shortcut!("close");
    expect(ipc.tabClose).toHaveBeenCalledWith(1);
    shortcut!("next");
    expect(ipc.tabActivate).toHaveBeenCalledWith(2);
    shortcut!("prev");
    expect(ipc.tabActivate).toHaveBeenCalledWith(3);
    shortcut!("reopen");
    expect(ipc.tabReopenClosed).toHaveBeenCalled();
  });

  it("puts the new-tab button right after the last tab", () => {
    render(<TabStrip tabs={tabs} />);
    const plus = screen.getByRole("button", { name: "New tab" });
    const list = screen.getByRole("tablist");
    expect(list.nextElementSibling).toBe(plus);
  });
});
