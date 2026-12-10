import type { DraftInput, Paragraph, TranslationEvent } from "@/lib/ipc";
import type { saveDrafts, translate, onTranslation } from "@/lib/ipc";

export const BATCH_SIZE = 20;
const BATCH_TIMEOUT_MS = 120_000;

/**
 * Translate every paragraph that has no draft with one engine, a batch at a time,
 * and save the results as drafts. Existing drafts are never touched. When the signal
 * is aborted it stops after the batch in flight.
 */
export async function quickTranslate(opts: {
  paragraphs: Paragraph[];
  engineId: string;
  translate: typeof translate;
  onTranslation: typeof onTranslation;
  saveDrafts: typeof saveDrafts;
  signal: AbortSignal;
  onProgress: (done: number, total: number) => void;
}): Promise<{ done: number; failed: number }> {
  const { engineId, signal } = opts;
  const targets = opts.paragraphs.filter((p) => p.draft === null || p.draft === "");
  const total = targets.length;
  let done = 0;
  let failed = 0;
  let processed = 0;

  // The events for the batch in flight.
  let wanted = new Set<number>();
  let got = new Map<number, TranslationEvent>();
  const waker: { fn: (() => void) | null } = { fn: null };
  const off = await opts.onTranslation((e) => {
    if (e.engineId !== engineId || !wanted.has(e.paragraphId)) return;
    got.set(e.paragraphId, e);
    if (got.size >= wanted.size) waker.fn?.();
  });

  try {
    for (let i = 0; i < targets.length; i += BATCH_SIZE) {
      if (signal.aborted) break;
      const batch = targets.slice(i, i + BATCH_SIZE);
      const ids = batch.map((p) => p.id);
      wanted = new Set(ids);
      got = new Map();

      const finished = new Promise<void>((resolve) => {
        const timer = setTimeout(resolve, BATCH_TIMEOUT_MS);
        waker.fn = () => {
          clearTimeout(timer);
          resolve();
        };
      });
      try {
        await opts.translate(ids, [engineId]);
        if (got.size < wanted.size) await finished;
        else waker.fn?.();
      } catch {
        waker.fn?.();
        failed += batch.length;
        processed += batch.length;
        opts.onProgress(processed, total);
        continue;
      }

      const drafts: DraftInput[] = [];
      for (const p of batch) {
        const e = got.get(p.id);
        if (e && !e.error && e.text && e.text.trim()) {
          drafts.push({ paragraphId: p.id, text: e.text, sourceEngine: engineId });
        } else {
          failed += 1;
        }
      }
      if (drafts.length) {
        try {
          // Only fill empty paragraphs: the user may have typed one while this ran.
          await opts.saveDrafts(drafts, true);
          done += drafts.length;
        } catch {
          failed += drafts.length;
        }
      }
      processed += batch.length;
      opts.onProgress(processed, total);
    }
  } finally {
    off();
  }
  return { done, failed };
}
