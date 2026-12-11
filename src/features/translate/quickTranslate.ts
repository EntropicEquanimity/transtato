import type { DraftInput, Paragraph, TranslationEvent } from "@/lib/ipc";
import type { saveDrafts, translate, onTranslation } from "@/lib/ipc";

export const BATCH_SIZE = 20;
const BATCH_TIMEOUT_MS = 120_000;
const RETRY_BATCH_SIZE = 5;

/** Error kinds where trying again right now is pointless. */
const NO_RETRY_KINDS = new Set(["blocked", "rateLimited", "quotaExceeded", "badKey", "needsSetup"]);

const REASONS: Record<string, string> = {
  blocked: "the translator is limiting requests",
  rateLimited: "the translator is busy",
  quotaExceeded: "the translator's allowance has run out",
  badKey: "the translator's key wasn't accepted",
  needsSetup: "the translator needs setting up",
  network: "the connection failed",
  badResponse: "the translator sent back something unexpected",
};

function reasonFor(kind: string | undefined, message: string | undefined): string | undefined {
  return (kind && REASONS[kind]) || message || undefined;
}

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
}): Promise<{ done: number; failed: number; reason?: string }> {
  const { engineId, signal } = opts;
  const targets = opts.paragraphs.filter((p) => p.draft === null || p.draft === "");
  const total = targets.length;
  let done = 0;
  let stop = false;
  // Why each paragraph last failed.
  const why = new Map<number, string | undefined>();

  // The events for the batch in flight.
  let wanted = new Set<number>();
  let got = new Map<number, TranslationEvent>();
  const waker: { fn: (() => void) | null } = { fn: null };
  const off = await opts.onTranslation((e) => {
    if (e.engineId !== engineId || !wanted.has(e.paragraphId)) return;
    got.set(e.paragraphId, e);
    if (got.size >= wanted.size) waker.fn?.();
  });

  /** Translate and save one batch. Returns the paragraphs that did not get a draft. */
  async function runBatch(batch: Paragraph[]): Promise<Paragraph[]> {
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
    } catch (err) {
      waker.fn?.();
      const e = err as { kind?: string; message?: string } | null;
      if (e?.kind && NO_RETRY_KINDS.has(e.kind)) stop = true;
      for (const p of batch) why.set(p.id, reasonFor(e?.kind, e?.message));
      return batch;
    }

    const drafts: DraftInput[] = [];
    let bad: Paragraph[] = [];
    for (const p of batch) {
      const e = got.get(p.id);
      if (e && !e.error && e.text && e.text.trim()) {
        drafts.push({ paragraphId: p.id, text: e.text, sourceEngine: engineId });
      } else {
        bad.push(p);
        if (e?.error) {
          if (NO_RETRY_KINDS.has(e.error.kind)) stop = true;
          why.set(p.id, reasonFor(e.error.kind, e.error.message));
        } else {
          why.set(p.id, "the translator returned nothing for some lines");
        }
      }
    }
    if (drafts.length) {
      try {
        // Only fill empty paragraphs: the user may have typed one while this ran.
        await opts.saveDrafts(drafts, true);
        done += drafts.length;
      } catch {
        bad = bad.concat(batch.filter((p) => drafts.some((d) => d.paragraphId === p.id)));
        for (const d of drafts) why.set(d.paragraphId, "the drafts couldn't be saved");
      }
    }
    return bad;
  }

  let failedList: Paragraph[] = [];
  try {
    let processed = 0;
    for (let i = 0; i < targets.length; i += BATCH_SIZE) {
      if (signal.aborted) break;
      const batch = targets.slice(i, i + BATCH_SIZE);
      failedList = failedList.concat(await runBatch(batch));
      processed += batch.length;
      opts.onProgress(processed, total);
      if (stop) break;
    }

    // A failed call can lose a whole batch (a line count mismatch, a hiccup): retry
    // the leftovers in small batches, then one by one.
    for (const size of [RETRY_BATCH_SIZE, 1]) {
      if (stop || signal.aborted || failedList.length === 0) break;
      const pending = failedList;
      failedList = [];
      for (let i = 0; i < pending.length; i += size) {
        if (stop || signal.aborted) {
          failedList = failedList.concat(pending.slice(i));
          break;
        }
        failedList = failedList.concat(await runBatch(pending.slice(i, i + size)));
      }
    }
  } finally {
    off();
  }
  // Paragraphs never tried (aborted or stopped early) are not counted as failures.
  const reason = failedList.length ? why.get(failedList[0].id) : undefined;
  return reason ? { done, failed: failedList.length, reason } : { done, failed: failedList.length };
}
