use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::db::Db;
use crate::engines::langs::Lang;
use crate::engines::manage::engine_config;
use crate::engines::registry::Registry;
use crate::engines::{pack_by_len, Engine, EngineError, TranslateRequest};
use crate::glossary;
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
    /// Sources of glossary terms in the paragraph whose English is missing from the output.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub glossary_misses: Vec<String>,
    /// Targets of terms swapped into this paragraph's source that appear in the output.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub glossary_used: Vec<String>,
}

type Emit<'a> = &'a (dyn Fn(TranslationEvent) + Send + Sync);

struct Para {
    id: i64,
    /// The novel this paragraph belongs to.
    novel_id: i64,
    text: String,
    lang: Option<Lang>,
}

/// SQLite's default cap on bound parameters is 999; stay well under it.
const IN_BATCH: usize = 500;

fn placeholders(n: usize) -> String {
    vec!["?"; n].join(",")
}

/// Loads the requested paragraphs in the requested order (unknown ids are skipped).
fn load_paragraphs(db: &Db, ids: &[i64]) -> AppResult<Vec<Para>> {
    db.with(|conn| {
        let mut found: HashMap<i64, (i64, String, String)> = HashMap::new();
        for batch in ids.chunks(IN_BATCH) {
            let sql = format!(
                "SELECT p.id, n.id, p.text, n.source_lang FROM paragraphs p                  JOIN chapters c ON c.id = p.chapter_id                  JOIN novels n ON n.id = c.novel_id WHERE p.id IN ({})",
                placeholders(batch.len())
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(rusqlite::params_from_iter(batch), |r| {
                Ok((r.get::<_, i64>(0)?, (r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))
            })?;
            for row in rows {
                let (id, rest) = row?;
                found.insert(id, rest);
            }
        }
        Ok(ids
            .iter()
            .filter_map(|id| {
                let (novel_id, text, lang) = found.get(id)?.clone();
                Some(Para { id: *id, novel_id, text, lang: Lang::parse(&lang) })
            })
            .collect())
    })
}

/// Cached (text, gloss hash) per paragraph.
fn load_cached(db: &Db, engine_id: &str, ids: &[i64]) -> AppResult<HashMap<i64, (String, String)>> {
    db.with(|conn| {
        let mut map = HashMap::new();
        for batch in ids.chunks(IN_BATCH) {
            let sql = format!(
                "SELECT paragraph_id, text, gloss FROM engine_results WHERE engine_id = ?1 AND paragraph_id IN ({})",
                (2..batch.len() + 2).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",")
            );
            let mut stmt = conn.prepare(&sql)?;
            let params: Vec<&dyn rusqlite::ToSql> =
                std::iter::once(&engine_id as &dyn rusqlite::ToSql).chain(batch.iter().map(|i| i as &dyn rusqlite::ToSql)).collect();
            let rows = stmt.query_map(params.as_slice(), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
            for row in rows {
                let (id, text, gloss) = row?;
                map.insert(id, (text, gloss));
            }
        }
        Ok(map)
    })
}

fn store_results(db: &Db, engine_id: &str, rows: &[(i64, &str, &str)], chars: i64) -> AppResult<()> {
    db.with(|conn| {
        let tx = conn.transaction()?;
        for (id, text, gloss) in rows {
            tx.execute(
                "INSERT INTO engine_results (paragraph_id, engine_id, text, gloss) VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(paragraph_id, engine_id) DO UPDATE SET text = ?3, gloss = ?4, created_at = datetime('now')",
                rusqlite::params![id, engine_id, text, gloss],
            )?;
        }
        crate::usage::add(&tx, engine_id, chars, &crate::usage::current_month())?;
        tx.commit()?;
        Ok(())
    })
}

/// Greedy packing: a chunk never exceeds `limit` unless one paragraph alone does.
fn chunk<'a>(paras: &[&'a Para], limit: usize) -> Vec<Vec<&'a Para>> {
    pack_by_len(paras, |p| p.text.chars().count(), 0, limit)
        .into_iter()
        .map(|g| g.into_iter().copied().collect())
        .collect()
}

