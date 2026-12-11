//! Bookmarks bar: links and one level of folders, with first-run defaults.

use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BookmarkKind {
    Link,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub kind: BookmarkKind,
    pub title: String,
    pub url: Option<String>,
    pub position: i64,
}

const SEEDED_KEY: &str = "bookmarksSeeded";

enum Seed {
    Link(&'static str, &'static str),
    Folder(&'static str, &'static [(&'static str, &'static str)]),
}

const DEFAULTS: &[Seed] = &[
    Seed::Link("Second Life Translations", "https://secondlifetranslations.com/wp-admin/index.php"),
    Seed::Folder(
        "Raw sites",
        &[
            ("Qidian", "https://www.qidian.com/"),
            ("JJWXC", "https://www.jjwxc.net/"),
            ("Syosetu", "https://syosetu.com/"),
            ("Kakuyomu", "https://kakuyomu.jp/"),
            ("Naver Series", "https://series.naver.com/"),
            ("Kakao Page", "https://page.kakao.com/"),
        ],
    ),
    Seed::Link("NovelUpdates", "https://www.novelupdates.com/"),
    Seed::Link("Patreon", "https://www.patreon.com/"),
    Seed::Link("Ko-fi", "https://ko-fi.com/"),
    Seed::Link("My WordPress", "https://wordpress.com/log-in"),
];

fn row(r: &Row) -> rusqlite::Result<Bookmark> {
    let kind: String = r.get(2)?;
    Ok(Bookmark {
        id: r.get(0)?,
        parent_id: r.get(1)?,
        kind: if kind == "folder" { BookmarkKind::Folder } else { BookmarkKind::Link },
        title: r.get(3)?,
        url: r.get(4)?,
        position: r.get(5)?,
    })
}

fn get(conn: &Connection, id: i64) -> AppResult<Bookmark> {
    conn.query_row(
        "SELECT id, parent_id, kind, title, url, position FROM bookmarks WHERE id = ?1",
        [id],
        row,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::NotFound("That bookmark".into()),
        e => e.into(),
    })
}

fn next_position(conn: &Connection, parent_id: Option<i64>) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM bookmarks WHERE parent_id IS ?1",
        [parent_id],
        |r| r.get(0),
    )?)
}

fn insert(
    conn: &Connection,
    parent_id: Option<i64>,
    kind: &str,
    title: &str,
    url: Option<&str>,
) -> AppResult<i64> {
    let pos = next_position(conn, parent_id)?;
    conn.execute(
        "INSERT INTO bookmarks (parent_id, kind, title, url, position) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![parent_id, kind, title, url, pos],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Adds the default bookmarks once: only while the table is empty and the
/// `bookmarksSeeded` setting isn't true. Marks the setting either way.
pub fn seed_if_needed(conn: &mut Connection) -> AppResult<()> {
    let seeded = super::settings::get(conn, SEEDED_KEY)?
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if seeded {
        return Ok(());
    }
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM bookmarks", [], |r| r.get(0))?;
    if count == 0 {
        let tx = conn.transaction()?;
        for seed in DEFAULTS {
            match seed {
                Seed::Link(title, url) => {
                    insert(&tx, None, "link", title, Some(url))?;
                }
                Seed::Folder(title, children) => {
                    let fid = insert(&tx, None, "folder", title, None)?;
                    for (t, u) in *children {
                        insert(&tx, Some(fid), "link", t, Some(u))?;
                    }
                }
            }
        }
        tx.commit()?;
    }
    super::settings::set(conn, SEEDED_KEY, &serde_json::Value::Bool(true))?;
    Ok(())
}

pub fn list(conn: &mut Connection) -> AppResult<Vec<Bookmark>> {
    seed_if_needed(conn)?;
    let mut stmt = conn.prepare(
        "SELECT id, parent_id, kind, title, url, position FROM bookmarks \
         ORDER BY COALESCE(parent_id, 0), position, id",
    )?;
    let rows = stmt.query_map([], row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn add(conn: &Connection, title: &str, url: &str, parent_id: Option<i64>) -> AppResult<Bookmark> {
    let title = title.trim();
    let url = url.trim();
    if url.is_empty() {
        return Err(AppError::Invalid("A bookmark needs a web address.".into()));
    }
    if let Some(p) = parent_id {
        if get(conn, p)?.kind != BookmarkKind::Folder {
            return Err(AppError::Invalid("Bookmarks can only go into folders.".into()));
        }
    }
    let title = if title.is_empty() { url } else { title };
    let id = insert(conn, parent_id, "link", title, Some(url))?;
    get(conn, id)
}

pub fn rename(conn: &Connection, id: i64, title: &str) -> AppResult<()> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::Invalid("A bookmark needs a name.".into()));
    }
    get(conn, id)?;
    conn.execute("UPDATE bookmarks SET title = ?1 WHERE id = ?2", params![title, id])?;
    Ok(())
}

/// Deletes the bookmark; a folder's children go with it (ON DELETE CASCADE).
pub fn delete(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM bookmarks WHERE id = ?1", [id])?;
    Ok(())
}

fn siblings(conn: &Connection, parent_id: Option<i64>, except: i64) -> AppResult<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT id FROM bookmarks WHERE parent_id IS ?1 AND id != ?2 ORDER BY position, id",
    )?;
    let ids = stmt
        .query_map(params![parent_id, except], |r| r.get(0))?
        .collect::<Result<Vec<i64>, _>>()?;
    Ok(ids)
}

