(function () {
  var result;
  try {
    var nextUrl = null;
    var anchors = document.querySelectorAll('a');
    for (var i = 0; i < anchors.length; i++) {
      if (/下一章|下一页|下一頁|next/i.test(anchors[i].textContent || '')) {
        try { nextUrl = new URL(anchors[i].getAttribute('href') || '', location.href).href; } catch (e) { nextUrl = null; }
        if (nextUrl) break;
      }
    }
    var clone = document.cloneNode(true);
    // Only strip comment widgets INSIDE paragraphs: matching containers here once removed the whole chapter.
    var junk = clone.querySelectorAll('p *');
    for (var k = junk.length - 1; k >= 0; k--) {
      var el = junk[k];
      var sig = (typeof el.className === 'string' ? el.className : '') + ' ' + (el.id || '');
      if (/review|comment|duanping|segment-comment|para-comment/i.test(sig) && el.parentNode) el.parentNode.removeChild(el);
    }
    var numLeaves = clone.querySelectorAll('p *');
    for (var m = numLeaves.length - 1; m >= 0; m--) {
      var leaf = numLeaves[m];
      if (leaf.children.length === 0 && /^\s*\d+\s*$/.test(leaf.textContent || '') && leaf.parentNode) leaf.parentNode.removeChild(leaf);
    }
    var article = new Readability(clone).parse();
    var paragraphs = [];
    var title = document.title;
    if (article) {
      title = article.title || title;
      var html = String(article.content || '').replace(/<br\s*\/?>/gi, '</p><p>');
      var doc = new DOMParser().parseFromString(html, 'text/html');
      var ps = doc.querySelectorAll('p');
      if (ps.length === 0) {
        paragraphs = String(article.textContent || '').split(/\n+/);
      } else {
        for (var j = 0; j < ps.length; j++) paragraphs.push(ps[j].textContent || '');
      }
      paragraphs = paragraphs.map(function (t) { return t.trim(); }).filter(function (t) { return t.length > 0; });
    }
    result = { url: location.href, title: title, paragraphs: paragraphs, nextUrl: nextUrl };
  } catch (err) {
    console.log('[transtato] extract failed', err);
    return;
  }
  function fallback() {
    console.log('[transtato] grab path: navigation fallback');
    location.href = 'transtato-grab://' + encodeURIComponent(JSON.stringify(result));
  }
  var internals = window.__TAURI_INTERNALS__;
  if (!internals || typeof internals.invoke !== 'function') {
    fallback();
    return;
  }
  internals.invoke('grab_result', { result: result }).then(
    function () { console.log('[transtato] grab path: IPC'); },
    function (e) { console.log('[transtato] IPC rejected', e); fallback(); }
  );
})();
