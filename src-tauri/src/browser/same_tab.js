// Runs in the built-in browser before each page's own scripts.
// On qidian.com, left-clicks on new-tab links do nothing in the app (middle-click works).
// Open such links in the same view instead, before the site's own click handlers run.
(function () {
  var host = location.hostname;
  if (!/(^|\.)qidian\.com$/.test(host)) return;
  document.addEventListener(
    'click',
    function (e) {
      if (e.button !== 0 || e.ctrlKey || e.shiftKey || e.metaKey || e.altKey || e.defaultPrevented) return;
      var a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
      if (!a) return;
      var target = (a.getAttribute('target') || '').toLowerCase();
      if (target !== '_blank' && target !== '_new') return;
      var href = a.href;
      if (!/^https?:/i.test(href)) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      location.assign(href);
    },
    true
  );
})();
