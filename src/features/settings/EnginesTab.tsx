import { useCallback, useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import {
  DndContext,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import {
  SortableContext,
  arrayMove,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import {
  getSetting,
  getUsage,
  listEngines,
  setEngineEnabled,
  setEngineOrder,
  setSetting,
  type EngineInfo,
  type UsageRow,
} from "@/lib/ipc";
import EngineSetupGuide from "./EngineSetupGuide";
import { engineGuides } from "./engineGuides";

export function engineStatus(e: EngineInfo): string {
  if (e.id === "google_free" || e.id === "bing_free") return e.enabled ? "Unofficial" : "Off";
  if (e.needsKey && !e.hasKey) return "Needs key";
  if (!e.enabled) return "Off";
  return e.needsKey ? "Connected" : "Ready";
}

const fmt = (n: number) => n.toLocaleString("en-US");

function Row({
  engine,
  rank,
  highlighted,
  usage,
  onToggle,
  onSetup,
}: {
  engine: EngineInfo;
  rank: number;
  highlighted: boolean;
  usage: UsageRow | undefined;
  onToggle: () => void;
  onSetup: () => void;
}) {
  const { attributes, listeners, setNodeRef, transform, transition } = useSortable({ id: engine.id });
  const status = engineStatus(engine);
  const canToggle = !(engine.needsKey && !engine.hasKey);
  const pct =
    usage && usage.freeLimit ? Math.min(100, Math.round((usage.chars / usage.freeLimit) * 100)) : null;
  const configured = engine.needsKey ? engine.hasKey : true;
  return (
    <div
      ref={setNodeRef}
      data-testid="engine-row"
      style={{ transform: CSS.Transform.toString(transform), transition }}
      className={`flex items-center gap-[12px] p-[12px] rounded-[10px] bg-[var(--tt-panel)] border ${
        highlighted ? "border-[var(--tt-accent)]" : "border-[var(--tt-border)]"
      }`}
    >
      <button
        type="button"
        aria-label={`Drag to reorder ${engine.name}`}
        className="cursor-grab text-[var(--tt-muted)] px-[4px]"
        {...attributes}
        {...listeners}
      >
        ⋮⋮
      </button>
      <span className="w-[22px] text-[12px] text-[var(--tt-muted)]">{rank}.</span>
      <span aria-hidden className="w-[8px] h-[8px] rounded-full" style={{ background: engine.color }} />
      <div className="flex-1 min-w-0">
        <div className="text-[14px] font-medium">{engine.name}</div>
        <div className="text-[12px] text-[var(--tt-muted)]">{engine.freeNote ?? engineGuides[engine.id]?.cost}</div>
        {pct !== null && usage && (
          <div className="mt-[4px] flex items-center gap-[8px]">
            <div
              role="meter"
              aria-label={`${engine.name} free tier used`}
              aria-valuenow={pct}
              aria-valuemin={0}
              aria-valuemax={100}
              className="h-[4px] w-[120px] rounded-full bg-[var(--tt-border)] overflow-hidden"
            >
              <div className="h-full bg-[var(--tt-accent)]" style={{ width: `${pct}%` }} />
            </div>
            <span className="text-[11px] text-[var(--tt-muted)]">
              {fmt(usage.chars)} of {fmt(usage.freeLimit!)} this month
            </span>
          </div>
        )}
      </div>
      <span className="text-[12px] text-[var(--tt-muted)]">{status}</span>
      <button
        type="button"
        onClick={onSetup}
        data-tour="engine-setup"
        aria-label={`${configured ? "Manage" : "Set up"} ${engine.name}`}
        className="px-[10px] py-[5px] rounded-[8px] border border-[var(--tt-border)] text-[12px]"
      >
        {configured ? "Manage" : "Set up"}
      </button>
      <button
        type="button"
        role="switch"
        aria-checked={engine.enabled}
        aria-label={`${engine.name} on or off`}
        disabled={!canToggle}
        onClick={onToggle}
        className={`w-[38px] h-[22px] rounded-full relative disabled:opacity-40 ${
          engine.enabled ? "bg-[var(--tt-accent)]" : "bg-[var(--tt-border)]"
        }`}
      >
        <span
          className="absolute top-[3px] w-[16px] h-[16px] rounded-full bg-[var(--tt-bg)] transition-all"
          style={{ left: engine.enabled ? 19 : 3 }}
        />
      </button>
    </div>
  );
}

export default function EnginesTab() {
  const [params, setParams] = useSearchParams();
  const [engines, setEngines] = useState<EngineInfo[]>([]);
  const [usage, setUsage] = useState<UsageRow[]>([]);
  const [defaultEngine, setDefaultEngine] = useState<string | null>(null);
  const [shown, setShown] = useState(1);
  const [guideId, setGuideId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates })
  );

  const reload = useCallback(async () => {
    try {
      const list = await listEngines();
      setEngines([...list].sort((a, b) => a.order - b.order));
    } catch {
      setError("Couldn't load your engines.");
    }
    getUsage().then(setUsage).catch(() => {});
  }, []);

  useEffect(() => {
    reload();
    getSetting<number>("enginesShown", 1).then((n) => setShown(n >= 1 && n <= 4 ? n : 1));
    getSetting<string | null>("defaultEngine", null).then(setDefaultEngine);
  }, [reload]);

  const setup = params.get("setup");
  useEffect(() => {
    if (setup && engines.some((e) => e.id === setup)) setGuideId(setup);
  }, [setup, engines]);

  function closeGuide() {
    setGuideId(null);
    if (params.has("setup")) {
      const next = new URLSearchParams(params);
      next.delete("setup");
      setParams(next, { replace: true });
    }
  }

  function chooseShown(n: number) {
    setShown(n);
    setSetting("enginesShown", n).catch(() => {});
  }

  function chooseDefault(id: string) {
    const next = id === "" ? null : id;
    setDefaultEngine(next);
    setSetting("defaultEngine", next).catch(() => {});
  }

  async function toggle(e: EngineInfo) {
    setEngines((list) => list.map((x) => (x.id === e.id ? { ...x, enabled: !x.enabled } : x)));
    try {
      await setEngineEnabled(e.id, !e.enabled);
    } catch {
      setError(`Couldn't change ${e.name}.`);
    }
    reload();
  }

  function onDragEnd(ev: DragEndEvent) {
    const { active, over } = ev;
    if (!over || active.id === over.id) return;
    const from = engines.findIndex((e) => e.id === active.id);
    const to = engines.findIndex((e) => e.id === over.id);
    if (from < 0 || to < 0) return;
    const next = arrayMove(engines, from, to).map((e, i) => ({ ...e, order: i + 1 }));
    setEngines(next);
    setEngineOrder(next.map((e) => e.id)).catch(() => setError("Couldn't save the new order."));
  }

  const firstEnabled = engines.filter((e) => e.enabled)[0];
  const usageFor = (id: string) => usage.find((u) => u.engineId === id);

  return (
    <div className="flex flex-col gap-[20px] max-w-[760px]">
      <section>
        <h2 className="text-[15px] font-semibold">Engines shown at once</h2>
        <p className="text-[13px] text-[var(--tt-muted)] mb-[10px]">
          Start with 1. Show more to compare wording side by side.
        </p>
        <div role="group" aria-label="Engines shown at once" data-tour="engines-shown" className="flex gap-[8px]">
          {[1, 2, 3, 4].map((n) => (
            <button
              key={n}
              type="button"
              aria-pressed={shown === n}
              onClick={() => chooseShown(n)}
              className={`w-[40px] py-[7px] rounded-full text-[13px] border ${
                shown === n
                  ? "bg-[var(--tt-accent)] border-[var(--tt-accent)] text-[var(--tt-onAccent)] font-semibold"
                  : "border-[var(--tt-border)]"
              }`}
            >
              {n}
            </button>
          ))}
        </div>
        <p className="text-[12px] text-[var(--tt-muted)] mt-[8px]">
          Order sets which engines appear first.
          {shown === 1 && firstEnabled ? ` With 1 shown, you see ${firstEnabled.name}.` : ""}
        </p>
      </section>

      <section>
        <h2 className="text-[15px] font-semibold">Default engine for whole chapters</h2>
        <p className="text-[13px] text-[var(--tt-muted)] mb-[10px]">
          Used by Translate whole chapter on the Translate page.
        </p>
        <select
          aria-label="Default engine for whole chapters"
          value={defaultEngine ?? ""}
          onChange={(e) => chooseDefault(e.target.value)}
          className="px-[10px] py-[7px] rounded-[9px] border border-[var(--tt-border)] bg-[var(--tt-nav)] text-[var(--tt-text)] text-[14px]"
        >
          <option value="">{firstEnabled ? `First engine that is on (${firstEnabled.name})` : "First engine that is on"}</option>
          {engines
            .filter((e) => e.enabled)
            .map((e) => (
              <option key={e.id} value={e.id}>
                {e.name}
              </option>
            ))}
        </select>
      </section>

      {error && (
        <p role="alert" className="text-[13px]">
          {error}
        </p>
      )}

      <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={onDragEnd}>
        <SortableContext items={engines.map((e) => e.id)} strategy={verticalListSortingStrategy}>
          <ul data-tour="engine-list" className="flex flex-col gap-[8px]">
            {engines.map((e, i) => (
              <li key={e.id} className="flex flex-col">
                <Row
                  engine={e}
                  rank={i + 1}
                  highlighted={i < shown}
                  usage={usageFor(e.id)}
                  onToggle={() => toggle(e)}
                  onSetup={() => setGuideId(guideId === e.id ? null : e.id)}
                />
                {guideId === e.id && <EngineSetupGuide engine={e} onClose={closeGuide} onSaved={reload} />}
              </li>
            ))}
          </ul>
        </SortableContext>
      </DndContext>

      <details className="rounded-[10px] border border-[var(--tt-border)] px-[14px] py-[10px]">
        <summary className="cursor-pointer text-[14px] font-medium">Which engines handle adult (NSFW) chapters?</summary>
        <ul className="mt-[8px] flex flex-col gap-[6px] text-[13px] text-[var(--tt-muted)] list-disc pl-[18px]">
          <li>
            <b className="text-[var(--tt-text)]">Google, Bing, DeepL, Google Cloud, Azure:</b> no content filter. They
            translate anything, though they sometimes tone down slang.
          </li>
          <li>
            <b className="text-[var(--tt-text)]">Local models:</b> no filter, and nothing leaves your computer. The
            safest choice for explicit chapters if your PC can run one.
          </li>
          <li>
            <b className="text-[var(--tt-text)]">DeepSeek</b> (OpenAI-compatible): fairly relaxed about sexual content,
            stricter about Chinese politics.
          </li>
          <li>
            <b className="text-[var(--tt-text)]">OpenRouter:</b> depends on the model you pick; many open models are
            permissive.
          </li>
          <li>
            <b className="text-[var(--tt-text)]">Gemini:</b> blocks explicit passages by default. You'll see an
            "empty or refused reply" error.
          </li>
          <li>
            <b className="text-[var(--tt-text)]">OpenAI and Claude:</b> expect refusals or softened wording on
            explicit scenes. Their rules limit sexual content, so sending a lot of it with your own key can get
            warnings on your account.
          </li>
        </ul>
      </details>
    </div>
  );
}
