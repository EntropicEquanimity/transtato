import type { Chapter, Novel, Paragraph } from "@/lib/ipc";

export interface PostPlan {
  title: string;
  slug: string | null;
  category: string | null;
  tags: string[];
  chapterType: string;
  chapterNumber: number;
  chapterPart: number | null;
  content: string;
  notes: string[];
}

export const DEFAULT_WP_SITE = "https://secondlifetranslations.com";

export function buildPostPlan(novel: Novel, chapter: Chapter, paragraphs: Paragraph[]): PostPlan {
  const notes: string[] = [];
  const part = chapter.part !== null && chapter.part >= 1 ? chapter.part : null;
  const en = chapter.titleEn.trim();
  let title = en ? `Chapter ${chapter.number}: ${en}` : `Chapter ${chapter.number}`;
  if (part !== null) title += ` (Part ${part})`;

  const acr = novel.acronym.trim().toLowerCase().replace(/\s+/g, "-");
  let slug: string | null = null;
  if (acr) {
    slug = `${acr}-chapter-${chapter.number}`;
    if (part !== null) slug += `-part-${part}`;
  } else {
    notes.push("Set the novel's acronym to fill in the slug.");
  }

  const category = novel.wpCategory.trim() || null;
  if (!category) notes.push("Set the novel's WordPress category to fill it in.");

  const content = paragraphs
    .map((p) => (p.draft ?? "").trim())
    .filter((d) => d !== "")
    .join("\n\n");

  return {
    title,
    slug,
    category,
    tags: novel.wpTags,
    chapterType: novel.chapterType || "Chapter",
    chapterNumber: chapter.number,
    chapterPart: part,
    content,
    notes,
  };
}
