import {
  addBookmark,
  deleteBookmark,
  makeFolderFromDrop,
  moveBookmark,
  type Bookmark,
} from "@/lib/ipc";

export type DropResult = "intoFolder" | "makeFolder" | "reorder";

/** What dropping `dragged` onto `over` should do. */
export function dropResult(over: Bookmark, dragged: Bookmark): DropResult {
  if (over.id === dragged.id) return "reorder";
  if (dragged.kind === "link" && over.kind === "folder") return "intoFolder";
  if (dragged.kind === "link" && over.kind === "link") return "makeFolder";
  return "reorder";
}

export interface BookmarkNode extends Bookmark {
  children: Bookmark[];
}

/** Top-level bookmarks in order, each folder carrying its children. */
export function buildTree(marks: Bookmark[]): BookmarkNode[] {
  const byPos = (a: Bookmark, b: Bookmark) => a.position - b.position || a.id - b.id;
  return marks
    .filter((m) => m.parentId === null)
    .sort(byPos)
    .map((m) => ({
      ...m,
      children: marks.filter((c) => c.parentId === m.id).sort(byPos),
    }));
}

const norm = (u: string) => u.trim().replace(/\/+$/, "").toLowerCase();

export function findByUrl(marks: Bookmark[], url: string): Bookmark | undefined {
  if (!url) return undefined;
  return marks.find((m) => m.kind === "link" && m.url && norm(m.url) === norm(url));
}

export function pageTitle(page: { url: string; title: string }): string {
  if (page.title.trim()) return page.title.trim();
  try {
    return new URL(page.url).hostname.replace(/^www\./, "");
  } catch {
    return page.url;
  }
}

/** Adds the page as a bookmark unless it's already there; returns whether one was added. */
export async function addPage(
  marks: Bookmark[],
  page: { url: string; title: string }
): Promise<boolean> {
  if (!page.url || findByUrl(marks, page.url)) return false;
  await addBookmark(pageTitle(page), page.url, null);
  return true;
}

/** The ★ button: removes the page's bookmark if it has one, otherwise adds it. */
export async function togglePage(
  marks: Bookmark[],
  page: { url: string; title: string }
): Promise<void> {
  const existing = findByUrl(marks, page.url);
  if (existing) await deleteBookmark(existing.id);
  else await addPage(marks, page);
}

/** Carries out a drag-and-drop; returns true when it made a new folder. */
export async function applyDrop(
  top: BookmarkNode[],
  over: Bookmark,
  dragged: Bookmark
): Promise<boolean> {
  const kind = dropResult(over, dragged);
  if (kind === "intoFolder") {
    const folder = top.find((t) => t.id === over.id);
    await moveBookmark(dragged.id, over.id, folder?.children.length ?? 0);
    return false;
  }
  if (kind === "makeFolder") {
    await makeFolderFromDrop(dragged.id, over.id);
    return true;
  }
  const idx = top.findIndex((t) => t.id === over.id);
  if (idx >= 0 && dragged.id !== over.id) await moveBookmark(dragged.id, null, idx);
  return false;
}

const TINTS = ["#8B8CF8", "#7EDDB0", "#8FB8FF", "#E79AC0", "#B7A4F5", "#F28C6B"];

export function tintFor(title: string): string {
  let h = 0;
  for (const ch of title) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return TINTS[h % TINTS.length];
}

export function abbreviation(title: string): string {
  const words = title.trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return "?";
  return (words.length > 1 ? words[0][0] + words[1][0] : words[0].slice(0, 2)).toUpperCase();
}

export type DropTarget =
  | { kind: "bar"; index: number }
  | { kind: "folder"; folderId: number }
  | { kind: "inFolder"; folderId: number; index: number };

/**
 * Where a dragged bookmark ends up. `index` in a target is the slot in the list as shown
 * (before the item now at that index). `position` is the place after the dragged one is
 * lifted out. Returns null when the move is invalid or changes nothing.
 */
export function planDrop(
  tree: Bookmark[],
  draggedId: number,
  target: DropTarget
): { parentId: number | null; position: number } | null {
  const dragged = tree.find((m) => m.id === draggedId);
  if (!dragged) return null;

  let parentId: number | null;
  if (target.kind === "bar") {
    parentId = null;
  } else {
    const folder = tree.find((m) => m.id === target.folderId);
    if (!folder || folder.kind !== "folder") return null;
    // A folder can't go into itself, one of its descendants, or any other folder.
    if (dragged.kind === "folder") return null;
    parentId = folder.id;
  }

  const siblings = tree
    .filter((m) => m.parentId === parentId)
    .sort((a, b) => a.position - b.position || a.id - b.id);
  const from = siblings.findIndex((m) => m.id === draggedId);
  const slot = target.kind === "folder" ? siblings.length : target.index;
  let position = Math.max(0, Math.min(slot, siblings.length));
  if (from >= 0 && from < position) position -= 1;
  if (from >= 0 && position === from) return null;
  return { parentId, position };
}
