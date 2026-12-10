/** Port of the Rust `split_paragraphs`: blank lines, or single newlines when there are none. */
export function splitParagraphs(text: string): string[] {
  const t = text.replace(/\r\n?/g, "\n");
  const hasBlank = /\n[ \t　]*\n/.test(t);
  const parts = hasBlank ? t.split(/\n(?:[ \t　]*\n)+/) : t.split("\n");
  return parts.map((p) => p.trim()).filter((p) => p.length > 0);
}
