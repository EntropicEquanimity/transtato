import { diffHighlights } from "./diff";

const uniq = (segs: { text: string; unique: boolean }[]) =>
  segs.filter((s) => s.unique).map((s) => s.text.trim());

describe("diffHighlights", () => {
  it("identical texts have no unique words", () => {
    const r = diffHighlights(["The boy did it", "The boy did it"]);
    expect(uniq(r[0])).toEqual([]);
    expect(uniq(r[1])).toEqual([]);
  });
  it("marks the differing words in each text", () => {
    const r = diffHighlights(["The boy did", "The man did"]);
    expect(uniq(r[0])).toEqual(["boy"]);
    expect(uniq(r[1])).toEqual(["man"]);
    expect(r[0].map((s) => s.text).join("")).toBe("The boy did");
  });
  it("one text alone has no unique words", () => {
    const r = diffHighlights(["The boy did"]);
    expect(uniq(r[0])).toEqual([]);
  });
});
