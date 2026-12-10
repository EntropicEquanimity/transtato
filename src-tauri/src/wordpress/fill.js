// Fills a new WordPress post from a chapter. Evaluated inside the post-new.php page
// after `var __PLAN = {...};` (the plan as JSON). Only standard WordPress fields are
// filled here; it never saves or publishes. Reports through `wp_fill_result`.
(async function () {
  var plan = __PLAN;
  var filled = [];
  var missing = [];

  function report(loginNeeded) {
    var internals = window.__TAURI_INTERNALS__;
    if (!internals || typeof internals.invoke !== 'function') {
      console.log('[transtato] this page cannot report a fill (not https?)');
      return;
    }
    internals
      .invoke('wp_fill_result', { result: { filled: filled, missing: missing, loginNeeded: !!loginNeeded } })
      .then(function () {}, function (e) { console.log('[transtato] wp_fill_result refused', e); });
  }

  function sleep(ms) {
    return new Promise(function (r) { setTimeout(r, ms); });
  }

  function isLogin() {
    return /wp-login\.php/.test(location.pathname) || !!document.getElementById('loginform');
  }

  function editorReady() {
    try {
      return !!(window.wp && wp.data && wp.data.select('core/editor') && wp.data.dispatch('core/editor') &&
        wp.data.select('core/block-editor') && wp.blocks && wp.blocks.pasteHandler);
    } catch (e) {
      return false;
    }
  }

  function allFieldsMissing(reason) {
    var names = ['Title', 'Slug', 'Category', 'Tags', 'Content'];
    return names.map(function (n) { return n + ' (' + reason + ')'; });
  }

  // Wait up to 30 s for the editor; a login page ends the wait at once.
  var deadline = Date.now() + 30000;
  while (!editorReady()) {
    if (isLogin()) {
      missing = allFieldsMissing('log in first');
      report(true);
      return;
    }
    if (Date.now() > deadline) {
      missing = allFieldsMissing("the editor didn't load in 30 seconds");
      report(false);
      return;
    }
    await sleep(250);
  }

  var core = wp.data.select('core');
  var editor = wp.data.dispatch('core/editor');

  // Exact, case-insensitive name match only; never a fuzzy one.
  async function findTermId(taxonomy, name) {
    var query = { search: name, per_page: 100 };
    var args = ['taxonomy', taxonomy, query];
    var until = Date.now() + 10000;
    var records = core.getEntityRecords.apply(core, args);
    while (!core.hasFinishedResolution('getEntityRecords', args) && Date.now() < until) {
      await sleep(150);
      records = core.getEntityRecords.apply(core, args);
    }
    var wanted = name.trim().toLowerCase();
    var hit = (records || []).filter(function (r) {
      var n = String(r.name || '');
      // WordPress returns names HTML-escaped (e.g. &amp;).
      var d = document.createElement('textarea');
      d.innerHTML = n;
      return d.value.trim().toLowerCase() === wanted;
    })[0];
    return hit ? hit.id : null;
  }

  try {
    // Title and slug.
    if (plan.title) {
      await editor.editPost({ title: plan.title });
      filled.push('Title');
    }
    if (plan.slug) {
      await editor.editPost({ slug: plan.slug });
      filled.push('Slug');
    } else {
      missing.push('Slug (none set)');
    }

    // Category.
    if (plan.category) {
      var catId = await findTermId('category', plan.category);
      if (catId !== null) {
        await editor.editPost({ categories: [catId] });
        filled.push('Category');
      } else {
        missing.push('Category "' + plan.category + '" (not found)');
      }
    } else {
      missing.push('Category (none set)');
    }

    // Tags (standard post_tag). Tags that don't exist are listed, never created.
    if (plan.tags && plan.tags.length) {
      var ids = [];
      var absent = [];
      for (var i = 0; i < plan.tags.length; i++) {
        var id = await findTermId('post_tag', plan.tags[i]);
        if (id === null) absent.push(plan.tags[i]);
        else if (ids.indexOf(id) < 0) ids.push(id);
      }
      if (ids.length) {
        await editor.editPost({ tags: ids });
        filled.push('Tags');
      }
      if (absent.length) missing.push('Tags not found: ' + absent.join(', '));
    }

    // Content.
    if (plan.content) {
      var blocks = wp.blocks.pasteHandler({ plainText: plan.content, mode: 'BLOCKS' });
      wp.data.dispatch('core/block-editor').resetBlocks(blocks);
      filled.push('Content');
    } else {
      missing.push('Content (empty)');
    }

    // TODO(recon): Chapter Details (Chapter Type / Number / Part). Do not guess field
    // names. After the live recon, fill them here from plan.chapterType,
    // plan.chapterNumber and plan.chapterPart, and remove the line below.
    missing.push('Chapter details (not set up yet)');
  } catch (err) {
    console.log('[transtato] fill failed', err);
    missing.push('Something went wrong while filling: ' + (err && err.message ? err.message : err));
  }
  report(false);
})();
