function fillPatreon(title, bodyHtml) {
  var deadline = Date.now() + 15000;

  function findTitle() {
    var els = document.querySelectorAll('input, textarea');
    for (var i = 0; i < els.length; i++) {
      var hay = ((els[i].getAttribute('placeholder') || '') + ' ' + (els[i].getAttribute('aria-label') || '')).toLowerCase();
      if (hay.indexOf('title') !== -1) return els[i];
    }
    return null;
  }
  function findEditor() {
    return document.querySelector('[contenteditable="true"][role="textbox"]') ||
      document.querySelector('.ProseMirror[contenteditable="true"]') ||
      document.querySelector('[contenteditable="true"]');
  }
  function setTitle(el) {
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
    var e = findEditor();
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
