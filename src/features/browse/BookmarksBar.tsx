import { useEffect, useState } from "react";
import {
  DndContext,
  PointerSensor,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import {
  deleteBookmark,
  getSetting,
  openUrl,
  renameBookmark,
  setSetting,
  type Bookmark,
} from "@/lib/ipc";
import BookmarkFolderMenu from "./BookmarkFolderMenu";
import {
  abbreviation,
  addPage,
  applyDrop,
  buildTree,
  tintFor,
  type BookmarkNode,
} from "./bookmarkOps";

export interface BookmarksBarProps {
  marks: Bookmark[];
  /** The page open in the browser, used by Ctrl+D and "+ Add". */
  page: { url: string; title: string };
  /** Called after any change so the owner can reload the list. */
  onChanged: () => void;
  onError?: (message: string) => void;
}

const chip =
  "flex items-center gap-[6px] px-[10px] py-[5px] rounded-[7px] border-0 text-[12px] text-[var(--tt-text)] cursor-pointer";

function Item({
  node,
  open,
  onClick,
  onManage,
}: {
  node: BookmarkNode;
  open: boolean;
  onClick: () => void;
  onManage: () => void;
}) {
  const drag = useDraggable({ id: node.id, data: { mark: node } });
  const drop = useDroppable({ id: node.id, data: { mark: node } });
  const isFolder = node.kind === "folder";
  const hot = drop.isOver && !drag.isDragging;
  return (
    <div
      ref={(el) => {
        drag.setNodeRef(el);
        drop.setNodeRef(el);
      }}
      {...drag.listeners}
      style={{
        opacity: drag.isDragging ? 0.5 : 1,
        transform: drag.transform
          ? `translate(${drag.transform.x}px, ${drag.transform.y}px)`
          : undefined,
        outline: hot ? "2px solid var(--tt-accent)" : undefined,
        borderRadius: 7,
        touchAction: "none",
      }}
    >
      {isFolder ? (
        <button
          type="button"
          aria-expanded={open}
          aria-haspopup="menu"
          onClick={onClick}
          onContextMenu={(e) => {
            e.preventDefault();
            onManage();
          }}
          className={`${chip} bg-[var(--tt-panel)]`}
        >
          <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="var(--tt-accent)" strokeWidth="2">
            <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
          </svg>
          {node.title}
          <svg aria-hidden="true" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M6 9l6 6 6-6" />
          </svg>
        </button>
      ) : (
        <button
          type="button"
          title={node.url ?? undefined}
          onClick={onClick}
          onContextMenu={(e) => {
            e.preventDefault();
            onManage();
          }}
          className={`${chip} bg-transparent hover:bg-[var(--tt-sel)]`}
        >
          <span
            aria-hidden="true"
            style={{ background: tintFor(node.title) }}
            className="w-[14px] h-[14px] rounded-[4px] text-[#0F1115] text-[9px] font-bold flex items-center justify-center"
          >
            {abbreviation(node.title)}
          </span>
          {node.title}
        </button>
      )}
    </div>
  );
}

export default function BookmarksBar({ marks, page, onChanged, onError }: BookmarksBarProps) {
  const [openFolder, setOpenFolder] = useState<number | null>(null);
  const [managing, setManaging] = useState<Bookmark | null>(null);
  const [name, setName] = useState("");
  const [tipDone, setTipDone] = useState(true);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 6 } }));
  const top = buildTree(marks);

  const fail = (e: unknown) =>
    onError?.((e as { message?: string })?.message ?? "Couldn't change your bookmarks.");

  useEffect(() => {
    getSetting<boolean>("bookmarkTipDone", false).then((v) => setTipDone(v === true));
  }, []);

  async function addCurrent() {
    try {
      if (await addPage(marks, page)) onChanged();
    } catch (e) {
      fail(e);
    }
  }

  // Ctrl+D bookmarks the page that's open.
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "d") {
        e.preventDefault();
        void addCurrent();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  function open(url: string) {
    openUrl(url).catch(fail);
  }

  async function onDragEnd(e: DragEndEvent) {
    const over = e.over?.data.current?.mark as Bookmark | undefined;
    const dragged = e.active.data.current?.mark as Bookmark | undefined;
    if (!over || !dragged || over.id === dragged.id) return;
    try {
      const madeFolder = await applyDrop(top, over, dragged);
      if (madeFolder) {
        setTipDone(true);
        setSetting("bookmarkTipDone", true).catch(() => {});
      }
      onChanged();
    } catch (err) {
      fail(err);
    }
  }

  function manage(m: Bookmark) {
    setManaging(m);
    setName(m.title);
  }

  async function saveName() {
    if (!managing || !name.trim()) return;
    try {
      await renameBookmark(managing.id, name.trim());
      setManaging(null);
      onChanged();
    } catch (e) {
      fail(e);
    }
  }

  async function remove() {
    if (!managing) return;
    try {
      if (openFolder === managing.id) setOpenFolder(null);
      await deleteBookmark(managing.id);
      setManaging(null);
      onChanged();
    } catch (e) {
      fail(e);
    }
  }

  const folder = top.find((t) => t.id === openFolder && t.kind === "folder");

  return (
    <div
      data-tour="bookmarks-bar"
      role="region"
      aria-label="Bookmarks"
      className="flex flex-wrap items-center gap-[4px] px-[20px] py-[8px] border-b border-[var(--tt-border)] bg-[var(--tt-nav)]"
    >
      <DndContext sensors={sensors} onDragEnd={onDragEnd}>
        {top.map((n) => (
          <Item
            key={n.id}
            node={n}
            open={openFolder === n.id}
            onClick={() =>
              n.kind === "folder"
                ? setOpenFolder((o) => (o === n.id ? null : n.id))
                : n.url && open(n.url)
            }
            onManage={() => manage(n)}
          />
        ))}
      </DndContext>
      <button
        type="button"
        disabled={!page.url}
        onClick={() => void addCurrent()}
        className="px-[10px] py-[5px] rounded-[7px] border border-dashed border-[var(--tt-border)] bg-transparent text-[var(--tt-muted)] text-[12px] disabled:opacity-40"
      >
        + Add
      </button>
      {!tipDone && (
        <span className="ml-auto text-[11px] text-[var(--tt-muted)]">
          Tip: drag a bookmark onto another to make a folder
        </span>
      )}

      {folder && (
        <BookmarkFolderMenu
          folder={folder}
          items={folder.children}
          onOpen={open}
          onManage={manage}
          onClose={() => setOpenFolder(null)}
        />
      )}

      {managing && (
        <form
          aria-label={`Edit ${managing.title}`}
          onSubmit={(e) => {
            e.preventDefault();
            void saveName();
          }}
          onKeyDown={(e) => e.key === "Escape" && setManaging(null)}
          className="basis-full flex flex-wrap items-center gap-[8px] pt-[4px]"
        >
          <label htmlFor="tt-bookmark-name" className="text-[12px] text-[var(--tt-muted)]">
            Name
          </label>
          <input
            id="tt-bookmark-name"
            autoFocus
            value={name}
            onChange={(e) => setName(e.target.value)}
            className="h-[30px] px-[10px] rounded-[8px] border border-[var(--tt-border)] bg-[var(--tt-bg)] text-[var(--tt-text)] text-[13px]"
          />
          <button type="submit" className="h-[30px] px-[12px] rounded-[8px] bg-[var(--tt-accent)] text-[var(--tt-onAccent)] text-[13px] font-semibold border-0">
            Save
          </button>
          <button type="button" onClick={() => void remove()} className="h-[30px] px-[12px] rounded-[8px] border border-[var(--tt-border)] bg-transparent text-[13px] text-[var(--tt-text)]">
            {managing.kind === "folder" ? "Delete folder and its bookmarks" : "Delete"}
          </button>
          <button type="button" onClick={() => setManaging(null)} className="h-[30px] px-[10px] rounded-[8px] border-0 bg-transparent text-[13px] text-[var(--tt-muted)]">
            Cancel
          </button>
        </form>
      )}
    </div>
  );
}
