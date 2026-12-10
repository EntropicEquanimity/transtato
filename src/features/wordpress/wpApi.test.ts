import { fillNotice, onWpFillResult } from "./wpApi";

const listen = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({ listen: (...a: unknown[]) => listen(...a) }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), isTauri: () => true }));

describe("wpApi", () => {
  it("onWpFillResult listens to wp-fill-result and passes the payload", async () => {
    listen.mockImplementation(async (_e: string, cb: (ev: { payload: unknown }) => void) => {
      cb({ payload: { filled: ["Title"], missing: [], loginNeeded: false } });
      return () => {};
    });
    const got = vi.fn();
    await onWpFillResult(got);
    expect(listen.mock.calls[0][0]).toBe("wp-fill-result");
    expect(got).toHaveBeenCalledWith({ filled: ["Title"], missing: [], loginNeeded: false });
  });

  it("notice lists filled and missing", () => {
    const n = fillNotice({ filled: ["Title", "Slug"], missing: ["Tags not found: x"], loginNeeded: false });
    expect(n.detail).toBe("Filled in: Title, Slug. Couldn't fill: Tags not found: x.");
    expect(n.ok).toBe(false);
    expect(fillNotice({ filled: ["Title"], missing: [], loginNeeded: false }).ok).toBe(true);
  });

  it("notice asks to log in", () => {
    const n = fillNotice({ filled: [], missing: ["Title"], loginNeeded: true });
    expect(n.detail).toBe("Log in to WordPress in this tab, then press Create new post again.");
  });

  it("notice when nothing filled", () => {
    expect(fillNotice({ filled: [], missing: ["Title (x)"], loginNeeded: false }).heading).toBe(
      "Couldn't fill the post"
    );
  });
});
