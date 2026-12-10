import { dropResult, buildTree, findByUrl, planDrop } from "./bookmarkOps";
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

describe("planDrop", () => {
  // bar: 1 link, 2 folder, 5 link; folder 2 holds 3, 4
  const tree = [
    mk(1, "link", null, 0), mk(2, "folder", null, 1), mk(5, "link", null, 2),
    mk(3, "link", 2, 0), mk(4, "link", 2, 1),
  ];
  it("drag out of folder to bar", () =>
    expect(planDrop(tree, 3, { kind: "bar", index: 1 })).toEqual({ parentId: null, position: 1 }));
  it("drag onto folder puts it last", () =>
    expect(planDrop(tree, 1, { kind: "folder", folderId: 2 })).toEqual({ parentId: 2, position: 2 }));
  it("reorder within folder", () =>
    expect(planDrop(tree, 3, { kind: "inFolder", folderId: 2, index: 2 })).toEqual({ parentId: 2, position: 1 }));
  it("reorder on the bar moves later items back", () =>
    expect(planDrop(tree, 1, { kind: "bar", index: 3 })).toEqual({ parentId: null, position: 2 }));
  it("folder into itself or its descendant is invalid", () => {
    expect(planDrop(tree, 2, { kind: "folder", folderId: 2 })).toBeNull();
    expect(planDrop(tree, 2, { kind: "inFolder", folderId: 2, index: 0 })).toBeNull();
  });
  it("same place is invalid", () => {
    expect(planDrop(tree, 3, { kind: "inFolder", folderId: 2, index: 0 })).toBeNull();
    expect(planDrop(tree, 3, { kind: "inFolder", folderId: 2, index: 1 })).toBeNull();
    expect(planDrop(tree, 4, { kind: "folder", folderId: 2 })).toBeNull();
    expect(planDrop(tree, 1, { kind: "bar", index: 1 })).toBeNull();
  });
});
