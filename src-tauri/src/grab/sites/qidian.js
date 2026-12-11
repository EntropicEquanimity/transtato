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

function paragraphText(p) {
  return ttClean(ttStripComments(p.cloneNode(true)).textContent);
}

return {
  extract: function () {
    var root = ttFirst(CONTENT);
    if (!root) return null;
    var ps = root.querySelectorAll('p');
    if (ps.length < 3) return null;
    var paragraphs = [];
    for (var i = 0; i < ps.length; i++) {
      var t = paragraphText(ps[i]);
      if (t) paragraphs.push(t);
    }
    var titleEl = ttFirst(TITLE);
    return {
      title: titleEl ? ttClean(titleEl.textContent) : document.title,
      paragraphs: paragraphs,
      nextUrl: null
    };
  }
};
