// Shared helpers for grab scripts: placed before the per-site helper by grab::build_script,
// so they are in scope for the site helper and for extract.js.
// Trims whitespace, including the ideographic space.
function ttClean(s) {
  return String(s == null ? '' : s).replace(/^[\s　]+|[\s　]+$/g, '');
}

// The first element matching any of the selectors, in order.
function ttFirst(selectors) {
  for (var i = 0; i < selectors.length; i++) {
    var el = document.querySelector(selectors[i]);
    if (el) return el;
  }
  return null;
}

// Removes comment widgets (class/id naming a review, comment or bubble, or a leaf element
// holding only a number) from `root`, which should be a clone. Returns `root`.
function ttStripComments(root) {
  var kids = root.querySelectorAll('*');
  for (var i = kids.length - 1; i >= 0; i--) {
    var el = kids[i];
    var sig = (typeof el.className === 'string' ? el.className : '') + ' ' + (el.id || '');
    var numeric = el.children.length === 0 && /^\s*\d+\s*$/.test(el.textContent || '');
    if ((/review|comment|duanping|para|bubble/i.test(sig) || numeric) && el.parentNode) el.parentNode.removeChild(el);
  }
  return root;
}