fn error_event(engine_id: &str, paragraph_id: i64, err: &EngineError) -> TranslationEvent {
    TranslationEvent {
        engine_id: engine_id.to_string(),
        paragraph_id,
        text: None,
        error: Some(EventError { kind: err.kind().to_string(), message: err.message() }),
        glossary_misses: Vec::new(),
        glossary_used: Vec::new(),
    }
}

fn text_event(
    engine_id: &str,
    paragraph_id: i64,
    text: String,
    glossary_misses: Vec<String>,
    glossary_used: Vec<String>,
) -> TranslationEvent {
    TranslationEvent {
        engine_id: engine_id.to_string(),
        paragraph_id,
        text: Some(text),
        error: None,
        glossary_misses,
        glossary_used,
    }
}

/// A paragraph's glossary context: the terms found in its text and their hash.
struct ParaGloss<'a> {
    matched: glossary::Matched<'a>,
    hash: String,
}

/// The glossary of each novel in the run, loaded once. A failed load means no glossary.
fn load_glossaries(db: &Db, paras: &[Para]) -> HashMap<i64, glossary::Glossary> {
    let mut map = HashMap::new();
    for p in paras {
        map.entry(p.novel_id).or_insert_with(|| {
            db.with(|c| glossary::load_glossary(c, p.novel_id)).unwrap_or_else(|_| glossary::Glossary::empty())
        });
    }
    map
}

