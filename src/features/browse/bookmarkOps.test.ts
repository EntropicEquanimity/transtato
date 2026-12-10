import { dropResult, buildTree, findByUrl } from "./bookmarkOps";
import type { Bookmark } from "@/lib/ipc";

const mk = (id: number, kind: "link" | "folder", parentId: number | null = null, position = id): Bookmark => ({
  id, kind, parentId, position, title: `T${id}`, url: kind === "link" ? `https://x.test/${id}` : null,
});

describe("dropResult", () => {
  it("link onto folder goes inside", () => expect(dropResult(mk(1, "folder"), mk(2, "link"))).toBe("intoFolder"));
  it("link onto link makes a folder", () => expect(dropResult(mk(1, "link"), mk(2, "link"))).toBe("makeFolder"));
  it("folder onto anything reorders", () => {
    expect(dropResult(mk(1, "link"), mk(2, "folder"))).toBe("reorder");
    expect(dropResult(mk(1, "folder"), mk(2, "folder"))).toBe("reorder");
  });
});

describe("tree helpers", () => {
  it("nests children and sorts by position", () => {
    const tree = buildTree([mk(3, "link", 1, 1), mk(1, "folder", null, 1), mk(2, "link", null, 0), mk(4, "link", 1, 0)]);
    expect(tree.map((t) => t.id)).toEqual([2, 1]);
    expect(tree[1].children.map((c) => c.id)).toEqual([4, 3]);
  });
  it("finds a bookmark by url ignoring a trailing slash", () => {
    expect(findByUrl([mk(2, "link")], "https://x.test/2/")?.id).toBe(2);
  });
});
