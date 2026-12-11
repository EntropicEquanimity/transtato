import { buildGlossaryPattern, splitByGlossary } from "./highlight";

const t = (...forms: string[]) => forms.map((f) => ({ forms: [f] }));

describe("glossary highlighting", () => {
  it("returns null without terms", () => {
    expect(buildGlossaryPattern([])).toBeNull();
    expect(splitByGlossary("林凡说", null)).toEqual([{ text: "林凡说" }]);
  });

  it("splits into plain and matched segments", () => {
    const segs = splitByGlossary("林凡说话", buildGlossaryPattern(t("林凡")));
    expect(segs).toEqual([{ text: "林凡", term: "林凡" }, { text: "说话" }]);
  });

  it("prefers the longest term", () => {
    const p = buildGlossaryPattern(t("青云", "青云宗"));
    expect(splitByGlossary("入青云宗，青云", p)).toEqual([
      { text: "入" },
      { text: "青云宗", term: "青云宗" },
      { text: "，" },
      { text: "青云", term: "青云" },
    ]);
  });

  it("escapes regex characters", () => {
    const p = buildGlossaryPattern(t("a.b", "(x)+"));
    expect(splitByGlossary("a.b axb (x)+", p).filter((s) => s.term).map((s) => s.text)).toEqual(["a.b", "(x)+"]);
  });

  it("highlights every form of a term, Traditional and Simplified", () => {
    const p = buildGlossaryPattern([{ forms: ["青雲宗", "青云宗"] }]);
    expect(splitByGlossary("青雲宗和青云宗", p).filter((s) => s.term).map((s) => s.text)).toEqual(["青雲宗", "青云宗"]);
  });

  it("is reusable across calls", () => {
    const p = buildGlossaryPattern(t("林凡"));
    expect(splitByGlossary("林凡", p)).toHaveLength(1);
    expect(splitByGlossary("林凡", p)).toHaveLength(1);
  });
});