async fn run_engine(
    db: &Db,
    engine: Arc<dyn Engine>,
    paras: &[Para],
    glossaries: &HashMap<i64, glossary::Glossary>,
    emit: Emit<'_>,
) {
    let id = engine.id();
    let ai = engine.is_ai();
    let fail_all = |from: &[&Para], err: &EngineError| {
        for p in from {
            emit(error_event(id, p.id, err));
        }
    };

    let ctx: HashMap<i64, ParaGloss> = paras
        .iter()
        .map(|p| {
            let matched = match glossaries.get(&p.novel_id) {
                Some(g) => glossary::find(g, &p.text),
                None => glossary::Matched::none(),
            };
            let hash = glossary::gloss_hash(&matched, ai);
            (p.id, ParaGloss { matched, hash })
        })
        .collect();
    let ok_event = |pid: i64, text: String| {
        let m = &ctx[&pid].matched;
        let misses = glossary::misses(&text, &m.terms);
        let used = if ai { Vec::new() } else { glossary::used(&text, m) };
        text_event(id, pid, text, misses, used)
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
        if let Some((t, _)) = cached.get(&p.id).filter(|(_, g)| *g == ctx[&p.id].hash) {
            emit(ok_event(p.id, t.clone()));
        } else if p.text.trim().is_empty() {
            emit(ok_event(p.id, String::new()));
        } else if p.lang.is_none() {
            emit(error_event(id, p.id, &EngineError::BadResponse("unknown source language".into())));
        } else {
            pending.push(p);
        }
    }
    if pending.is_empty() {
        return;
    }

    let cfg = match engine_config(db, engine.as_ref()) {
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
    let mut queue: VecDeque<(Lang, Vec<&Para>)> = groups
        .into_iter()
        .flat_map(|(lang, ps)| chunk(&ps, engine.max_chars_per_request()).into_iter().map(move |c| (lang, c)))
        .collect();

    while let Some((lang, ch)) = queue.pop_front() {
        let req = TranslateRequest {
            source: lang,
            target: Lang::En,
            paragraphs: ch
                .iter()
                .map(|p| if ai { p.text.clone() } else { glossary::substitute(&ctx[&p.id].matched) })
                .collect(),
            glossary: if ai {
                glossary::union(&ch.iter().map(|p| &ctx[&p.id].matched.terms).collect::<Vec<_>>())
            } else {
                Vec::new()
            },
        };
        let result = match engine.translate(&req, &cfg).await {
            Ok(out) if out.len() == ch.len() => Ok(out),
            Ok(_) if ch.len() > 1 => {
                // The engine merged or dropped lines: split the chunk in half and retry
                // each half (down to single paragraphs) instead of failing everything.
                let mid = ch.len() / 2;
                queue.push_front((lang, ch[mid..].to_vec()));
                queue.push_front((lang, ch[..mid].to_vec()));
                continue;
            }
            Ok(out) => Err(EngineError::BadResponse(format!("expected {} results, got {}", ch.len(), out.len()))),
            Err(e) => Err(e),
        };
        match result {
            Ok(out) => {
                let rows: Vec<(i64, &str, &str)> =
                    ch.iter().zip(&out).map(|(p, s)| (p.id, s.as_str(), ctx[&p.id].hash.as_str())).collect();
                let chars: i64 = ch.iter().map(|p| p.text.chars().count() as i64).sum();
                if let Err(e) = store_results(db, id, &rows, chars) {
                    fail_all(&ch, &EngineError::Network(e.to_string()));
                    return;
                }
                for (pid, text, _) in rows {
                    emit(ok_event(pid, text.to_string()));
                }
            }
            Err(err) => {
                // Stop this engine: this chunk and everything after it gets the error.
                fail_all(&ch, &err);
                for (_, rest) in &queue {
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
    let glossaries = load_glossaries(db, &paras);
    let jobs = engine_ids.iter().filter_map(|eid| {
        let Some(engine) = registry.get(eid) else {
            for p in &paras {
                emit(error_event(eid, p.id, &EngineError::BadResponse("unknown translator".into())));
            }
            return None;
        };
        let (paras, glossaries) = (&paras, &glossaries);
        Some(run_engine(db, engine, paras, glossaries, emit))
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
        /// Merges lines (returns one result fewer) for requests of more than one paragraph.
        merge_multi: bool,
        /// Fails with RateLimited when a single-paragraph request contains this text.
        fail_on: Option<&'static str>,
        needs_key: bool,
        ai: bool,
    }

    #[async_trait]
    impl Engine for MockEngine {
        fn id(&self) -> &'static str { self.id }
        fn display_name(&self) -> &'static str { "Mock" }
        fn needs_key(&self) -> bool { self.needs_key }
        fn is_ai(&self) -> bool { self.ai }
        fn max_chars_per_request(&self) -> usize { self.limit }
        async fn translate(&self, req: &TranslateRequest, _cfg: &EngineConfig) -> Result<Vec<String>, EngineError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail || self.fail_on.is_some_and(|t| req.paragraphs.len() == 1 && req.paragraphs[0].contains(t)) {
                return Err(EngineError::RateLimited);
            }
            let mut out: Vec<String> = req.paragraphs.iter().map(|p| format!("T:{p}")).collect();
            if self.merge_multi && out.len() > 1 {
                out.pop();
            }
            Ok(out)
        }
        async fn test(&self, _cfg: &EngineConfig) -> Result<(), EngineError> { Ok(()) }
    }

    fn mock(id: &'static str, limit: usize, fail: bool) -> (Arc<dyn Engine>, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let e = MockEngine { id, limit, calls: calls.clone(), fail, merge_multi: false, fail_on: None, needs_key: false, ai: false };
        (Arc::new(e), calls)
    }

    fn mock_with(id: &'static str, limit: usize, merge_multi: bool, fail_on: Option<&'static str>) -> Arc<dyn Engine> {
        let calls = Arc::new(AtomicUsize::new(0));
        Arc::new(MockEngine { id, limit, calls, fail: false, merge_multi, fail_on, needs_key: false, ai: false })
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

    fn add_terms(db: &Db, terms: &[(&str, &str)]) {
        db.with(|c| {
            for (s, t) in terms {
                c.execute(
                    "INSERT INTO glossary_terms (novel_id, source, target, origin) VALUES (1, ?1, ?2, 'sheet')",
                    rusqlite::params![s, t],
                )?;
            }
            Ok(())
        })
        .unwrap();
    }

    #[tokio::test]
    async fn plain_engine_gets_terms_substituted_and_cache_follows_relevant_terms() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["林凡说".to_string(), "天气好".to_string()]);
        add_terms(&db, &[("林凡", "Lin Fan")]);
        let (e, calls) = mock("a", 1000, false);
        let reg = Registry::new(vec![e]);
        let first = run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(first[0].text.as_deref(), Some("T:Lin Fan说"));
        assert_eq!(first[1].text.as_deref(), Some("T:天气好"));
        assert!(first.iter().all(|e| e.glossary_misses.is_empty()));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // An unrelated term changes nothing.
        add_terms(&db, &[("魔教", "Demon Sect")]);
        run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // A relevant term re-translates only the paragraph that contains it.
        db.with(|c| Ok(c.execute("UPDATE glossary_terms SET target = 'Lin Fen' WHERE source = '林凡'", [])?)).unwrap();
        let third = run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        let changed = third.iter().find(|e| e.paragraph_id == ids[0]).unwrap();
        assert_eq!(changed.text.as_deref(), Some("T:Lin Fen说"));
        // ...and the result is cached again.
        run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn swapped_terms_are_reported_as_used_and_other_targets_count() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["林凡说".to_string(), "魔教来了".to_string()]);
        add_terms(&db, &[("林凡", "Lin Fan"), ("魔教", "Demon Sect")]);
        db.with(|c| Ok(c.execute("UPDATE glossary_terms SET other_targets = '[\"Evil Sect\"]' WHERE source = '魔教'", [])?))
            .unwrap();
        let (e, _) = mock("a", 1000, false);
        let reg = Registry::new(vec![e]);
        let events = run(&db, &reg, &ids, &["a"]).await;
        // 林凡 swaps (auto); 魔教 has another option so auto doesn't swap it, and the engine ignores it.
        assert_eq!(events[0].text.as_deref(), Some("T:Lin Fan说"));
        assert_eq!(events[0].glossary_used, vec!["Lin Fan".to_string()]);
        assert_eq!(events[1].text.as_deref(), Some("T:魔教来了"));
        assert_eq!(events[1].glossary_misses, vec!["魔教".to_string()]);
        assert!(events[1].glossary_used.is_empty());
        assert_eq!(serde_json::to_value(&events[0]).unwrap()["glossaryUsed"][0], "Lin Fan");
        assert!(serde_json::to_value(&events[1]).unwrap().get("glossaryUsed").is_none());
    }

    #[tokio::test]
    async fn an_other_target_in_the_output_is_not_a_miss() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["魔教 Evil Sect".to_string()]);
        add_terms(&db, &[("魔教", "Demon Sect")]);
        db.with(|c| Ok(c.execute("UPDATE glossary_terms SET other_targets = '[\"Evil Sect\"]'", [])?)).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let e: Arc<dyn Engine> = Arc::new(MockEngine {
            id: "ai", limit: 1000, calls, fail: false, merge_multi: false, fail_on: None, needs_key: false, ai: true,
        });
        let reg = Registry::new(vec![e]);
        let events = run(&db, &reg, &ids, &["ai"]).await;
        assert!(events[0].glossary_misses.is_empty());
        assert!(events[0].glossary_used.is_empty());
    }

    #[tokio::test]
    async fn glossary_swap_setting_turns_substitution_off_and_changes_the_cache() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["林凡说".to_string()]);
        add_terms(&db, &[("林凡", "Lin Fan")]);
        let (e, calls) = mock("a", 1000, false);
        let reg = Registry::new(vec![e]);
        assert_eq!(run(&db, &reg, &ids, &["a"]).await[0].text.as_deref(), Some("T:Lin Fan说"));
        db.with(|c| crate::db::settings::set(c, "glossarySwap", &serde_json::json!(false))).unwrap();
        let off = run(&db, &reg, &ids, &["a"]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2, "the setting changes the cache hash");
        assert_eq!(off[0].text.as_deref(), Some("T:林凡说"));
        assert_eq!(off[0].glossary_misses, vec!["林凡".to_string()]);
        assert!(off[0].glossary_used.is_empty());
        // The AI prompt still lists the terms.
        let ai_calls = Arc::new(AtomicUsize::new(0));
        let ai: Arc<dyn Engine> = Arc::new(MockEngine {
            id: "ai", limit: 1000, calls: ai_calls, fail: false, merge_multi: false, fail_on: None, needs_key: false, ai: true,
        });
        let reg = Registry::new(vec![ai]);
        let ev = run(&db, &reg, &ids, &["ai"]).await;
        assert_eq!(ev[0].glossary_misses, vec!["林凡".to_string()]);
    }

    #[tokio::test]
    async fn global_terms_apply_to_every_novel() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["他有系统".to_string()]);
        db.with(|c| {
            Ok(c.execute("INSERT INTO glossary_terms (novel_id, source, target, origin) VALUES (NULL, '系统', 'System', 'local')", [])?)
        })
        .unwrap();
        let (e, _) = mock("a", 1000, false);
        let reg = Registry::new(vec![e]);
        assert_eq!(run(&db, &reg, &ids, &["a"]).await[0].text.as_deref(), Some("T:他有System"));
    }

    #[tokio::test]
    async fn ai_engine_gets_terms_in_request_and_ignored_terms_are_flagged() {
        let db = Db::open_in_memory().unwrap();
        let ids = seed(&db, &["林凡说".to_string(), "天气好".to_string()]);
        add_terms(&db, &[("林凡", "Lin Fan")]);
        let calls = Arc::new(AtomicUsize::new(0));
        let e: Arc<dyn Engine> = Arc::new(MockEngine {
            id: "ai", limit: 1000, calls, fail: false, merge_multi: false, fail_on: None, needs_key: false, ai: true,
        });
        let reg = Registry::new(vec![e]);
        let events = run(&db, &reg, &ids, &["ai"]).await;
        // The mock ignores the glossary, so the paragraph text is unchanged and the term is missed.
        assert_eq!(events[0].text.as_deref(), Some("T:林凡说"));
        assert_eq!(events[0].glossary_misses, vec!["林凡".to_string()]);
        assert!(events[1].glossary_misses.is_empty());
        // Cached results carry the flag too.
        let again = run(&db, &reg, &ids, &["ai"]).await;
        assert_eq!(again, events);
        let json = serde_json::to_value(&events[0]).unwrap();
        assert_eq!(json["glossaryMisses"][0], "林凡");
        assert!(serde_json::to_value(&events[1]).unwrap().get("glossaryMisses").is_none());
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

    #[tokio::test]
    async fn merged_lines_split_and_retry_down_to_singles() {
        let db = Db::open_in_memory().unwrap();
        let texts: Vec<String> = ["一", "二", "三", "四", "五"].iter().map(|s| s.to_string()).collect();
        let ids = seed(&db, &texts);
        let reg = Registry::new(vec![mock_with("m", 1000, true, None)]);
        let events = run(&db, &reg, &ids, &["m"]).await;
        assert_eq!(events.len(), 5);
        for (ev, (id, t)) in events.iter().zip(ids.iter().zip(&texts)) {
            assert_eq!(ev.paragraph_id, *id);
            assert_eq!(ev.text.as_deref(), Some(format!("T:{t}").as_str()));
        }
    }

    #[tokio::test]
    async fn real_error_still_fails_the_rest() {
        let db = Db::open_in_memory().unwrap();
        let texts: Vec<String> = ["一", "二", "三", "四"].iter().map(|s| s.to_string()).collect();
        let ids = seed(&db, &texts);
        // Merges multi-paragraph requests, and the single paragraph "三" is a real error.
        let reg = Registry::new(vec![mock_with("m", 1000, true, Some("三"))]);
        let events = run(&db, &reg, &ids, &["m"]).await;
        assert_eq!(events.len(), 4);
        // 一 and 二 translate; 三 fails with the real error; 四 (later) gets it too.
        assert!(events[0].text.is_some() && events[1].text.is_some());
        for ev in &events[2..] {
            assert_eq!(ev.error.as_ref().unwrap().kind, "rateLimited");
        }
    }

    #[test]
    fn oversized_paragraph_gets_its_own_chunk() {
        let ps: Vec<Para> = [10, 500, 10]
            .iter()
            .enumerate()
            .map(|(i, n)| Para { id: i as i64, novel_id: 1, text: "x".repeat(*n), lang: Some(Lang::Zh) })
            .collect();
        let refs: Vec<&Para> = ps.iter().collect();
        assert_eq!(chunk(&refs, 100).iter().map(|c| c.len()).collect::<Vec<_>>(), vec![1, 1, 1]);
    }

    #[tokio::test]
    async fn keys_never_in_list_engines_or_settings() {
        crate::keys::use_mock_store();
        let db = Db::open_in_memory().unwrap();
        crate::keys::set_engine_key("a".into(), "SECRET123".into()).unwrap();
        let e: Arc<dyn Engine> = Arc::new(MockEngine {
            id: "a",
            limit: 100,
            calls: Arc::new(AtomicUsize::new(0)),
            fail: false,
            merge_multi: false,
            fail_on: None,
            needs_key: true,
            ai: false,
        });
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
