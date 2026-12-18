import { describe, expect, it } from "vitest";
import type { Chapter, Novel, Paragraph } from "@/lib/ipc";
import { buildPostPlan } from "./post";

const novel = {
  id: 1, titleSrc: "", titleEn: "N", sourceLang: "zh", site: "", bookUrlPrefix: null, updatedAt: "",
  status: "inprogress", acronym: "tcsay", wpCategory: "TCSAY", wpTags: ["a"], chapterType: "Chapter",
} as unknown as Novel;
const chapter: Chapter = {
  id: 1, novelId: 1, number: 118, titleSrc: "", titleEn: "Parents' Extra Chapter", url: null,
  status: "raw", rawVersion: 1, updatedAt: "", part: 1, kind: "chapter",
};
const para = (draft: string | null, idx = 0): Paragraph => ({
  id: idx, chapterId: 1, rawVersion: 1, idx, text: "x", draft, staleDraft: false,
});

describe("buildPostPlan", () => {
  it("title with part", () => {
    expect(buildPostPlan(novel, chapter, []).title).toBe("Chapter 118: Parents' Extra Chapter (Part 1)");
  });
  it("title without English title", () => {
    expect(buildPostPlan(novel, { ...chapter, titleEn: "", part: null }, []).title).toBe("Chapter 118");
  });
  it("slug with part", () => {
    expect(buildPostPlan(novel, chapter, []).slug).toBe("tcsay-chapter-118-part-1");
  });
  it("slug lowercases and hyphenates acronym", () => {
    expect(buildPostPlan({ ...novel, acronym: " TC SAY " }, { ...chapter, number: 5, part: null }, []).slug).toBe(
      "tc-say-chapter-5"
    );
  });
  it("no acronym gives null slug and a note", () => {
    const p = buildPostPlan({ ...novel, acronym: " " }, chapter, []);
    expect(p.slug).toBeNull();
    expect(p.notes).toContain("Set the novel's acronym to fill in the slug.");
  });
  it("notes a missing category", () => {
    const p = buildPostPlan({ ...novel, wpCategory: "" }, chapter, []);
    expect(p.category).toBeNull();
    expect(p.notes).toContain("Set the novel's WordPress category to fill it in.");
  });
  it("part 0 means no part", () => {
    const p = buildPostPlan(novel, { ...chapter, part: 0 }, []);
    expect(p.chapterPart).toBeNull();
    expect(p.title).toBe("Chapter 118: Parents' Extra Chapter");
    expect(p.slug).toBe("tcsay-chapter-118");
  });
  it("content skips empty drafts", () => {
    const p = buildPostPlan(novel, chapter, [para("One", 0), para(null, 1), para("  ", 2), para("Two", 3)]);
    expect(p.content).toBe("One\n\nTwo");
  });

  describe("summary", () => {
    const summary: Chapter = { ...chapter, number: 0, part: null, titleEn: "", kind: "summary" };
    it("title and slug have no chapter number", () => {
      const p = buildPostPlan(novel, summary, [para("Hello")]);
      expect(p.title).toBe("Summary");
      expect(p.slug).toBe("tcsay-summary");
      expect(p.chapterNumber).toBeNull();
      expect(p.chapterPart).toBeNull();
      expect(p.content).toBe("Hello");
    });
    it("uses the English title when set", () => {
      expect(buildPostPlan(novel, { ...summary, titleEn: "The story" }, []).title).toBe("Summary: The story");
    });
    it("still notes a missing acronym and category", () => {
      const p = buildPostPlan({ ...novel, acronym: "", wpCategory: "" }, summary, []);
      expect(p.slug).toBeNull();
      expect(p.notes).toContain("Set the novel's acronym to fill in the slug.");
      expect(p.notes).toContain("Set the novel's WordPress category to fill it in.");
    });
  });
});
