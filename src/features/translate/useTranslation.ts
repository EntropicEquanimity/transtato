import { useCallback, useEffect, useRef, useState } from "react";
import { onTranslation, translate, type TranslationEvent } from "@/lib/ipc";

export interface Result {
  text?: string;
  glossaryMisses?: string[];
  glossaryUsed?: string[];
  error?: { kind: string; message: string };
}
/** results[engineId][paragraphId] */
export type Results = Record<string, Record<number, Result>>;

export function useTranslation() {
  const [results, setResults] = useState<Results>({});
  const asked = useRef(new Set<string>());
  const [startError, setStartError] = useState<string | null>(null);

  useEffect(() => {
    let off: (() => void) | null = null;
    let gone = false;
    // Events arrive one per paragraph; apply a whole frame's worth in one state update.
    let queue: TranslationEvent[] = [];
    let frame: number | null = null;
    const flush = () => {
      frame = null;
      const batch = queue;
      queue = [];
      if (batch.length === 0) return;
      setResults((prev) => {
        const next: Results = { ...prev };
        for (const e of batch) {
          next[e.engineId] = {
            ...next[e.engineId],
            [e.paragraphId]: e.error
              ? { error: e.error }
              : {
                  text: e.text ?? "",
                  ...(e.glossaryMisses?.length ? { glossaryMisses: e.glossaryMisses } : {}),
                  ...(e.glossaryUsed?.length ? { glossaryUsed: e.glossaryUsed } : {}),
                },
          };
        }
        return next;
      });
    };
    onTranslation((e: TranslationEvent) => {
      queue.push(e);
      if (frame === null) frame = requestAnimationFrame(flush);
    })
      .then((un) => {
        if (gone) un();
        else off = un;
      })
      .catch(() => {});
    return () => {
      gone = true;
      off?.();
      if (frame !== null) cancelAnimationFrame(frame);
    };
  }, []);

  /** Ask the engines for these paragraphs; pairs already asked for are skipped. */
  const request = useCallback(async (paragraphIds: number[], engineIds: string[]) => {
    const byEngine = new Map<string, number[]>();
    for (const eng of engineIds) {
      const need = paragraphIds.filter((p) => !asked.current.has(`${eng}:${p}`));
      if (need.length) byEngine.set(eng, need);
    }
    if (byEngine.size === 0) return;
    // Group engines that need the same paragraphs into one call.
    const groups = new Map<string, { ids: number[]; engines: string[] }>();
    for (const [eng, ids] of byEngine) {
      const key = ids.join(",");
      const g = groups.get(key) ?? { ids, engines: [] };
      g.engines.push(eng);
      groups.set(key, g);
      for (const p of ids) asked.current.add(`${eng}:${p}`);
    }
    setStartError(null);
    for (const g of groups.values()) {
      try {
        await translate(g.ids, g.engines);
      } catch {
        setStartError("Couldn't start translating. Please try again.");
      }
    }
  }, []);

  return { results, request, startError };
}
