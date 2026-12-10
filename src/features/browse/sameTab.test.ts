import { afterEach, describe, expect, it, vi } from "vitest";
import src from "../../../src-tauri/src/browser/same_tab.js?raw";

// Each run adds a document listener; a fresh document per test keeps them apart.
function load(hostname: string) {
  const doc = document.implementation.createHTMLDocument("t");
  const loc = { hostname, assign: vi.fn() };
  new Function("location", "document", src)(loc, doc);
  return { doc, loc };
}

function link(doc: Document, attrs: Record<string, string>) {
  const a = doc.createElement("a");
  for (const [k, v] of Object.entries(attrs)) a.setAttribute(k, v);
  const span = doc.createElement("span");
  a.appendChild(span);
  doc.body.appendChild(a);
  return span;
}

function click(el: Element, init: MouseEventInit = {}) {
  const e = new MouseEvent("click", { bubbles: true, cancelable: true, button: 0, ...init });
  el.dispatchEvent(e);
  return e;
}

afterEach(() => vi.restoreAllMocks());

describe("same_tab.js", () => {
  it("opens a new-tab link in place on qidian.com", () => {
    const { doc, loc } = load("www.qidian.com");
    const e = click(link(doc, { href: "https://www.qidian.com/chapter/1/2/", target: "_blank" }));
    expect(loc.assign).toHaveBeenCalledWith("https://www.qidian.com/chapter/1/2/");
    expect(e.defaultPrevented).toBe(true);
  });

  it("leaves other sites, same-tab links, modified clicks and non-web links alone", () => {
    const other = load("example.com");
    click(link(other.doc, { href: "https://example.com/a", target: "_blank" }));
    expect(other.loc.assign).not.toHaveBeenCalled();

    const { doc, loc } = load("book.qidian.com");
    click(link(doc, { href: "https://book.qidian.com/a" }));
    click(link(doc, { href: "https://book.qidian.com/b", target: "_blank" }), { ctrlKey: true });
    click(link(doc, { href: "javascript:void(0)", target: "_blank" }));
    expect(loc.assign).not.toHaveBeenCalled();
  });

  it("does not match look-alike hosts", () => {
    const { doc, loc } = load("notqidian.com");
    click(link(doc, { href: "https://notqidian.com/a", target: "_blank" }));
    expect(loc.assign).not.toHaveBeenCalled();
  });
});
