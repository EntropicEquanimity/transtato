import type { GlossaryTerm } from "@/lib/ipc";

const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** One pattern for every spelling of every term, longest first so 青云宗 wins over 青云. Null when there are no forms. */
export function buildGlossaryPattern(terms: Pick<GlossaryTerm, "forms">[]): RegExp | null {
  const sources = [...new Set(terms.flatMap((t) => t.forms).filter((s) => s.length > 0))];
  if (sources.length === 0) return null;
  sources.sort((a, b) => b.length - a.length);
  return new RegExp(sources.map(escapeRe).join("|"), "g");
}

/** Splits text into plain runs and glossary matches (`term` is set on a match). */
export function splitByGlossary(text: string, pattern: RegExp | null): Array<{ text: string; term?: string }> {
  if (!pattern || !text) return [{ text }];
  const out: Array<{ text: string; term?: string }> = [];
  let last = 0;
  for (const m of text.matchAll(pattern)) {
    if (m[0].length === 0) continue;
    const at = m.index ?? 0;
    if (at > last) out.push({ text: text.slice(last, at) });
    out.push({ text: m[0], term: m[0] });
    last = at + m[0].length;
  }
  if (last < text.length) out.push({ text: text.slice(last) });
  return out.length ? out : [{ text }];
}
