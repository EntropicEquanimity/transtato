import { useEffect, useMemo, useState } from "react";
import { getGlossary, syncGlossaryIfStale, type GlossaryTerm } from "@/lib/ipc";
import { buildGlossaryPattern } from "./highlight";

export interface GlossaryHighlight {
  pattern: RegExp | null;
  byTerm: Map<string, GlossaryTerm>;
}

/** Loads a novel's glossary (its terms plus the global ones it doesn't override), refreshing stale sheets in the background, and compiles one highlight pattern. */
export function useGlossary(novelId: number | undefined): GlossaryHighlight {
  const [terms, setTerms] = useState<GlossaryTerm[]>([]);

  useEffect(() => {
    setTerms([]);
    if (novelId === undefined) return;
    let live = true;
    const load = async () => {
      try {
        const info = await getGlossary(novelId);
        if (live) setTerms([...info.terms, ...info.globalTerms.filter((t) => !t.overridden)]);
      } catch {
        /* highlighting is optional */
      }
    };
    void load();
    void (async () => {
      try {
        await syncGlossaryIfStale(novelId);
        await load();
      } catch {
        /* a failed sync is silent */
      }
    })();
    return () => {
      live = false;
    };
  }, [novelId]);

  return useMemo(() => {
    const byTerm = new Map<string, GlossaryTerm>();
    for (const t of terms) for (const f of t.forms) if (!byTerm.has(f)) byTerm.set(f, t);
    return { pattern: buildGlossaryPattern(terms), byTerm };
  }, [terms]);
}
