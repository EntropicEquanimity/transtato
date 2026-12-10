// Qidian (qidian.com) helper: the body of a function that returns { extract } or null.
// extract() returns { title, paragraphs, nextUrl } or null to fall back to the generic extractor.
// Qidian puts paragraph-comment counters inside each <p>; those are dropped here.
// Selectors are best effort and need checking against live pages (see Task 14).
var CONTENT = [
  'main.content',
  '.read-content',
  '#reader-content .content',
  '[class*="chapter-content"]',
  'main'
];
var TITLE = ['h1.title', '.chapter-name', '.title-text', 'h1'];

function first(selectors) {
  for (var i = 0; i < selectors.length; i++) {
    var el = document.querySelector(selectors[i]);
    if (el) return el;
  }
  return null;
}

function paragraphText(p) {
  var c = p.cloneNode(true);
  var kids = c.querySelectorAll('*');
  for (var i = kids.length - 1; i >= 0; i--) {
    var el = kids[i];
    var sig = (typeof el.className === 'string' ? el.className : '') + ' ' + (el.id || '');
    var numeric = el.children.length === 0 && /^\s*\d+\s*$/.test(el.textContent || '');
    if ((/review|comment|duanping|para/i.test(sig) || numeric) && el.parentNode) el.parentNode.removeChild(el);
  }
  return (c.textContent || '').trim();
}

return {
  extract: function () {
    var root = first(CONTENT);
    if (!root) return null;
    var ps = root.querySelectorAll('p');
    if (ps.length < 3) return null;
    var paragraphs = [];
    for (var i = 0; i < ps.length; i++) {
      var t = paragraphText(ps[i]);
      if (t) paragraphs.push(t);
    }
    var titleEl = first(TITLE);
    return {
      title: titleEl ? (titleEl.textContent || '').trim() : document.title,
      paragraphs: paragraphs,
      nextUrl: null
    };
  }
};
