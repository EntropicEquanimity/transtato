import { diffWords } from "diff";

export interface Segment {
  text: string;
  unique: boolean;
}

/**
 * For each text, split it into segments and mark the words that no other text
 * shares (word-level diff against every other text).
 */
export function diffHighlights(texts: string[]): Segment[][] {
  return texts.map((text, i) => {
    const mask: boolean[] = new Array(text.length).fill(texts.length > 1);
    texts.forEach((other, j) => {
      if (i === j) return;
      const removed: boolean[] = [];
      for (const part of diffWords(text, other)) {
        if (part.added) continue;
        const flag = !!part.removed;
        for (let k = 0; k < part.value.length; k++) removed.push(flag);
      }
      for (let k = 0; k < mask.length; k++) {
        if (!removed[k]) mask[k] = false;
      }
    });
    const segments: Segment[] = [];
    for (let k = 0; k < text.length; k++) {
      const last = segments[segments.length - 1];
      if (last && last.unique === mask[k]) last.text += text[k];
      else segments.push({ text: text[k], unique: mask[k] });
    }
    return segments;
  });
}
