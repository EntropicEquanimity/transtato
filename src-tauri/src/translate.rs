use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::db::Db;
use crate::engines::langs::Lang;
use crate::engines::manage::engine_config;
use crate::engines::registry::Registry;
use crate::engines::{Engine, EngineError, TranslateRequest};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EventError {
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranslationEvent {
    pub engine_id: String,
    pub paragraph_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<EventError>,
}

type Emit<'a> = &'a (dyn Fn(TranslationEvent) + Send + Sync);

struct Para {
    id: i64,
    text: String,
    lang: Option<Lang>,
}

fn load_paragraphs(db: &Db, ids: &[i64]) -> AppResult<Vec<Para>> {
    db.with(|conn| {
        let mut stmt = conn.prepare(
            "SELECT p.text, n.source_lang FROM paragraphs p \
             JOIN chapters c ON c.id = p.chapter_id \
             JOIN novels n ON n.id = c.novel_id WHERE p.id = ?1",
        )?;
        let mut out = Vec::new();
        for &id in ids {
            let row = stmt.query_row([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
            match row {
                Ok((text, lang)) => out.push(Para { id, text, lang: Lang::parse(&lang) }),
                Err(rusqlite::Error::QueryReturnedNoRows) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(out)
    })
}

fn load_cached(db: &Db, engine_id: &str, ids: &[i64]) -> AppResult<HashMap<i64, String>> {
    db.with(|conn| {
        let mut stmt =
            conn.prepare("SELECT text FROM engine_results WHERE paragraph_id = ?1 AND engine_id = ?2")?;
        let mut map = HashMap::new();
        for &id in ids {
            if let Ok(t) = stmt.query_row(rusqlite::params![id, engine_id], |r| r.get::<_, String>(0)) {
                map.insert(id, t);
            }
        }
        Ok(map)
    })
}

fn store_results(db: &Db, engine_id: &str, rows: &[(i64, &str)], chars: i64) -> AppResult<()> {
    db.with(|conn| {
        let tx = conn.transaction()?;
        for (id, text) in rows {
            tx.execute(
                "INSERT INTO engine_results (paragraph_id, engine_id, text) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(paragraph_id, engine_id) DO UPDATE SET text = ?3, created_at = datetime('now')",
                rusqlite::params![id, engine_id, text],
            )?;
        }
        crate::usage::add(&tx, engine_id, chars, &crate::usage::current_month())?;
        tx.commit()?;
        Ok(())
    })
}

/// Greedy packing: a chunk never exceeds `limit` unless one paragraph alone does.
fn chunk<'a>(paras: &[&'a Para], limit: usize) -> Vec<Vec<&'a Para>> {
    let mut chunks: Vec<Vec<&Para>> = Vec::new();
    let mut size = 0usize;
    for &p in paras {
        let len = p.text.chars().count();
        match chunks.last_mut() {
            Some(cur) if size + len <= limit => {
                cur.push(p);
                size += len;
            }
            _ => {
                chunks.push(vec![p]);
                size = len;
            }
        }
    }
    chunks
}

fn error_event(engine_id: &str, paragraph_id: i64, err: &EngineError) -> TranslationEvent {
    TranslationEvent {
        engine_id: engine_id.to_string(),
        paragraph_id,
        text: None,
        error: Some(EventError { kind: err.kind().to_string(), message: err.message() }),
    }
}

fn text_event(engine_id: &str, paragraph_id: i64, text: String) -> TranslationEvent {
    TranslationEvent { engine_id: engine_id.to_string(), paragraph_id, text: Some(text), error: None }
}

async fn run_engine(db: &Db, engine: Arc<dyn Engine>, paras: &[Para], emit: Emit<'_>) {
    let id = engine.id();
    let fail_all = |from: &[&Para], err: &EngineError| {
        for p in from {
            emit(error_event(id, p.id, err));
        }
    };

    let all_ids: Vec<i64> = paras.iter().map(|p| p.id).collect();
    let cached = match load_cached(db, id, &all_ids) {
        Ok(c) => c,
        Err(e) => {
            let err = EngineError::Network(e.to_string());
            fail_all(&paras.iter().collect::<Vec<_>>(), &err);
            return;
        }
    };

    let mut pending: Vec<&Para> = Vec::new();
    for p in paras {
        if let Some(t) = cached.get(&p.id) {
            emit(text_event(id, p.id, t.clone()));
        } else if p.text.trim().is_empty() {
            emit(text_event(id, p.id, String::new()));
        } else if p.lang.is_none() {
            emit(error_event(id, p.id, &EngineError::BadResponse("unknown source language".into())));
        } else {
            pending.push(p);
        }
    }
    if pending.is_empty() {
        return;
    }

    let cfg = match db.with(|conn| engine_config(conn, id, crate::keys::get(id))) {
        Ok(c) => c,
        Err(e) => {
            fail_all(&pending, &EngineError::Network(e.to_string()));
            return;
        }
    };

    // Group by source language (almost always one group), keeping order.
    let mut groups: Vec<(Lang, Vec<&Para>)> = Vec::new();
    for p in pending {
        let lang = p.lang.expect("filtered above");
        match groups.iter_mut().find(|(l, _)| *l == lang) {
            Some((_, v)) => v.push(p),
            None => groups.push((lang, vec![p])),
        }
    }
    let chunks: Vec<(Lang, Vec<&Para>)> = groups
        .into_iter()
        .flat_map(|(lang, ps)| chunk(&ps, engine.max_chars_per_request()).into_iter().map(move |c| (lang, c)))
        .collect();

    for (i, (lang, ch)) in chunks.iter().enumerate() {
        let req = TranslateRequest {
            source: *lang,
            target: Lang::En,
            paragraphs: ch.iter().map(|p| p.text.clone()).collect(),
        };
        let result = match engine.translate(&req, &cfg).await {
            Ok(out) if out.len() == ch.len() => Ok(out),
            Ok(out) => Err(EngineError::BadResponse(format!("expected {} results, got {}", ch.len(), out.len()))),
            Err(e) => Err(e),
        };
        match result {
            Ok(out) => {
                let rows: Vec<(i64, &str)> = ch.iter().map(|p| p.id).zip(out.iter().map(|s| s.as_str())).collect();
                let chars: i64 = ch.iter().map(|p| p.text.chars().count() as i64).sum();
                if let Err(e) = store_results(db, id, &rows, chars) {
                    fail_all(ch, &EngineError::Network(e.to_string()));
                    return;
                }
                for (pid, text) in rows {
                    emit(text_event(id, pid, text.to_string()));
                }
            }
            Err(err) => {
                // Stop this engine: this chunk and everything after it gets the error.
                for (_, rest) in &chunks[i..] {
                    fail_all(rest, &err);
                }
                return;
            }
        }
    }
}

/// Translates the paragraphs with each engine, serving cached results first.
/// Engines run side by side; one failing never stops another.
pub async fn run_translate(
    db: &Db,
    registry: &Registry,
    paragraph_ids: &[i64],
    engine_ids: &[String],
    emit: &(dyn Fn(TranslationEvent) + Send + Sync),
) {
    let paras = match load_paragraphs(db, paragraph_ids) {
        Ok(p) => p,
        Err(e) => {
            let err = EngineError::Network(e.to_string());
            for eid in engine_ids {
                for pid in paragraph_ids {
                    emit(error_event(eid, *pid, &err));
                }
            }
            return;
        }
    };
    let jobs = engine_ids.iter().filter_map(|eid| {
        let Some(engine) = registry.get(eid) else {
            for p in &paras {
                emit(error_event(eid, p.id, &EngineError::BadResponse("unknown translator".into())));
            }
            return None;
        };
        let paras = &paras;
        Some(run_engine(db, engine, paras, emit))
    });
    futures_util::future::join_all(jobs).await;
}

#[tauri::command]
pub fn translate(
    app: tauri::AppHandle,
    registry: tauri::State<'_, Arc<Registry>>,
    paragraph_ids: Vec<i64>,
    engine_ids: Vec<String>,
) -> Result<(), AppError> {
    let registry = registry.inner().clone();
    tauri::async_runtime::spawn(async move {
        let db = app.state::<Db>();
        let handle = app.clone();
        let emit = move |ev: TranslationEvent| {
            let _ = handle.emit("translation", ev);
        };
        run_translate(&db, &registry, &paragraph_ids, &engine_ids, &emit).await;
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::manage::{build_list, EngineCfg};
    use crate::engines::EngineConfig;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct MockEngine {
        id: &'static str,
        limit: usize,
        calls: Arc<AtomicUsize>,
        fail: bool,
    }

    #[async_trait]
    impl Engine for MockEngine {
        fn id(&self) -> &'static str { self.id }
        fn display_name(&self) -> &'static str { "Mock" }
        fn needs_key(&self) -> bool { false }
        fn max_chars_per_request(&self) -> usize { self.limit }
        async fn translate(&self, req: &TranslateRequest, _cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                return Err(EngineError::RateLimited);
            }
            Ok(req.paragraphs.iter().map(|p| format!("T:{p}")).collect())
        }
        async fn test(&self, _cfg: &EngineConfig) -> Result<(), EngineError> { Ok(()) }
    }

    fn mock(id: &'static str, limit: usize, fail: bool) -> (Arc<dyn Engine>, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        (Arc::new(MockEngine { id, limit, calls: calls.clone(), fail }), calls)
    }

    fn seed(db: &Db, texts: &[String]) -> Vec<i64> {
        db.with(|c| {
            c.execute("INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'n', 'zh')", [])?;
            c.execute("INSERT INTO chapters (id, novel_id, number) VALUES (1, 1, 1)", [])?;
            let mut ids = Vec::new();
            for (i, t) in texts.iter().enumerate() {
                c.execute(
                    "INSERT INTO paragraphs (chapter_id, raw_version, idx, text) VALUES (1, 1, ?1, ?2)",
                    rusqlite::params![i as i64, t],
                )?;
                ids.push(c.last_insert_rowid());
            }
            Ok(ids)
        })
        .unwrap()
    }

    async fn run(db: &Db, reg: &Registry, ids: &[i64], engines: &[&str]) -> Vec<TranslationEvent> {
        crate::keys::use_mock_store();
        let events = Mutex::new(Vec::new());
        let engines: Vec<String> = engines.iter().map(|s| s.to_string()).collect();
        run_translate(db, reg, ids, &engines, &|e| events.lock().unwrap().push(e)).await;
        events.into_inner().unwrap()
    }

    #[tokio::test]
    async fn cache_hit_skips_engine() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["你好".to_string(), "世界".to_string()]);
        let (e, calls) = mock("a", 1000, false);
        let reg = Registry::new(vec![e]);
        let first = run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let second = run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(first, second);
        assert_eq!(second[0].text.as_deref(), Some("T:你好"));
    }

    #[tokio::test]
    async fn partial_failure_keeps_successes() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["一".to_string(), "二".to_string()]);
        let (good, _) = mock("good", 1000, false);
        let (bad, _) = mock("bad", 1000, true);
        let reg = Registry::new(vec![good, bad]);
        let events = run(&db, &reg, &ids, &["good", "bad"]).await;
        let good_ok = events.iter().filter(|e| e.engine_id == "good" && e.text.is_some()).count();
        let bad_err: Vec<_> = events.iter().filter(|e| e.engine_id == "bad").collect();
        assert_eq!(good_ok, 2);
        assert_eq!(bad_err.len(), 2);
        assert!(bad_err.iter().all(|e| e.error.as_ref().unwrap().kind == "rateLimited"));
        let cached: i64 = db
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM engine_results WHERE engine_id='good'", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(cached, 2);
    }

    #[tokio::test]
    async fn requests_chunked_by_limit() {
        let db = Db::open_in_memory().unwrap();
        let texts: Vec<String> = (0..5).map(|_| "字".repeat(60)).collect();
        let ids = seed(&db, &texts);
        // Greedy rule: a chunk never exceeds the limit unless one paragraph alone does.
        // Limit 130 fits two 60-char paragraphs, so 5 paragraphs make 3 calls (2 + 2 + 1).
        let (e, calls) = mock("a", 130, false);
        let reg = Registry::new(vec![e]);
        let events = run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert_eq!(events.len(), 5);
        let used = db.with(|c| crate::usage::list(c)).unwrap();
        assert_eq!(used.iter().find(|r| r.engine_id == "a").unwrap().chars, 300);
    }

    #[test]
    fn oversized_paragraph_gets_its_own_chunk() {
        let ps: Vec<Para> = [10, 500, 10]
            .iter()
            .enumerate()
            .map(|(i, n)| Para { id: i as i64, text: "x".repeat(*n), lang: Some(Lang::Zh) })
            .collect();
        let refs: Vec<&Para> = ps.iter().collect();
        assert_eq!(chunk(&refs, 100).iter().map(|c| c.len()).collect::<Vec<_>>(), vec![1, 1, 1]);
    }

    #[tokio::test]
    async fn keys_never_in_list_engines_or_settings() {
        crate::keys::use_mock_store();
        let db = Db::open_in_memory().unwrap();
        crate::keys::set_engine_key("a".into(), "SECRET123".into()).unwrap();
        let (e, _) = mock("a", 100, false);
        let reg = Registry::new(vec![e]);
        db.with(|c| {
            let mut s = crate::engines::manage::load(c)?;
            s.enabled.insert("a".into(), true);
            s.config.insert("a".into(), EngineCfg::default());
            crate::db::settings::set(c, "engines", &serde_json::to_value(&s).unwrap())?;
            Ok(())
        })
        .unwrap();
        let list = db.with(|c| build_list(&reg, c, &|_| true)).unwrap();
        let json = serde_json::to_string(&list).unwrap();
        assert!(!json.contains("SECRET123"));
        assert!(json.contains("\"hasKey\":true"));
        let dump: Vec<String> = db
            .with(|c| {
                let mut st = c.prepare("SELECT key || value FROM settings")?;
                Ok(st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
            })
            .unwrap();
        assert!(dump.iter().all(|r| !r.contains("SECRET123")));
        let cfg = EngineConfig { key: Some("SECRET123".into()), ..Default::default() };
        assert!(!format!("{cfg:?}").contains("SECRET123"));
        assert!(!format!("{:?}", EngineError::BadKey).contains("SECRET123"));
    }
}
