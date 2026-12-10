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
    var article = new Readability(document.cloneNode(true)).parse();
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
