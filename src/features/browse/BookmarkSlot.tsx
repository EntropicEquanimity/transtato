import { useDroppable } from "@dnd-kit/core";
import type { DropTarget } from "./bookmarkOps";

/** A thin gap between bookmarks that shows an insertion line while something is dragged over it. */
export default function Slot({ id, target, dragging }: { id: string; target: DropTarget; dragging: boolean }) {
  const drop = useDroppable({ id, data: { target } });
  return (
    <div
      ref={drop.setNodeRef}
      aria-hidden="true"
      data-slot={id}
      style={{
        width: dragging ? 10 : 0,
        alignSelf: "stretch",
        display: "flex",
        justifyContent: "center",
      }}
    >
      {drop.isOver && <div style={{ width: 2, background: "var(--tt-accent)", borderRadius: 1 }} />}
    </div>
  );
}
