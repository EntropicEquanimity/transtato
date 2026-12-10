import { useEffect, useState } from "react";
import { getUsage, listEngines } from "@/lib/ipc";

interface Pick {
  name: string;
  chars: number;
  limit: number;
}

/** Most-used keyed engine this month against its free limit. Hidden when none applies. */
export default function UsageMeter() {
  const [pick, setPick] = useState<Pick | null>(null);

  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const [engines, usage] = await Promise.all([listEngines(), getUsage()]);
        let best: (Pick & { ratio: number }) | null = null;
        for (const u of usage) {
          const e = engines.find((x) => x.id === u.engineId);
          if (!e || !e.needsKey || !e.hasKey || !u.freeLimit || u.chars <= 0) continue;
          const ratio = u.chars / u.freeLimit;
          if (!best || ratio > best.ratio) best = { name: e.name, chars: u.chars, limit: u.freeLimit, ratio };
        }
        if (alive) setPick(best);
      } catch {
        /* no usage to show */
      }
    })();
    return () => {
      alive = false;
    };
  }, []);

  if (!pick) return null;
  const pct = Math.min(100, Math.round((pick.chars / pick.limit) * 100));
  return (
    <div data-testid="usage-meter" className="mt-auto px-[12px] py-[10px] text-[12px] text-[var(--tt-muted)]">
      <div className="mb-[4px]">
        {pick.name}: {pick.chars.toLocaleString("en-US")} of {pick.limit.toLocaleString("en-US")} free characters this
        month
      </div>
      <div
        role="meter"
        aria-label={`${pick.name} free tier used`}
        aria-valuenow={pct}
        aria-valuemin={0}
        aria-valuemax={100}
        className="h-[4px] rounded-full bg-[var(--tt-border)] overflow-hidden"
      >
        <div className="h-full bg-[var(--tt-accent)]" style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
