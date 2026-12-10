import type { Lang } from "@/lib/ipc";

/**
 * The part of a chapter's address that every chapter of the same book shares:
 * the address minus its last path segment. A query is kept only for book ids
 * (e.g. JJWXC's `novelid=`).
 */
export function bookPrefixFromUrl(url: string): string {
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return "";
  }
  const bookParams = [...u.searchParams.entries()].filter(([k]) => /novel|book/i.test(k));
  if (bookParams.length > 0) {
    const q = bookParams.map(([k, v]) => `${k}=${v}`).join("&");
    return `${u.origin}${u.pathname}?${q}`;
  }
  const segments = u.pathname.split("/").filter(Boolean);
  segments.pop();
  return `${u.origin}/${segments.map((s) => `${s}/`).join("")}`;
}

/** A short site name from an address: `www.qidian.com` → `qidian.com`. */
export function siteFromUrl(url: string): string {
  try {
    return new URL(url).hostname.replace(/^(www|m)\./, "");
  } catch {
    return "";
  }
}

const CHAPTER_RE = /第\s*[0-9零〇一二三四五六七八九十百千两]+\s*[章话話节節回卷]|chapter\s*\d+|^\d+$/i;

/**
 * Guesses the novel's title from the browser tab title, e.g.
 * "第十三章 山门_问道无声_起点中文网" → "问道无声".
 */
export function novelTitleFromPage(pageTitle: string, chapterTitle = ""): string {
  const parts = pageTitle
    .split(/\s*[_|｜—–]\s*|\s+-\s+/)
    .map((p) => p.trim())
    .filter(Boolean);
  const rest = parts.filter((p) => !CHAPTER_RE.test(p) && p !== chapterTitle.trim());
  if (rest.length >= 2) rest.pop(); // the last part is usually the site's name
  return rest[0] ?? parts[0] ?? "";
}

/** Japanese if there is kana, Korean if there is hangul, else Chinese. */
export function guessLang(text: string): Lang {
  const kana = (text.match(/[぀-ヿ]/g) ?? []).length;
  const hangul = (text.match(/[가-힯]/g) ?? []).length;
  const cjk = (text.match(/[一-鿿]/g) ?? []).length;
  if (hangul > kana + cjk) return "ko";
  if (kana > 0 && kana * 20 > kana + cjk) return "ja";
  return "zh";
}