/// Moves a bookmark under `parent_id` (None = top level) at `position`, renumbering siblings.
pub fn move_to(conn: &mut Connection, id: i64, parent_id: Option<i64>, position: i64) -> AppResult<()> {
    let item = get(conn, id)?;
    if let Some(p) = parent_id {
        let parent = get(conn, p)?;
        if parent.kind != BookmarkKind::Folder || item.kind == BookmarkKind::Folder {
            return Err(AppError::Invalid("Only bookmarks can go into a folder.".into()));
        }
    }
    let tx = conn.transaction()?;
    let mut ids = siblings(&tx, parent_id, id)?;
    let at = position.clamp(0, ids.len() as i64) as usize;
    ids.insert(at, id);
    tx.execute("UPDATE bookmarks SET parent_id = ?1 WHERE id = ?2", params![parent_id, id])?;
    for (i, sid) in ids.iter().enumerate() {
        tx.execute("UPDATE bookmarks SET position = ?1 WHERE id = ?2", params![i as i64, sid])?;
    }
    // Close the gap the item left behind.
    if item.parent_id != parent_id {
        let old = siblings(&tx, item.parent_id, id)?;
        for (i, sid) in old.iter().enumerate() {
            tx.execute("UPDATE bookmarks SET position = ?1 WHERE id = ?2", params![i as i64, sid])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Dropping a link on another link: a new "New folder" takes the target's place and holds both.
pub fn make_folder_from_drop(conn: &mut Connection, dragged_id: i64, target_id: i64) -> AppResult<i64> {
    if dragged_id == target_id {
        return Err(AppError::Invalid("Drop a bookmark onto a different one.".into()));
    }
    let dragged = get(conn, dragged_id)?;
    let target = get(conn, target_id)?;
    if dragged.kind != BookmarkKind::Link || target.kind != BookmarkKind::Link {
        return Err(AppError::Invalid("Only two bookmarks can be combined into a folder.".into()));
    }
    let folder_id = insert(conn, target.parent_id, "folder", "New folder", None)?;
    move_to(conn, folder_id, target.parent_id, target.position)?;
    move_to(conn, target_id, Some(folder_id), 0)?;
    move_to(conn, dragged_id, Some(folder_id), 1)?;
    Ok(folder_id)
}

pub mod commands {
    use super::*;
    use crate::db::Db;

    #[tauri::command]
    pub async fn list_bookmarks(db: tauri::State<'_, Db>) -> Result<Vec<Bookmark>, AppError> {
        db.with(|c| super::list(c))
    }

    #[tauri::command]
    pub async fn add_bookmark(
        db: tauri::State<'_, Db>,
        title: String,
        url: String,
        parent_id: Option<i64>,
    ) -> Result<Bookmark, AppError> {
        db.with(|c| super::add(c, &title, &url, parent_id))
    }

    #[tauri::command]
    pub async fn rename_bookmark(db: tauri::State<'_, Db>, id: i64, title: String) -> Result<(), AppError> {
        db.with(|c| super::rename(c, id, &title))
    }

    #[tauri::command]
    pub async fn delete_bookmark(db: tauri::State<'_, Db>, id: i64) -> Result<(), AppError> {
        db.with(|c| super::delete(c, id))
    }

    #[tauri::command]
    pub async fn move_bookmark(
        db: tauri::State<'_, Db>,
        id: i64,
        parent_id: Option<i64>,
        position: i64,
    ) -> Result<(), AppError> {
        db.with(|c| super::move_to(c, id, parent_id, position))
    }

    #[tauri::command]
    pub async fn make_folder_from_drop(
        db: tauri::State<'_, Db>,
        dragged_id: i64,
        target_id: i64,
    ) -> Result<i64, AppError> {
        db.with(|c| super::make_folder_from_drop(c, dragged_id, target_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn top(conn: &mut Connection) -> Vec<Bookmark> {
        list(conn).unwrap().into_iter().filter(|b| b.parent_id.is_none()).collect()
    }

    #[test]
    fn seed_order_exact() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let all = list(c)?;
            let t: Vec<_> = all.iter().filter(|b| b.parent_id.is_none()).collect();
            let names: Vec<&str> = t.iter().map(|b| b.title.as_str()).collect();
            assert_eq!(
                names,
                ["Second Life Translations", "Raw sites", "NovelUpdates", "Patreon", "Ko-fi", "My WordPress"]
            );
            assert_eq!(t[0].url.as_deref(), Some("https://secondlifetranslations.com/wp-admin/index.php"));
            assert_eq!(t[1].kind, BookmarkKind::Folder);
            let kids: Vec<&str> = all
                .iter()
                .filter(|b| b.parent_id == Some(t[1].id))
                .map(|b| b.title.as_str())
                .collect();
            assert_eq!(kids, ["Qidian", "JJWXC", "Syosetu", "Kakuyomu", "Naver Series", "Kakao Page"]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn seeding_happens_once() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let all = list(c)?;
            for b in all.iter().filter(|b| b.parent_id.is_none()) {
                delete(c, b.id)?;
            }
            assert!(list(c)?.is_empty());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn drop_link_on_link_makes_folder_named_New_folder_with_both() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let t = top(c);
            let (ko, wp) = (&t[4], &t[5]);
            let fid = make_folder_from_drop(c, wp.id, ko.id)?;
            let t = top(c);
            assert_eq!(t.len(), 6 - 1);
            let f = t.iter().find(|b| b.id == fid).unwrap();
            assert_eq!(f.title, "New folder");
            assert_eq!(f.kind, BookmarkKind::Folder);
            assert_eq!(f.position, 4);
            let kids: Vec<String> = list(c)?
                .into_iter()
                .filter(|b| b.parent_id == Some(fid))
                .map(|b| b.title)
                .collect();
            assert_eq!(kids, ["Ko-fi", "My WordPress"]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn drop_on_folder_moves_inside() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let t = top(c);
            let folder = t[1].id;
            move_to(c, t[3].id, Some(folder), 6)?;
            let all = list(c)?;
            let kids: Vec<&str> =
                all.iter().filter(|b| b.parent_id == Some(folder)).map(|b| b.title.as_str()).collect();
            assert_eq!(kids.last(), Some(&"Patreon"));
            assert_eq!(kids.len(), 7);
            let t = top(c);
            assert_eq!(t.len(), 5);
            assert_eq!(t.iter().map(|b| b.position).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn delete_folder_deletes_children() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let folder = top(c)[1].id;
            delete(c, folder)?;
            let all = list(c)?;
            assert_eq!(all.len(), 5);
            assert!(all.iter().all(|b| b.title != "Qidian"));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn reorder_and_rename_and_add() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| {
            let t = top(c);
            move_to(c, t[5].id, None, 0)?;
            assert_eq!(top(c)[0].title, "My WordPress");
            rename(c, t[2].id, "NU")?;
            let b = add(c, "Example", "https://example.test/", None)?;
            assert_eq!(b.position, 6);
            assert!(rename(c, t[2].id, "  ").is_err());
            Ok(())
        })
        .unwrap();
    }
}
