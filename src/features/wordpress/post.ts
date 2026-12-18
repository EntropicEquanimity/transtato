import type { Chapter, Novel, Paragraph } from "@/lib/ipc";

/** What happens when the post is created: open it unsaved, or save a draft (and maybe open it). */
export type PostMode = "open" | "draft" | "draftOpen";

export const POST_MODE_KEY = "wpPostMode";

export function isPostMode(v: unknown): v is PostMode {
  return v === "open" || v === "draft" || v === "draftOpen";
}

export interface PostPlan {
  title: string;
  slug: string | null;
  category: string | null;
  tags: string[];
  chapterType: string;
  /** Null for a summary, which has no chapter number. */
  chapterNumber: number | null;
  chapterPart: number | null;
  content: string;
  notes: string[];
  /** Left out means "open". */
  mode?: PostMode;
}

export const DEFAULT_WP_SITE = "https://secondlifetranslations.com";

export function buildPostPlan(novel: Novel, chapter: Chapter, paragraphs: Paragraph[]): PostPlan {
  const notes: string[] = [];
  const isSummary = chapter.kind === "summary";
  const part = !isSummary && chapter.part !== null && chapter.part >= 1 ? chapter.part : null;
  const en = chapter.titleEn.trim();
  let title: string;
  if (isSummary) {
    title = en ? `Summary: ${en}` : "Summary";
  } else {
    title = en ? `Chapter ${chapter.number}: ${en}` : `Chapter ${chapter.number}`;
    if (part !== null) title += ` (Part ${part})`;
  }

  const acr = novel.acronym.trim().toLowerCase().replace(/\s+/g, "-");
  let slug: string | null = null;
  if (acr) {
    slug = isSummary ? `${acr}-summary` : `${acr}-chapter-${chapter.number}`;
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
    chapterNumber: isSummary ? null : chapter.number,
    chapterPart: part,
    content,
    notes,
  };
}
