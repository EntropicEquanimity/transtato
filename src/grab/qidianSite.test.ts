// The Qidian grab helper (src-tauri/src/grab/sites/qidian.js) run against sample markup.
import { describe, expect, it } from "vitest";
import prelude from "../../src-tauri/src/grab/sites/prelude.js?raw";
import helper from "../../src-tauri/src/grab/sites/qidian.js?raw";

type Site = { extract: () => { title: string; paragraphs: string[]; nextUrl: null } | null } | null;
const load = (): Site => new Function(`${prelude}
${helper}`)() as Site;

describe("Qidian grab helper", () => {
  it("keeps the paragraph text and drops comment counters", () => {
    document.body.innerHTML = `<h1 class="title">第一章</h1><main class="content">
      <p>山门前。<span class="review">12</span></p>
      <p>雪落下。<span class="count">3</span></p>
      <p>他走了。</p></main>`;
    const r = load()!.extract()!;
    expect(r.title).toBe("第一章");
    expect(r.paragraphs).toEqual(["山门前。", "雪落下。", "他走了。"]);
  });

  it("falls back to the generic extractor on other pages", () => {
    document.body.innerHTML = "<div>nothing here</div>";
    expect(load()!.extract()).toBeNull();
  });
});
