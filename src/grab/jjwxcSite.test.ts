// The JJWXC grab helper (src-tauri/src/grab/sites/jjwxc.js) run against the page's live markup.
import { describe, expect, it, beforeEach } from "vitest";
import prelude from "../../src-tauri/src/grab/sites/prelude.js?raw";
import helper from "../../src-tauri/src/grab/sites/jjwxc.js?raw";

type Site = { extract: () => { title: string; paragraphs: string[]; nextUrl: null } | null } | null;
const load = (): Site => new Function(`${prelude}
${helper}`)() as Site;

const para = (id: number, text: string, count: number) =>
  `<span class="onebook_paragraph_comment_anchor" data-paragraph-id="${id}"><span class="onebook_paragraph_comment_text">\n　　${text}</span>` +
  `<span class="onebook_paragraph_comment_bubble_mount"><span class="onebook_paragraph_comment_bubble">${count}</span></span></span><br><br>`;

describe("JJWXC grab helper", () => {
  beforeEach(() => {
    document.title = "《第九农学基地》红刺北　^第1章^ 最新更新:2026-06-29 22:40:38 晋江文学城";
  });

  it("keeps the paragraph text and drops the comment counts", () => {
    document.body.innerHTML = `<div class="novelbody"><h2>第 1 章</h2><div id="paragraph_comment_content">${
      para(1, "——谁没关灯？", 244) + para(2, "赵离浓闭着眼。", 31) + para(3, "……这不是寝室的灯。", 1)
    }</div></div>`;
    const r = load()!.extract()!;
    expect(r.title).toBe("第 1 章");
    expect(r.paragraphs).toEqual(["——谁没关灯？", "赵离浓闭着眼。", "……这不是寝室的灯。"]);
  });

  it("reads plain <br> text before the comment script has run", () => {
    document.body.innerHTML = `<h2>第 2 章</h2><div id="paragraph_comment_content">　　一。<br><br>　　二。<br><br>　　三。</div>`;
    expect(load()!.extract()!.paragraphs).toEqual(["一。", "二。", "三。"]);
  });

  it("falls back to the generic extractor on other pages", () => {
    document.body.innerHTML = "<p>nothing here</p>";
    expect(load()!.extract()).toBeNull();
  });
});
