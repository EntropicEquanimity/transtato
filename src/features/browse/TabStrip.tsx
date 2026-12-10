import { useEffect, useRef, type CSSProperties } from "react";
import { DndContext, PointerSensor, closestCenter, useSensor, useSensors, type DragEndEvent } from "@dnd-kit/core";
import { SortableContext, horizontalListSortingStrategy, useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { tabActivate, tabClose, tabMove, tabNew, tabReopenClosed, onTabShortcut, type TabInfo, type TabShortcut } from "@/lib/ipc";

const host = (url: string) => {
  try {
    return new URL(url).host || url;
  } catch {
    return url;
  }
};
const label = (t: TabInfo) => t.title.trim() || host(t.url) || "New tab";
const swallow = () => {};

function TabItem({ tab }: { tab: TabInfo }) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: tab.id });
  const style: CSSProperties = {
    transform: CSS.Transform.toString(transform),
    transition,
    opacity: isDragging ? 0.6 : 1,
  };
  const name = label(tab);
  return (
    <div
      ref={setNodeRef}
      style={style}
      {...attributes}
      {...listeners}
      role="tab"
      aria-selected={tab.active}
      title={name}
      onClick={() => tabActivate(tab.id).catch(swallow)}
      onAuxClick={(e) => {
        if (e.button === 1) {
          e.preventDefault();
          tabClose(tab.id).catch(swallow);
        }
      }}
      className={`group flex items-center gap-[6px] h-[32px] px-[10px] min-w-[60px] max-w-[200px] flex-1 basis-[200px] rounded-t-[8px] border-b-2 text-[13px] cursor-default select-none ${
        tab.active
          ? "bg-[var(--tt-panel)] border-[var(--tt-accent)] text-[var(--tt-text)]"
          : "bg-transparent border-transparent text-[var(--tt-muted)] hover:bg-[var(--tt-panel)]"
      }`}
    >
      <span className="flex-1 min-w-0 truncate">{name}</span>
      <button
        type="button"
        aria-label={`Close ${name}`}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => {
          e.stopPropagation();
          tabClose(tab.id).catch(swallow);
        }}
        className="shrink-0 w-[18px] h-[18px] rounded-[4px] leading-none text-[var(--tt-muted)] hover:text-[var(--tt-text)] hover:bg-[var(--tt-border)]"
      >
        ×
      </button>
    </div>
  );
}

export default function TabStrip({ tabs }: { tabs: TabInfo[] }) {
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }));

  // Shortcuts: DOM keys while the app UI has focus; native `tab-shortcut` events while a page has it.
  const tabsRef = useRef(tabs);
  tabsRef.current = tabs;
  useEffect(() => {
    function run(action: TabShortcut) {
      const tabs = tabsRef.current;
      const active = tabs.findIndex((t) => t.active);
      if (action === "reopen") tabReopenClosed().catch(swallow);
      else if (action === "new") tabNew(null, false).catch(swallow);
      else if (action === "close") {
        if (active >= 0) tabClose(tabs[active].id).catch(swallow);
      } else if (tabs.length > 1) {
        const step = action === "prev" ? -1 : 1;
        const next = tabs[(Math.max(active, 0) + step + tabs.length) % tabs.length];
        tabActivate(next.id).catch(swallow);
      }
    }
    function onKey(e: KeyboardEvent) {
      if (!e.ctrlKey || e.altKey || e.metaKey) return;
      const k = e.key.toLowerCase();
      let action: TabShortcut | null = null;
      if (k === "t") action = e.shiftKey ? "reopen" : "new";
      else if (k === "w" && !e.shiftKey) action = tabsRef.current.some((t) => t.active) ? "close" : null;
      else if (e.key === "Tab" && tabsRef.current.length > 1) action = e.shiftKey ? "prev" : "next";
      if (!action) return;
      e.preventDefault();
      run(action);
    }
    window.addEventListener("keydown", onKey);
    let unlisten: (() => void) | undefined;
    let gone = false;
    Promise.resolve(onTabShortcut(run))
      .then((u) => {
        if (gone) u?.();
        else unlisten = u;
      })
      .catch(swallow);
    return () => {
      gone = true;
      window.removeEventListener("keydown", onKey);
      unlisten?.();
    };
  }, []);

  function onDragEnd(e: DragEndEvent) {
    if (!e.over || e.active.id === e.over.id) return;
    const to = tabs.findIndex((t) => t.id === e.over!.id);
    if (to >= 0) tabMove(Number(e.active.id), to).catch(swallow);
  }

  return (
    <div className="flex items-end gap-[2px] px-[8px] pt-[6px] border-b border-[var(--tt-border)]">
      <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={onDragEnd}>
        <SortableContext items={tabs.map((t) => t.id)} strategy={horizontalListSortingStrategy}>
          <div role="tablist" className="flex items-end gap-[2px] min-w-0 max-w-full overflow-hidden">
            {tabs.map((t) => (
              <TabItem key={t.id} tab={t} />
            ))}
          </div>
        </SortableContext>
      </DndContext>
      <button
        type="button"
        aria-label="New tab"
        onClick={() => tabNew(null, false).catch(swallow)}
        className="shrink-0 w-[28px] h-[28px] mb-[2px] rounded-[6px] text-[16px] leading-none text-[var(--tt-muted)] hover:text-[var(--tt-text)] hover:bg-[var(--tt-panel)]"
      >
        +
      </button>
    </div>
  );
}
