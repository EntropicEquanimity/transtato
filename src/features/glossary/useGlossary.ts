import { useEffect, useMemo, useState } from "react";
import { getGlossary, syncGlossaryIfStale, type GlossaryTerm } from "@/lib/ipc";
import { buildGlossaryPattern } from "./highlight";

export interface GlossaryHighlight {
  pattern: RegExp | null;
  byTerm: Map<string, GlossaryTerm>;
}

/** Loads a novel's glossary (refreshing a stale sheet in the background) and compiles one highlight pattern. */
export function useGlossary(novelId: number | undefined): GlossaryHighlight {
  const [terms, setTerms] = useState<GlossaryTerm[]>([]);

  useEffect(() => {
    setTerms([]);
    if (novelId === undefined) return;
    let live = true;
    const load = async () => {
      try {
        const info = await getGlossary(novelId);
        if (live) setTerms(info.terms);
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

  return useMemo(
    () => ({ pattern: buildGlossaryPattern(terms), byTerm: new Map(terms.map((t) => [t.source, t])) }),
    [terms]
  );
}
