import { applyFormat, shortcutKind, type FormatKind } from "./format";

const wrapCases: [FormatKind, string, string][] = [
  ["bold", "**", "**"],
  ["italic", "*", "*"],
  ["strike", "~~", "~~"],
  ["mfn", "[mfn]", "[/mfn]"],
];

describe("applyFormat", () => {
  it.each(wrapCases)("%s wraps a selection", (kind, open, close) => {
    const r = applyFormat("a word b", 2, 6, kind);
    expect(r.text).toBe(`a ${open}word${close} b`);
    expect(r.text.slice(r.start, r.end)).toBe("word");
  });

  it.each(wrapCases)("%s with no selection puts the cursor between the markers", (kind, open, close) => {
    const r = applyFormat("ab", 1, 1, kind);
    expect(r.text).toBe(`a${open}${close}b`);
    expect(r.start).toBe(1 + open.length);
    expect(r.end).toBe(r.start);
  });

  it("link wraps the selection and selects url", () => {
    const r = applyFormat("see here now", 4, 8, "link");
    expect(r.text).toBe("see [here](url) now");
    expect(r.text.slice(r.start, r.end)).toBe("url");
  });

  it("link with no selection puts the cursor in the brackets", () => {
    const r = applyFormat("x", 1, 1, "link");
    expect(r.text).toBe("x[](url)");
    expect(r.start).toBe(2);
    expect(r.end).toBe(2);
  });

  it("separator inserts on its own lines", () => {
    const r = applyFormat("ab", 1, 1, "separator");
    expect(r.text).toBe("a\n\n---\n\nb");
    expect(r.start).toBe(r.end);
    expect(r.start).toBe(1 + "\n\n---\n\n".length);
  });

  it("line break inserts a newline", () => {
    const r = applyFormat("ab", 1, 1, "lineBreak");
    expect(r.text).toBe("a\nb");
    expect(r.start).toBe(2);
  });

  it("bold toggled again on a wrapped selection unwraps it", () => {
    const once = applyFormat("a x b", 2, 3, "bold");
    const twice = applyFormat(once.text, once.start, once.end, "bold");
    expect(twice.text).toBe("a x b");
    expect(twice.text.slice(twice.start, twice.end)).toBe("x");
  });

  it("bold unwraps when the markers are inside the selection", () => {
    const r = applyFormat("a **x** b", 2, 7, "bold");
    expect(r.text).toBe("a x b");
    expect(r.text.slice(r.start, r.end)).toBe("x");
  });

  it("italic does not unwrap half of a bold pair", () => {
    const r = applyFormat("**x**", 2, 3, "italic");
    expect(r.text).toBe("***x***");
  });
});

describe("shortcutKind", () => {
  const ev = (key: string, o: Partial<{ ctrlKey: boolean; shiftKey: boolean; metaKey: boolean }> = {}) => ({
    key, ctrlKey: true, shiftKey: false, metaKey: false, ...o,
  });
  it("maps the shortcuts", () => {
    expect(shortcutKind(ev("b"))).toBe("bold");
    expect(shortcutKind(ev("i"))).toBe("italic");
    expect(shortcutKind(ev("X", { shiftKey: true }))).toBe("strike");
    expect(shortcutKind(ev("k"))).toBe("link");
    expect(shortcutKind(ev("M", { shiftKey: true }))).toBe("mfn");
    expect(shortcutKind(ev("Enter", { shiftKey: true }))).toBe("lineBreak");
    expect(shortcutKind(ev("_", { shiftKey: true }))).toBe("separator");
    expect(shortcutKind(ev("-", { shiftKey: true }))).toBe("separator");
  });
  it("ignores plain keys and Ctrl+Enter", () => {
    expect(shortcutKind(ev("b", { ctrlKey: false }))).toBeNull();
    expect(shortcutKind(ev("Enter"))).toBeNull();
    expect(shortcutKind(ev("b", { shiftKey: true }))).toBeNull();
  });
});
