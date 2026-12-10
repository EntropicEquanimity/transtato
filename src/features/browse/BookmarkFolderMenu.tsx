import { useDraggable } from "@dnd-kit/core";
import type { Bookmark } from "@/lib/ipc";
import Slot from "./BookmarkSlot";
import { abbreviation, tintFor } from "./bookmarkOps";

export interface BookmarkFolderMenuProps {
  folder: Bookmark;
  items: Bookmark[];
  /** True while a bookmark is being dragged, which opens up the insertion slots. */
  dragging?: boolean;
  onOpen: (url: string) => void;
  onManage: (item: Bookmark) => void;
  onClose: () => void;
}

function MenuItem({
  m,
  onOpen,
  onManage,
}: {
  m: Bookmark;
  onOpen: (url: string) => void;
  onManage: (item: Bookmark) => void;
}) {
  const drag = useDraggable({ id: m.id, data: { mark: m } });
  return (
    <button
      ref={drag.setNodeRef}
      {...drag.listeners}
      type="button"
      role="menuitem"
      title={m.url ?? undefined}
      onClick={() => m.url && onOpen(m.url)}
      onContextMenu={(e) => {
        e.preventDefault();
        onManage(m);
      }}
      style={{
        opacity: drag.isDragging ? 0.5 : 1,
        transform: drag.transform ? `translate(${drag.transform.x}px, ${drag.transform.y}px)` : undefined,
        touchAction: "none",
      }}
      className="flex items-center gap-[8px] px-[10px] py-[6px] rounded-[7px] border-0 bg-transparent text-[13px] text-[var(--tt-text)] hover:bg-[var(--tt-sel)]"
    >
      <span
        aria-hidden="true"
        style={{ background: tintFor(m.title) }}
        className="w-[16px] h-[16px] rounded-[4px] text-[#0F1115] text-[9px] font-bold flex items-center justify-center"
      >
        {abbreviation(m.title)}
      </span>
      {m.title}
    </button>
  );
}

/**
 * A folder's contents as an in-flow row of the bookmarks bar. It is not a floating popover
 * because the web page view below the toolbar would cover one. It must render inside the
 * bar's DndContext so items can be dragged between the menu and the bar.
 */
export default function BookmarkFolderMenu({
  folder,
  items,
  dragging = false,
  onOpen,
  onManage,
  onClose,
}: BookmarkFolderMenuProps) {
  return (
    <div
      role="menu"
      aria-label={folder.title}
      onKeyDown={(e) => e.key === "Escape" && onClose()}
      className="basis-full flex flex-wrap items-center gap-[4px] p-[6px] rounded-[10px] bg-[var(--tt-panel)] border border-[var(--tt-border)]"
    >
      {items.length === 0 && (
        <span className="text-[12px] text-[var(--tt-muted)] px-[8px]">
          This folder is empty. Drag a bookmark onto it to add one.
        </span>
      )}
      {items.map((m, i) => (
        <span key={m.id} className="contents">
          <Slot
            id={`slot:in:${folder.id}:${i}`}
            target={{ kind: "inFolder", folderId: folder.id, index: i }}
            dragging={dragging}
          />
          <MenuItem m={m} onOpen={onOpen} onManage={onManage} />
        </span>
      ))}
      <Slot
        id={`slot:in:${folder.id}:${items.length}`}
        target={{ kind: "inFolder", folderId: folder.id, index: items.length }}
        dragging={dragging}
      />
    </div>
  );
}
