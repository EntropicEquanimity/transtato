import type { DraftInput, Paragraph, TranslationErrorKind, TranslationEvent } from "@/lib/ipc";
import { quickTranslate } from "./quickTranslate";

const para = (id: number, draft: string | null = null): Paragraph => ({
  id, chapterId: 1, rawVersion: 1, idx: id, text: `src ${id}`, draft, staleDraft: false,
});

function harness(
  opts: {
    failIds?: number[];
    onTranslateCall?: (ids: number[]) => void;
    failWhen?: (ids: number[]) => { kind: TranslationErrorKind; message: string } | null;
  } = {},
) {
  let cb: (e: TranslationEvent) => void = () => {};
  const calls: number[][] = [];
  const saved: DraftInput[][] = [];
  const translate = vi.fn(async (ids: number[], engines: string[]) => {
    calls.push(ids);
    opts.onTranslateCall?.(ids);
    const err = opts.failWhen?.(ids);
    if (err) {
      for (const id of ids) cb({ engineId: engines[0], paragraphId: id, error: err });
      return;
    }
    for (const id of ids) {
      if (opts.failIds?.includes(id)) {
        cb({ engineId: engines[0], paragraphId: id, error: { kind: "network", message: "x" } });
      } else {
        cb({ engineId: engines[0], paragraphId: id, text: `T${id}` });
      }
    }
  });
  const onTranslation = vi.fn(async (f: (e: TranslationEvent) => void) => {
    cb = f;
    return () => {};
  });
  const saveDrafts = vi.fn(async (d: DraftInput[], _onlyEmpty?: boolean) => {
    saved.push(d);
  });
  return { translate, onTranslation, saveDrafts, calls, saved };
}

const run = (h: ReturnType<typeof harness>, paragraphs: Paragraph[], signal = new AbortController().signal) =>
  quickTranslate({
    paragraphs,
    engineId: "deepl",
    translate: h.translate as never,
    onTranslation: h.onTranslation as never,
    saveDrafts: h.saveDrafts as never,
    signal,
    onProgress: () => {},
  });

describe("quickTranslate", () => {
  it("skips paragraphs that have drafts", async () => {
    const h = harness();
    const r = await run(h, [para(1, "mine"), para(2), para(3, "also mine"), para(4)]);
    expect(h.calls).toEqual([[2, 4]]);
    expect(h.saved.flat().map((d) => d.paragraphId)).toEqual([2, 4]);
    expect(r).toEqual({ done: 2, failed: 0 });
  });

  it("saves with onlyEmpty so drafts typed during the run survive", async () => {
    const h = harness();
    await run(h, [para(1)]);
    expect(h.saveDrafts).toHaveBeenCalledWith(expect.any(Array), true);
  });

  it("saves each result with the engine as its source", async () => {
    const h = harness();
    await run(h, [para(1)]);
    expect(h.saved).toEqual([[{ paragraphId: 1, text: "T1", sourceEngine: "deepl" }]]);
  });

  it("batches of 20", async () => {
    const h = harness();
    const r = await run(h, Array.from({ length: 45 }, (_, i) => para(i + 1)));
    expect(h.calls.map((c) => c.length)).toEqual([20, 20, 5]);
    expect(r.done).toBe(45);
  });

  it("abort stops after the current batch", async () => {
    const ctl = new AbortController();
    const h = harness({ onTranslateCall: () => ctl.abort() });
    const r = await run(h, Array.from({ length: 45 }, (_, i) => para(i + 1)), ctl.signal);
    expect(h.calls).toHaveLength(1);
    expect(r).toEqual({ done: 20, failed: 0 });
  });

  it("failed paragraphs are counted, not saved", async () => {
    const h = harness({ failIds: [2] });
    const r = await run(h, [para(1), para(2), para(3)]);
    expect(h.saved.flat().map((d) => d.paragraphId)).toEqual([1, 3]);
    expect(r).toMatchObject({ done: 2, failed: 1 });
  });

  it("reports progress", async () => {
    const h = harness();
    const seen: [number, number][] = [];
    await quickTranslate({
      paragraphs: Array.from({ length: 25 }, (_, i) => para(i + 1)),
      engineId: "deepl",
      translate: h.translate as never,
      onTranslation: h.onTranslation as never,
      saveDrafts: h.saveDrafts as never,
      signal: new AbortController().signal,
      onProgress: (d, t) => seen.push([d, t]),
    });
    expect(seen).toEqual([[20, 25], [25, 25]]);
  });

  it("retries a failed batch in smaller pieces until everything has a draft", async () => {
    const h = harness({
      failWhen: (ids) =>
        ids.length > 1 ? { kind: "badResponse", message: "expected 20 results, got 19" } : null,
    });
    const paras = Array.from({ length: 20 }, (_, i) => para(i + 1));
    const r = await run(h, paras);
    expect(r).toEqual({ done: 20, failed: 0 });
    expect(h.saved.flat().map((d) => d.paragraphId).sort((a, b) => a - b)).toEqual(paras.map((p) => p.id));
    expect(h.calls.map((c) => c.length)).toEqual([20, 5, 5, 5, 5, ...Array(20).fill(1)]);
  });

  it("does not retry when the engine is blocked, and reports why", async () => {
    const h = harness({ failWhen: () => ({ kind: "blocked", message: "blocked" }) });
    const r = await run(h, Array.from({ length: 45 }, (_, i) => para(i + 1)));
    expect(h.calls).toHaveLength(1);
    expect(r.done).toBe(0);
    expect(r.failed).toBe(20);
    expect(r.reason).toMatch(/limiting requests/);
  });

  it("stops retrying when aborted", async () => {
    const ctl = new AbortController();
    const h = harness({
      failWhen: (ids) => (ids.length > 5 ? { kind: "badResponse", message: "mismatch" } : null),
      onTranslateCall: (ids) => {
        if (ids.length === 5) ctl.abort();
      },
    });
    const r = await run(h, Array.from({ length: 20 }, (_, i) => para(i + 1)), ctl.signal);
    expect(h.calls.map((c) => c.length)).toEqual([20, 5]);
    expect(r.done).toBe(5);
    expect(r.failed).toBe(15);
  });
});
