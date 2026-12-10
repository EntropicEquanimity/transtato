// Transtato chapter extractor. Runs inside the built-in browser, wrapped by grab::build_script
// together with Readability (`Readability`) and an optional per-site helper (`__site`).
// It reads only the page's text and links, and reports through the `grab_result` command.
(function () {
  var NEXT_PATTERNS = [
    /^\s*下一章/, /^\s*下一[页頁]/, /^\s*下一[话話节節]/,
    /^\s*次へ/, /^\s*次の(話|エピソード)/,
    /^\s*다음\s*화/, /^\s*다음/,
    /^\s*next\s*chapter/i, /^\s*next\b/i
  ];

  function findNextUrl() {
    var anchors = document.querySelectorAll('a[href]');
    for (var p = 0; p < NEXT_PATTERNS.length; p++) {
      for (var i = 0; i < anchors.length; i++) {
        var a = anchors[i];
        var label = (a.textContent || a.getAttribute('title') || '').trim();
        if (!label || label.length > 30 || !NEXT_PATTERNS[p].test(label)) continue;
        var href = a.getAttribute('href') || '';
        if (/^\s*(javascript:|#)/i.test(href)) continue;
        try {
          var u = new URL(href, location.href);
          if (u.protocol === 'https:' || u.protocol === 'http:') return u.href;
        } catch (e) { /* skip */ }
      }
    }
    return null;
  }

  function clean(list) {
    var out = [];
    for (var i = 0; i < list.length; i++) {
      var t = String(list[i] == null ? '' : list[i]).replace(/ /g, ' ').trim();
      if (t) out.push(t);
    }
    return out;
  }

  function generic() {
    var clone = document.cloneNode(true);
    // Only strip comment widgets INSIDE paragraphs: matching containers once removed the whole chapter.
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
    }
    return { title: title, paragraphs: clean(paragraphs) };
  }

  var result;
  try {
    var picked = null;
    if (typeof __site !== 'undefined' && __site && typeof __site.extract === 'function') {
      try { picked = __site.extract(); } catch (e) { picked = null; }
    }
    if (picked && picked.paragraphs && clean(picked.paragraphs).length > 0) {
      picked = { title: picked.title || document.title, paragraphs: clean(picked.paragraphs), nextUrl: picked.nextUrl || null };
    } else {
      picked = generic();
      picked.nextUrl = null;
    }
    result = {
      url: location.href,
      title: String(picked.title || document.title || '').trim(),
      paragraphs: picked.paragraphs,
      nextUrl: picked.nextUrl || findNextUrl()
    };
  } catch (err) {
    console.log('[transtato] extract failed', err);
    result = { url: location.href, title: document.title || '', paragraphs: [], nextUrl: null };
  }

  var internals = window.__TAURI_INTERNALS__;
  if (!internals || typeof internals.invoke !== 'function') {
    console.log('[transtato] this page cannot report a grab (not https?)');
    return;
  }
  internals.invoke('grab_result', { result: result }).then(
    function () {},
    function (e) { console.log('[transtato] grab_result refused', e); }
  );
})();
