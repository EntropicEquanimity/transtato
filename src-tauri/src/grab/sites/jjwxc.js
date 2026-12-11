// JJWXC (jjwxc.net) helper: the body of a function that returns { extract } or null.
// extract() returns { title, paragraphs, nextUrl } or null to fall back to the generic extractor.
// JJWXC's scripts wrap each paragraph in a span holding the text plus a comment-count
// bubble ("244"); only the text spans are kept. The page title carries the novel, author
// and update time, so the chapter title comes from the <h2> ("第 1 章") instead.
function clean(s) {
  return String(s || '').replace(/^[\s　]+|[\s　]+$/g, '');
}

function fromTextSpans(root) {
  var spans = root.querySelectorAll('.onebook_paragraph_comment_text');
  var out = [];
  for (var i = 0; i < spans.length; i++) {
    var t = clean(spans[i].textContent);
    if (t) out.push(t);
  }
  return out;
}

// Before the comment script has run: plain text with <br> line breaks.
function fromPlainText(root) {
  var c = root.cloneNode(true);
  var junk = c.querySelectorAll('[class*="comment_bubble"], [class*="bubble_mount"], script, style');
  for (var i = junk.length - 1; i >= 0; i--) junk[i].parentNode.removeChild(junk[i]);
  var brs = c.querySelectorAll('br');
  for (var j = 0; j < brs.length; j++) brs[j].parentNode.replaceChild(document.createTextNode('\n'), brs[j]);
  return String(c.textContent || '').split(/\n+/).map(clean).filter(Boolean);
}

return {
  extract: function () {
    var root = document.getElementById('paragraph_comment_content');
    if (!root) return null;
    var paragraphs = fromTextSpans(root);
    if (paragraphs.length < 3) paragraphs = fromPlainText(root);
    if (paragraphs.length < 3) return null;
    var h2 = document.querySelector('.novelbody h2') || document.querySelector('h2');
    return {
      title: h2 ? clean(h2.textContent) : document.title,
      paragraphs: paragraphs,
      nextUrl: null
    };
  }
};
