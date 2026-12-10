export type FormatKind = "bold" | "italic" | "strike" | "link" | "separator" | "lineBreak" | "mfn";

export interface FormatResult {
  text: string;
  start: number;
  end: number;
}

export const formatButtons: { kind: FormatKind; label: string; glyph: string; shortcut: string }[] = [
  { kind: "bold", label: "Bold", glyph: "B", shortcut: "Ctrl+B" },
  { kind: "italic", label: "Italic", glyph: "I", shortcut: "Ctrl+I" },
  { kind: "strike", label: "Strikethrough", glyph: "S", shortcut: "Ctrl+Shift+X" },
  { kind: "link", label: "Link", glyph: "Link", shortcut: "Ctrl+K" },
  { kind: "separator", label: "Separator", glyph: "---", shortcut: "Ctrl+Shift+-" },
  { kind: "lineBreak", label: "Line break", glyph: "Break", shortcut: "Ctrl+Shift+Enter" },
  { kind: "mfn", label: "Comment", glyph: "Note", shortcut: "Ctrl+Shift+M" },
];

const wraps: Partial<Record<FormatKind, [string, string]>> = {
  bold: ["**", "**"],
  italic: ["*", "*"],
  strike: ["~~", "~~"],
  mfn: ["[mfn]", "[/mfn]"],
};

function wrap(text: string, start: number, end: number, kind: FormatKind): FormatResult {
  const [open, close] = wraps[kind]!;
  const sel = text.slice(start, end);
  // A single * must not unwrap half of a ** pair.
  const lone = (i: number, dir: 1 | -1) => kind !== "italic" || text[i + dir] !== "*";

  // Markers inside the selection: "**x**" selected.
  if (sel.length >= open.length + close.length && sel.startsWith(open) && sel.endsWith(close)) {
    const inner = sel.slice(open.length, sel.length - close.length);
    if (kind !== "italic" || (!inner.startsWith("*") && !inner.endsWith("*"))) {
      return { text: text.slice(0, start) + inner + text.slice(end), start, end: start + inner.length };
    }
  }
  // Markers just outside the selection.
  if (
    start >= open.length &&
    text.slice(start - open.length, start) === open &&
    text.slice(end, end + close.length) === close &&
    lone(start - open.length, -1) &&
    lone(end + close.length - 1, 1)
  ) {
    const s = start - open.length;
    return {
      text: text.slice(0, s) + sel + text.slice(end + close.length),
      start: s,
      end: s + sel.length,
    };
  }
  return {
    text: text.slice(0, start) + open + sel + close + text.slice(end),
    start: start + open.length,
    end: start + open.length + sel.length,
  };
}

export function applyFormat(text: string, start: number, end: number, kind: FormatKind): FormatResult {
  if (kind === "separator" || kind === "lineBreak") {
    const ins = kind === "separator" ? "\n\n---\n\n" : "\n";
    const at = end;
    const pos = at + ins.length;
    return { text: text.slice(0, at) + ins + text.slice(at), start: pos, end: pos };
  }
  if (kind === "link") {
    const sel = text.slice(start, end);
    if (!sel) {
      const pos = start + 1;
      return { text: text.slice(0, start) + "[](url)" + text.slice(end), start: pos, end: pos };
    }
    const urlStart = start + 1 + sel.length + 2;
    return {
      text: text.slice(0, start) + `[${sel}](url)` + text.slice(end),
      start: urlStart,
      end: urlStart + 3,
    };
  }
  return wrap(text, start, end, kind);
}

/** Which format a key press asks for, or null. Works with React and DOM keyboard events. */
export function shortcutKind(e: {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}): FormatKind | null {
  if (!(e.ctrlKey || e.metaKey)) return null;
  const k = e.key.toLowerCase();
  if (!e.shiftKey) {
    if (k === "b") return "bold";
    if (k === "i") return "italic";
    if (k === "k") return "link";
    return null;
  }
  if (k === "x") return "strike";
  if (k === "m") return "mfn";
  if (e.key === "Enter") return "lineBreak";
  if (e.key === "-" || e.key === "_") return "separator";
  return null;
}
