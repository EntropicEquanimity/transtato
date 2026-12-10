function fillPatreon(title, bodyHtml) {
  var deadline = Date.now() + 15000;

  if (!/<[a-z][\s\S]*>/i.test(bodyHtml)) {
    bodyHtml = bodyHtml.split(/\n+/).filter(function (l) { return l.trim(); })
      .map(function (l) { var d = document.createElement('p'); d.textContent = l; return d.outerHTML; }).join('');
  }
  function hint(el) {
    return ((el.getAttribute('placeholder') || '') + ' ' + (el.getAttribute('aria-label') || '') + ' ' +
      (el.getAttribute('data-placeholder') || '') + ' ' + (el.getAttribute('name') || '')).toLowerCase();
  }
  function findTitle() {
    var els = document.querySelectorAll('input, textarea, [contenteditable="true"], [data-placeholder]');
    for (var i = 0; i < els.length; i++) {
      if (hint(els[i]).indexOf('title') !== -1) {
        var el = els[i];
        if (!el.isContentEditable && el.tagName !== 'INPUT' && el.tagName !== 'TEXTAREA') {
          el = el.closest('[contenteditable="true"]') || el.querySelector('[contenteditable="true"]') || el;
        }
        return el;
      }
    }
    return null;
  }
  function findEditor(titleEl) {
    var all = document.querySelectorAll('[contenteditable="true"]');
    for (var i = 0; i < all.length; i++) {
      if (titleEl && (all[i] === titleEl || all[i].contains(titleEl) || titleEl.contains(all[i]))) continue;
      return all[i];
    }
    return null;
  }
  function setTitle(el) {
    if (el.isContentEditable) {
      el.focus();
      document.execCommand('selectAll', false);
      document.execCommand('insertText', false, title);
      return;
    }
    var proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    var setter = Object.getOwnPropertyDescriptor(proto, 'value').set;
    el.focus();
    setter.call(el, title);
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }
  function insertBody(editor) {
    var tmp = document.createElement('div');
    tmp.innerHTML = bodyHtml;
    var plain = tmp.textContent || '';
    editor.focus();
    var dt = new DataTransfer();
    dt.setData('text/html', bodyHtml);
    dt.setData('text/plain', plain);
    editor.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
    setTimeout(function () {
      if ((editor.textContent || '').trim().length === 0) {
        editor.focus();
        var ok = document.execCommand('insertHTML', false, bodyHtml);
        console.log('[transtato] fill: paste ignored, execCommand insertHTML ->', ok);
      } else {
        console.log('[transtato] fill: body inserted via paste event');
      }
    }, 300);
  }
  function tick() {
    var t = findTitle();
    var e = findEditor(t);
    if (t && e) {
      setTitle(t);
      insertBody(e);
      console.log('[transtato] fill: done (not published)');
      return;
    }
    if (Date.now() > deadline) {
      console.log('[transtato] fill: gave up; title field', !!t, 'editor', !!e);
      return;
    }
    setTimeout(tick, 500);
  }
  tick();
}
