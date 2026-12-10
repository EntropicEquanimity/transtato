import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as ipc from "@/lib/ipc";
import type { UpdateInfo } from "@/lib/ipc";
import UpdateBanner from "@/components/UpdateBanner";
import UpdatesTab from "./UpdatesTab";

let readyCb: ((u: UpdateInfo) => void) | null = null;

vi.mock("@/lib/ipc", () => ({
  getSetting: vi.fn(async (_k: string, d: unknown) => d),
  setSetting: vi.fn(async () => undefined),
  checkUpdate: vi.fn(),
  installUpdate: vi.fn(async () => undefined),
  goBack: vi.fn(async () => "0.1.0"),
  onUpdateReady: vi.fn(async (cb: (u: UpdateInfo) => void) => {
    readyCb = cb;
    return () => {};
  }),
}));

describe("UpdateBanner", () => {
  it("shows the plain-language text and installs", async () => {
    render(<UpdateBanner />);
    expect(screen.queryByRole("status")).toBeNull();
    await waitFor(() => expect(readyCb).not.toBeNull());
    act(() => readyCb!({ version: "0.2.0", current: "0.1.0", notes: "" }));
    expect(screen.getByRole("status").textContent).toContain("Update ready: Transtato 0.2.0 (you have 0.1.0)");
    await userEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(ipc.installUpdate).toHaveBeenCalled();
  });

  it("can be dismissed", async () => {
    render(<UpdateBanner />);
    await waitFor(() => expect(readyCb).not.toBeNull());
    act(() => readyCb!({ version: "0.2.0", current: "0.1.0", notes: "" }));
    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("status")).toBeNull();
  });
});

describe("UpdatesTab", () => {
  it("Check now shows version, notes and Install", async () => {
    vi.mocked(ipc.checkUpdate).mockResolvedValue({ version: "0.2.0", current: "0.1.0", notes: "Fixes the grab button" });
    render(<UpdatesTab />);
    await userEvent.click(screen.getByRole("button", { name: "Check now" }));
    expect(ipc.checkUpdate).toHaveBeenCalledWith(true);
    expect(await screen.findByText(/Transtato 0\.2\.0 is available/)).toBeTruthy();
    expect(screen.getByText("Fixes the grab button")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(ipc.installUpdate).toHaveBeenCalled();
  });

  it("says when you are up to date", async () => {
    vi.mocked(ipc.checkUpdate).mockResolvedValue(null);
    render(<UpdatesTab />);
    await userEvent.click(screen.getByRole("button", { name: "Check now" }));
    expect(await screen.findByText("You're up to date.")).toBeTruthy();
  });

  it("Go back asks first", async () => {
    const confirm = vi.spyOn(window, "confirm").mockReturnValueOnce(false).mockReturnValueOnce(true);
    render(<UpdatesTab />);
    const btn = screen.getByRole("button", { name: /Go back/ });
    await userEvent.click(btn);
    expect(ipc.goBack).not.toHaveBeenCalled();
    await userEvent.click(btn);
    expect(ipc.goBack).toHaveBeenCalled();
    confirm.mockRestore();
  });
});
