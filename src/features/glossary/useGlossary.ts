import { useEffect, useMemo, useState } from "react";
import { getGlossary, type GlossaryTerm } from "@/lib/ipc";
import { buildGlossaryPattern } from "./highlight";

export interface GlossaryHighlight {
  pattern: RegExp | null;
  byTerm: Map<string, GlossaryTerm>;
}

/** Fired on window after a term is added elsewhere, so open highlights reload. */
export const GLOSSARY_CHANGED = "transtato:glossary-changed";

/** Loads a novel's glossary (its terms plus the global ones it doesn't override) and compiles one highlight pattern. */
export function useGlossary(novelId: number | undefined): GlossaryHighlight {
  const [terms, setTerms] = useState<GlossaryTerm[]>([]);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    const bump = () => setVersion((v) => v + 1);
    window.addEventListener(GLOSSARY_CHANGED, bump);
    return () => window.removeEventListener(GLOSSARY_CHANGED, bump);
  }, []);

  useEffect(() => {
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
    return () => {
      live = false;
    };
  }, [novelId, version]);

  return useMemo(() => {
    const byTerm = new Map<string, GlossaryTerm>();
    for (const t of terms) for (const f of t.forms) if (!byTerm.has(f)) byTerm.set(f, t);
    return { pattern: buildGlossaryPattern(terms), byTerm };
  }, [terms]);
}
