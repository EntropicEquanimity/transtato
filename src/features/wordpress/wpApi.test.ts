import { fillNotice, onWpFillResult } from "./wpApi";

const listen = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({ listen: (...a: unknown[]) => listen(...a) }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};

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

  it("notice for a saved draft offers to open it", () => {
    const n = fillNotice({
      filled: ["Title"], missing: [], loginNeeded: false, saved: true, postId: 3,
      editUrl: "https://e.test/wp-admin/post.php?post=3&action=edit", mode: "draft",
    });
    expect(n).toEqual({
      ok: true,
      heading: "Draft saved to WordPress",
      detail: "Everything was filled in.",
      action: { label: "Open draft", url: "https://e.test/wp-admin/post.php?post=3&action=edit" },
    });
    const partial = fillNotice({
      filled: ["Title"], missing: ["Category \"X\" (not found)"], loginNeeded: false, saved: true, mode: "draftOpen",
    });
    expect(partial.ok).toBe(false);
    expect(partial.detail).toBe('Couldn\'t fill: Category "X" (not found).');
    expect(partial.action).toBeUndefined();
  });

  it("notice for a draft that didn't save says why", () => {
    const n = fillNotice({
      filled: ["Title"], missing: ["Tags not found: x", "Not saved: WordPress refused the save"],
      loginNeeded: false, saved: false, mode: "draft",
    });
    expect(n.heading).toBe("Couldn't save the draft");
    expect(n.detail).toBe("WordPress refused the save. Couldn't fill: Tags not found: x.");
    expect(n.ok).toBe(false);
    expect(fillNotice({ filled: [], missing: [], loginNeeded: false, mode: "draft" }).detail).toBe(
      "WordPress didn't save it."
    );
  });

  it("notice for a background run that needs a login", () => {
    const n = fillNotice({
      filled: [], missing: [], loginNeeded: true, mode: "draftOpen", loginUrl: "https://e.test/wp-admin/",
    });
    expect(n.heading).toBe("Log in to WordPress");
    expect(n.action).toEqual({ label: "Open WordPress to log in", url: "https://e.test/wp-admin/" });
  });

  it("open-mode notices have no button", () => {
    expect(fillNotice({ filled: ["Title"], missing: [], loginNeeded: false, mode: "open" }).action).toBeUndefined();
  });
});
