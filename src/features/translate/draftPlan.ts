import type { Paragraph } from "@/lib/ipc";

export function splitDraft(text: string): string[] {
  return text
    .replace(/\r\n?/g, "\n")
    .split(/\n[ \t]*\n/)
    .map((p) => p.trim())
    .filter((p) => p.length > 0);
}

const MARKER = /^── ¶ (\d+) ──$/;
const marker = (i: number) => `── ¶ ${i} ──`;

/**
 * Existing drafts, one block per paragraph under a visible marker line, so a draft that itself
 * holds blank lines still maps back. One paragraph gets its plain draft, with no marker.
 */
export function prefillDraft(selected: Paragraph[]): string {
  if (!selected.some((p) => !!p.draft)) return "";
  if (selected.length === 1) return selected[0].draft ?? "";
  return selected.map((p, i) => `${marker(i + 1)}\n${p.draft ?? ""}`).join("\n\n");
}

export type DraftPlan =
  /** One entry per selected paragraph; null means leave that paragraph alone. */
  | { kind: "assign"; texts: (string | null)[] }
  /** The block count does not fit the selection: ask before using the first paragraph. */
  | { kind: "ask"; blocks: number; all: string };

export function planDraft(text: string, n: number): DraftPlan {
  const norm = text.replace(/\r\n?/g, "\n");
  const lines = norm.split("\n");
  const hits = lines.flatMap((l, i) => {
    const m = MARKER.exec(l.trim());
    return m ? [{ line: i, num: Number(m[1]) }] : [];
  });
  const stripped = lines.filter((l) => !MARKER.test(l.trim())).join("\n");
  if (hits.length > 0 && n > 1) {
    const nums = hits.map((h) => h.num);
    const valid =
      new Set(nums).size === nums.length &&
      nums.every((k) => k >= 1 && k <= n) &&
      lines.slice(0, hits[0].line).join("\n").trim() === "";
    if (valid) {
      const texts: (string | null)[] = Array(n).fill(null);
      hits.forEach((h, k) => {
        const end = k + 1 < hits.length ? hits[k + 1].line : lines.length;
        const block = lines.slice(h.line + 1, end).join("\n").trim();
        texts[h.num - 1] = block === "" ? null : block;
      });
      return { kind: "assign", texts };
    }
    return { kind: "ask", blocks: Math.max(1, splitDraft(stripped).length), all: stripped.trim() };
  }
  const body = stripped.trim();
  if (n <= 1) return { kind: "assign", texts: [body === "" ? null : body] };
  const parts = splitDraft(body);
  if (parts.length === n) return { kind: "assign", texts: parts };
  return { kind: "ask", blocks: parts.length, all: body };
}
