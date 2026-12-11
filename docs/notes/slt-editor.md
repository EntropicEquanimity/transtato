# SLT post editor (recon 2026-12-11)

Looked at `secondlifetranslations.com/wp-admin/post-new.php` while logged in. Nothing was typed or saved.

- **Login:** a logged-out visit to wp-admin redirects to `/login/`, a user-registration plugin form with a password field. It has no `#loginform` and isn't `wp-login.php`. `fill.js` treats any non-wp-admin page with a password field as a login page.
- **Editor:** the block editor (`wp.data` `core/editor`), post type `post`. Jetpack and ACF are active.
- **Taxonomies:** `category` and standard `post_tag`. `genres` belongs to a separate `novel` post type and isn't used for chapters.
- **Chapter Details:** an ACF meta box, `acf-group_60a1061c78b09`, rendered as plain inputs below the editor and submitted with the post when it is saved. It is not REST post meta. `fill.js` finds the fields by `data-name`:

  | data-name | Label | Input | Default |
  |---|---|---|---|
  | chapter_type | Chapter Type (required) | text | "Chapter" |
  | chapter_number | Chapter Number | text | |
  | chapter_part | Chapter Part | number | |
  | volume_type | Volume Type | text | |
  | volume_number | Volume Number | number | |

  Volumes are left for the user to set in WordPress, as the spec says.
- **Content:** `wp.blocks.pasteHandler({plainText, mode:'BLOCKS'})` already converts the Markdown. A blank line starts a new paragraph, a single newline becomes `<br>`, `**x**` becomes `<strong>`, `---` becomes `core/separator`, and `[mfn]…[/mfn]` stays as literal shortcode text, which is what the footnote plugin expects. No conversions are needed before the paste.
