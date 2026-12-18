//! Runs every passage through each engine with the app's own `translate::run_translate`,
//! then has the judge score the outputs.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::agreement::{self, SheetOutput, SheetPassage};
use super::corpus::{self, Passage};
use super::cost::{self, Prices};
use super::judge::{self, Failure, Judge, Scores};
use super::report::{self, Adherence, EngineResult, JudgeResult, Output, PassageError, Results, Sample, Tokens};
use super::usage::{self, Usage};
use super::{mock, shuffled};
use crate::db::{Db, settings};
use crate::engines::manage::{EngineCfg, EngineSettings};
use crate::engines::registry::Registry;
use crate::engines::{GlossEntry, claude, gemini, http, openai_compat};
use crate::glossary::{self, Glossary};
use crate::translate::{self, TranslationEvent};

pub struct Plan {
    pub root: PathBuf,
    pub date: String,
    pub engines: Vec<String>,
    pub models: HashMap<String, String>,
    pub base_urls: HashMap<String, String>,
    pub judge: Option<Judge>,
    /// `--judge` was given, so mock outputs are judged too.
    pub judge_explicit: bool,
    pub max_usd: f64,
    pub update_readme: bool,
    /// The pause before retrying a rate-limited passage.
    pub retry_wait: Duration,
}

pub struct Outcome {
    pub results: Results,
    /// Name of the results file and rating sheet, without extension.
    pub stem: String,
    pub sheet: bool,
}

/// A model id safe to record: anything that looks like a path or address is cut down
/// to its file name.
pub fn model_name(engine: &str, id: &str) -> String {
    let id = id.trim();
    let lower = id.to_lowercase();
    let path = id.contains(['/', '\\'])
        && (engine == "local"
            || id.contains('\\')
            || id.starts_with(['/', '~', '.'])
            || id.as_bytes().get(1) == Some(&b':')
            || id.contains("://")
            || [".gguf", ".bin", ".safetensors"].iter().any(|x| lower.ends_with(x)));
    if !path {
        return id.to_string();
    }
    id.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or_default().to_string()
}

struct EngineRun {
    id: String,
    ai: bool,
    model: String,
    ok: usize,
    errors: Vec<PassageError>,
    adherence: Adherence,
    latencies: Vec<u64>,
    tokens: Tokens,
    cost: Option<f64>,
    basis: &'static str,
}

/// The configured model for the engine's settings, and the id to record.
async fn resolve_model(plan: &Plan, id: &str) -> Result<(Option<String>, String), String> {
    let fixed = match id {
        mock::ID => Some("mock"),
        "google_free" | "bing_free" => Some("unofficial web endpoint"),
        "deepl" | "google_cloud" | "azure" => Some("API (no model id)"),
        _ => None,
    };
    if let Some(f) = fixed {
        return Ok((None, f.to_string()));
    }
    if let Some(m) = plan.models.get(id).map(|m| m.trim()).filter(|m| !m.is_empty()) {
        return Ok((Some(m.to_string()), model_name(id, m)));
    }
    match id {
        "gemini" => Ok((None, gemini::DEFAULT_MODEL.to_string())),
        "claude" => Ok((None, claude::DEFAULT_MODEL.to_string())),
        "local" => {
            let base = plan.base_urls.get(id).map(String::as_str).unwrap_or(openai_compat::LOCAL_BASE);
            let mut rb = http::client().get(http::join(base, "models"));
            if let Some(key) = crate::keys::get(id).filter(|k| !k.trim().is_empty()) {
                rb = rb.header("Authorization", format!("Bearer {}", key.trim()));
            }
            let reply = http::send_json(rb)
                .await
                .map_err(|e| format!("can't ask the local server for its model ({}); start it or check --base-url", e.kind()))?;
            let m = reply
                .pointer("/data/0/id")
                .and_then(|m| m.as_str())
                .ok_or("the local server has no model loaded")?
                .to_string();
            let name = model_name(id, &m);
            Ok((Some(m), name))
        }
        _ => Err(format!("{id} needs a model: pass --model {id}=<model id>")),
    }
}

struct Seeded {
    db: Db,
    /// The paragraph ids of each passage.
    ids: Vec<Vec<i64>>,
    glossary: Glossary,
    terms: usize,
}

/// An in-memory database like the app's: one novel, one chapter per passage, the
/// glossary and the engine settings.
fn seed(passages: &[Passage], glossary_csv: &str, config: &EngineSettings) -> Result<Seeded, String> {
    let db = Db::open_in_memory().map_err(|e| e.to_string())?;
    let config = serde_json::to_value(config).map_err(|e| e.to_string())?;
    let (ids, glossary, terms) = db
        .with(|c| {
            c.execute("INSERT INTO novels (id, title_src, source_lang) VALUES (1, 'bench', 'zh')", [])?;
            let mut all = Vec::new();
            for (n, passage) in passages.iter().enumerate() {
                c.execute("INSERT INTO chapters (id, novel_id, number) VALUES (?1, 1, ?1)", [n as i64 + 1])?;
                let mut ids = Vec::new();
                for (i, text) in passage.paragraphs.iter().enumerate() {
                    c.execute(
                        "INSERT INTO paragraphs (chapter_id, raw_version, idx, text) VALUES (?1, 1, ?2, ?3)",
                        rusqlite::params![n as i64 + 1, i as i64, text],
                    )?;
                    ids.push(c.last_insert_rowid());
                }
                all.push(ids);
            }
            let imported = glossary::import_text(c, None, glossary_csv)?;
            settings::set(c, "engines", &config)?;
            Ok((all, glossary::load_glossary(c, 1)?, imported.added))
        })
        .map_err(|e| e.to_string())?;
    Ok(Seeded { db, ids, glossary, terms })
}

/// One translation of one passage by one engine, as the app would run it.
async fn call(db: &Db, registry: &Registry, ids: &[i64], engine: &str) -> (Vec<TranslationEvent>, Usage, u64) {
    let events = Mutex::new(Vec::new());
    let engines = [engine.to_string()];
    let emit = |e: TranslationEvent| {
        if let Ok(mut all) = events.lock() {
            all.push(e);
        }
    };
    let start = Instant::now();
    let ((), used) = usage::collect(translate::run_translate(db, registry, ids, &engines, &emit)).await;
    let ms = start.elapsed().as_millis() as u64;
    let mut events = events.into_inner().unwrap_or_default();
    events.sort_by_key(|e| ids.iter().position(|&i| i == e.paragraph_id));
    (events, used, ms)
}

/// Forgets cached translations, so a retried passage is translated and timed whole.
fn forget(db: &Db, ids: &[i64], engine: &str) -> Result<(), String> {
    db.with(|c| {
        for id in ids {
            c.execute("DELETE FROM engine_results WHERE paragraph_id = ?1 AND engine_id = ?2", rusqlite::params![id, engine])?;
        }
        Ok(())
    })
    .map_err(|e| e.to_string())
}

fn over_budget(spent: f64, max: f64) -> Option<String> {
    (spent > max).then(|| format!("stopped: spent ${spent:.4}, over the --max-usd limit of ${max}"))
}

/// Adds one call's model, tokens and cost to the engine's totals.
fn account(run: &mut EngineRun, used: &Usage, events: &[TranslationEvent], sent: &[usize], prices: &Prices, spent: &mut f64) {
    if let Some(m) = &used.model {
        run.model = model_name(&run.id, m);
    }
    run.tokens.input += used.input;
    run.tokens.output += used.output;
    // Characters count only for paragraphs that came back.
    let chars: usize = ids_sent(events, sent);
    let answered = events.iter().any(|e| e.error.is_none());
    let (cost, basis) = prices.call(&run.id, &run.model, used, chars, answered);
    match cost {
        Some(c) => {
            *spent += c;
            if run.cost.is_some() {
                run.basis = basis;
            }
            run.cost = run.cost.map(|total| total + c);
        }
        None => {
            run.cost = None;
            run.basis = basis;
        }
    }
}

fn ids_sent(events: &[TranslationEvent], sent: &[usize]) -> usize {
    events.iter().zip(sent).filter(|(e, _)| e.error.is_none()).map(|(_, n)| n).sum()
}

/// Why a passage failed, if any paragraph has an error or no text.
fn failure(events: &[TranslationEvent], paragraphs: usize) -> Option<String> {
    if events.len() != paragraphs {
        return Some("missingResult".to_string());
    }
    events.iter().find_map(|e| match (&e.error, &e.text) {
        (Some(err), _) => Some(err.kind.clone()),
        (None, Some(t)) if !t.trim().is_empty() => None,
        _ => Some("emptyOutput".to_string()),
    })
}

pub async fn run(plan: &Plan, registry: &Registry) -> Result<Outcome, String> {
    if plan.engines.is_empty() {
        return Err("no engines to run".into());
    }
    if plan.update_readme {
        if plan.engines.iter().any(|e| e == mock::ID) {
            return Err("--update-readme is refused for a run that includes the mock engine".into());
        }
        report::check_readme(&plan.root)?;
    }
    let corpus = corpus::load(&plan.root)?;
    let prices = cost::load(&plan.root)?;

    let mut config = EngineSettings::default();
    let mut runs: Vec<EngineRun> = Vec::new();
    for id in &plan.engines {
        let engine = registry.get(id).ok_or_else(|| format!("unknown engine \"{id}\""))?;
        if runs.iter().any(|r| &r.id == id) {
            return Err(format!("engine \"{id}\" is listed twice"));
        }
        if engine.needs_key() && crate::keys::get(id).is_none() {
            return Err(format!("no key for {id}: save it in the app, or set TRANSTATO_BENCH_KEY_{}", id.to_uppercase()));
        }
        let (configured, model) = resolve_model(plan, id).await?;
        config.config.insert(
            id.clone(),
            EngineCfg { base_url: plan.base_urls.get(id).cloned(), model: configured, region: None },
        );
        let (_, basis) = prices.call(id, &model, &Usage::default(), 0, false);
        if basis == cost::NO_PRICE {
            println!("warning: no price listed for {id}; --max-usd can't count it");
        }
        runs.push(EngineRun {
            id: id.clone(),
            ai: engine.is_ai(),
            model,
            ok: 0,
            errors: Vec::new(),
            adherence: Adherence::default(),
            latencies: Vec::new(),
            tokens: Tokens::default(),
            cost: Some(0.0),
            basis,
        });
    }

    let judged = |id: &str| id != mock::ID || plan.judge_explicit;
    let judge = plan.judge.as_ref().filter(|_| runs.iter().any(|r| judged(&r.id)));
    let refuse = |runs: &[EngineRun], judge: &Judge| {
        match runs.iter().find(|r| judged(&r.id) && judge::collides(&judge.model, &r.model)) {
            Some(r) => Err(format!(
                "the judge model {} is the model of the {} engine; pick another with --judge-model",
                judge.model, r.id
            )),
            None => Ok(()),
        }
    };
    let mut rubric = String::new();
    if let Some(j) = judge {
        if j.model.trim().is_empty() {
            return Err("--judge-model is empty".into());
        }
        refuse(&runs, j)?;
        rubric = std::fs::read_to_string(plan.root.join("bench").join("rubric.md"))
            .map_err(|e| format!("can't read bench/rubric.md: {}", e.kind()))?;
    }

    // Files are never written over earlier results or ratings.
    let stem = (1..)
        .map(|n| if n == 1 { plan.date.clone() } else { format!("{}-{n}", plan.date) })
        .find(|s| !report::path(&plan.root, s).exists() && !agreement::is_rated(&plan.root, s))
        .unwrap_or_else(|| plan.date.clone());

    let seeded = seed(&corpus.passages, &corpus.glossary_csv, &config)?;
    let total = corpus.passages.len();
    let mut outputs: Vec<Output> = Vec::new();
    let mut sheet: Vec<SheetPassage> = Vec::new();
    let mut spent = 0.0;
    let mut judge_cost = Some(0.0);
    let mut unjudged = 0;
    let mut stopped: Option<String> = None;

    'passages: for (n, passage) in corpus.passages.iter().enumerate() {
        let ids = &seeded.ids[n];
        let matched: Vec<_> = passage.paragraphs.iter().map(|p| glossary::find(&seeded.glossary, p)).collect();
        let first_output = outputs.len();
        for run in &mut runs {
            stopped = over_budget(spent, plan.max_usd);
            if stopped.is_some() {
                break 'passages;
            }
            // What the app sends: AI engines get the text, others the substituted text.
            let sent: Vec<usize> = passage
                .paragraphs
                .iter()
                .zip(&matched)
                .map(|(p, m)| if run.ai { p.chars().count() } else { glossary::substitute(m).chars().count() })
                .collect();
            let (mut events, used, mut ms) = call(&seeded.db, registry, ids, &run.id).await;
            account(run, &used, &events, &sent, &prices, &mut spent);
            if events.iter().any(|e| e.error.as_ref().is_some_and(|x| x.kind == "rateLimited")) {
                stopped = over_budget(spent, plan.max_usd);
                if stopped.is_none() {
                    println!("{}: rate limited, waiting {} s", run.id, plan.retry_wait.as_secs());
                    tokio::time::sleep(plan.retry_wait).await;
                    forget(&seeded.db, ids, &run.id)?;
                    let (again, used, again_ms) = call(&seeded.db, registry, ids, &run.id).await;
                    account(run, &used, &again, &sent, &prices, &mut spent);
                    (events, ms) = (again, again_ms);
                }
            }

            if let Some(kind) = failure(&events, passage.paragraphs.len()) {
                println!("[{}/{total}] {} {}: failed ({kind})", n + 1, run.id, passage.id);
                run.errors.push(PassageError { passage: passage.id.clone(), kind });
                continue;
            }
            let terms: usize = matched.iter().map(|m| m.terms.len()).sum();
            let missed: Vec<String> = events.iter().flat_map(|e| e.glossary_misses.clone()).collect();
            run.adherence.total += terms;
            run.adherence.kept += terms.saturating_sub(missed.len());
            run.ok += 1;
            run.latencies.push(ms);
            println!("[{}/{total}] {} {}: ok ({:.1} s)", n + 1, run.id, passage.id, ms as f64 / 1000.0);
            outputs.push(Output {
                passage: passage.id.clone(),
                engine: run.id.clone(),
                paragraphs: events.into_iter().filter_map(|e| e.text).collect(),
                missed_terms: missed,
                scores: None,
            });
        }

        let Some(j) = judge else { continue };
        let mut order: Vec<usize> = (first_output..outputs.len()).filter(|&i| judged(&outputs[i].engine)).collect();
        if order.is_empty() {
            continue;
        }
        // A reply may have named a model that the configured id didn't.
        if let Err(e) = refuse(&runs, j) {
            stopped = Some(e);
            break;
        }
        shuffled(&mut order, &passage.id);
        let source = passage.paragraphs.join("\n");
        let mut terms: Vec<&GlossEntry> = Vec::new();
        for t in matched.iter().flat_map(|m| m.terms.iter().copied()) {
            if !terms.iter().any(|&x| std::ptr::eq(x, t)) {
                terms.push(t);
            }
        }
        let texts: Vec<String> = order.iter().map(|&i| outputs[i].paragraphs.join("\n")).collect();
        let prompt = judge::prompt(&rubric, &source, &terms, &texts.iter().map(String::as_str).collect::<Vec<_>>());
        let mut scores: Option<Vec<Scores>> = None;
        for attempt in 1..=2 {
            stopped = over_budget(spent, plan.max_usd);
            if stopped.is_some() {
                break 'passages;
            }
            let answer = j.ask(&prompt, &prices).await;
            match answer.cost {
                Some(c) => {
                    spent += c;
                    judge_cost = judge_cost.map(|total| total + c);
                }
                None => judge_cost = None,
            }
            let problem = match answer.text {
                Ok(text) => {
                    scores = judge::parse_scores(&text, order.len());
                    if scores.is_some() {
                        break;
                    }
                    "the reply was not the requested JSON".to_string()
                }
                Err(Failure::Call(m)) => m,
                Err(Failure::Fatal(m)) => {
                    stopped = Some(m);
                    break 'passages;
                }
            };
            println!("judge {} (try {attempt}): {problem}", passage.id);
        }
        let Some(scores) = scores else {
            unjudged += 1;
            continue;
        };
        let mut rows = Vec::new();
        for (&i, s) in order.iter().zip(&scores) {
            outputs[i].scores = Some(*s);
            if outputs[i].engine != mock::ID {
                rows.push(SheetOutput {
                    engine: outputs[i].engine.clone(),
                    translation: outputs[i].paragraphs.join("\n"),
                    judge_score: s.mean(),
                });
            }
        }
        sheet.push(SheetPassage { id: passage.id.clone(), source, outputs: rows });
    }

    let engines = runs
        .into_iter()
        .map(|r| {
            let scores: Vec<Scores> = outputs.iter().filter(|o| o.engine == r.id).filter_map(|o| o.scores).collect();
            EngineResult {
                quality: report::quality(&scores),
                latency_ms: report::latency(r.latencies),
                id: r.id,
                model: r.model,
                passages_ok: r.ok,
                passages_failed: r.errors.len(),
                errors: r.errors,
                adherence: r.adherence,
                tokens: r.tokens,
                cost_usd: r.cost,
                cost_basis: r.basis.to_string(),
            }
        })
        .collect();
    let results = Results {
        date: plan.date.clone(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        passages: Sample { count: total, chars: corpus.passages.iter().map(Passage::chars).sum() },
        glossary_terms: seeded.terms,
        engines,
        judge: judge.map(|j| JudgeResult {
            kind: j.kind.name().to_string(),
            model: model_name("judge", &j.model),
            cost_usd: judge_cost,
            unjudged_passages: unjudged,
        }),
        agreement: None,
        outputs,
        prices_as_of: prices.as_of.clone(),
        stopped,
    };
    report::save(&plan.root, &stem, &results)?;
    let sheet = agreement::write_sheet(&plan.root, &stem, sheet)?;
    if plan.update_readme && results.stopped.is_none() {
        report::update_readme(&plan.root, &results)?;
    }
    Ok(Outcome { results, stem, sheet })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::judge::Kind;
    use crate::engines::{Engine, EngineConfig, EngineError, TranslateRequest};
    use async_trait::async_trait;
    use serde_json::json;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Always fails, returns empty text, or is rate limited `limited` times first.
    struct Fake {
        id: &'static str,
        fail: bool,
        empty: bool,
        limited: AtomicUsize,
    }

    fn fake(id: &'static str, fail: bool, empty: bool, limited: usize) -> Arc<dyn Engine> {
        Arc::new(Fake { id, fail, empty, limited: AtomicUsize::new(limited) })
    }

    #[async_trait]
    impl Engine for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn display_name(&self) -> &'static str {
            "Fake"
        }
        fn needs_key(&self) -> bool {
            false
        }
        fn max_chars_per_request(&self) -> usize {
            6000
        }
        async fn translate(&self, req: &TranslateRequest, _: &EngineConfig) -> Result<Vec<String>, EngineError> {
            if self.limited.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok() {
                return Err(EngineError::RateLimited);
            }
            if self.fail {
                return Err(EngineError::Blocked);
            }
            Ok(req.paragraphs.iter().map(|p| if self.empty { String::new() } else { format!("T:{p}") }).collect())
        }
    }

    /// Two passages: one term is swapped in, one is left for the engine to lose.
    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let bench = dir.path().join("bench");
        std::fs::create_dir_all(bench.join("passages")).unwrap();
        std::fs::write(bench.join("passages").join("01-a.txt"), "林凡说。\n天气好。\n").unwrap();
        std::fs::write(bench.join("passages").join("02-b.txt"), "魔教来了。\n").unwrap();
        std::fs::write(
            bench.join("glossary.csv"),
            "Category,Original Term,English,Other English,Notes,Details,Chapters,Gender,Swap\n\
             Character,林凡,Lin Fan,,,,,,\nPlace,魔教,Demon Sect,,,,,,no\n",
        )
        .unwrap();
        std::fs::write(bench.join("rubric.md"), "RUBRIC").unwrap();
        dir
    }

    fn plan(root: &Path, engines: &[&str]) -> Plan {
        crate::keys::use_mock_store();
        Plan {
            root: root.to_path_buf(),
            date: "2026-01-02".into(),
            engines: engines.iter().map(|s| s.to_string()).collect(),
            models: HashMap::new(),
            base_urls: HashMap::new(),
            judge: None,
            judge_explicit: false,
            max_usd: 5.0,
            update_readme: false,
            retry_wait: Duration::ZERO,
        }
    }

    fn registry() -> Registry {
        let mut engines = Registry::default_engines();
        engines.push(Arc::new(mock::Mock));
        Registry::new(engines)
    }

    fn openai_judge(server: &MockServer) -> Judge {
        Judge { kind: Kind::OpenAi { base_url: server.uri() }, model: "judge-x".into() }
    }

    fn chat(content: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "model": "judge-x",
            "choices": [{"message": {"content": content}}],
            "usage": {"prompt_tokens": 1_000_000, "completion_tokens": 0},
        }))
    }

    const TWO: &str = r#"{"scores":{"A":{"accuracy":4,"fluency":4,"consistency":4},"B":{"accuracy":2,"fluency":2,"consistency":2}}}"#;

    #[tokio::test]
    async fn mock_run_writes_results_and_counts_misses_as_the_app_does() {
        let dir = repo();
        let out = run(&plan(dir.path(), &["mock"]), &registry()).await.unwrap();
        assert!(!out.sheet);
        let saved = report::load(dir.path(), "2026-01-02").unwrap();
        let e = &saved.engines[0];
        assert_eq!((e.passages_ok, e.passages_failed), (2, 0));
        // 林凡 is swapped in; 魔教 is not, so the mock leaves it untranslated.
        assert_eq!(e.adherence, Adherence { kept: 1, total: 2 });
        assert_eq!(saved.outputs[0].paragraphs, ["mock: Lin Fan说。", "mock: 天气好。"]);
        assert_eq!(saved.outputs[1].missed_terms, ["魔教"]);
        assert_eq!(e.cost_usd, Some(0.0));
        assert!(saved.judge.is_none() && saved.stopped.is_none());
        // A second run keeps the first file.
        assert_eq!(run(&plan(dir.path(), &["mock"]), &registry()).await.unwrap().stem, "2026-01-02-2");
    }

    #[tokio::test]
    async fn failures_and_empty_outputs_are_failed_not_clean() {
        let dir = repo();
        let reg = Registry::new(vec![fake("bad", true, false, 0), fake("blank", false, true, 0), fake("busy", false, false, 1)]);
        let mut p = plan(dir.path(), &["bad", "blank", "busy"]);
        // These ids need a model before anything runs.
        assert!(run(&p, &reg).await.err().unwrap().contains("needs a model"));
        p.models = ["bad", "blank", "busy"].iter().map(|s| (s.to_string(), "m".to_string())).collect();
        let out = run(&p, &reg).await.unwrap().results;
        for e in &out.engines[..2] {
            assert_eq!((e.passages_ok, e.passages_failed), (0, 2), "{}", e.id);
            assert_eq!(e.adherence, Adherence::default());
            assert!(e.latency_ms.is_none() && e.quality.is_none());
        }
        assert!(out.engines[0].errors.iter().all(|e| e.kind == "blocked"));
        assert!(out.engines[1].errors.iter().all(|e| e.kind == "emptyOutput"));
        assert_eq!(out.engines[2].passages_ok, 2, "rate limit retried once");
        assert!(out.outputs.iter().all(|o| o.engine == "busy"));
    }

    #[tokio::test]
    async fn judged_run_scores_writes_a_sheet_and_refuses_its_own_model() {
        let dir = repo();
        let server = MockServer::start().await;
        Mock::given(method("POST")).and(path("/chat/completions")).respond_with(chat(TWO)).expect(2).mount(&server).await;
        let reg = Registry::new(vec![fake("a", false, false, 0), fake("b", false, false, 0)]);
        let mut p = plan(dir.path(), &["a", "b"]);
        p.models = [("a".to_string(), "m1".to_string()), ("b".to_string(), "judge-x-mini".to_string())].into();
        p.judge = Some(openai_judge(&server));
        assert!(run(&p, &reg).await.err().unwrap().contains("judge model"));
        assert!(server.received_requests().await.unwrap().is_empty());
        p.models.insert("b".into(), "m2".into());
        let out = run(&p, &reg).await.unwrap();
        assert!(out.sheet);
        let r = out.results;
        assert_eq!(r.judge.as_ref().unwrap().model, "judge-x");
        let q: f64 = r.engines.iter().map(|e| e.quality.as_ref().unwrap().accuracy).sum();
        assert_eq!(q, 6.0);
        for req in server.received_requests().await.unwrap() {
            let body = String::from_utf8(req.body).unwrap();
            assert!(body.contains("RUBRIC") && body.contains("Translation B"));
            assert!(!body.contains("m1") && !body.contains("m2"), "no engine models in the prompt");
        }
    }

    #[tokio::test]
    async fn a_bad_judge_reply_is_retried_then_unjudged() {
        let dir = repo();
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(chat("A wins")).expect(4).mount(&server).await;
        let mut p = plan(dir.path(), &["mock"]);
        p.judge = Some(openai_judge(&server));
        p.judge_explicit = true;
        let r = run(&p, &registry()).await.unwrap().results;
        assert_eq!(r.judge.unwrap().unjudged_passages, 2);
        assert!(r.engines[0].quality.is_none());
        assert!(r.outputs.iter().all(|o| o.scores.is_none()));
    }

    #[tokio::test]
    async fn the_budget_stops_the_run_and_keeps_partial_results() {
        let dir = repo();
        std::fs::write(
            dir.path().join("bench").join("prices.json"),
            r#"{"models":{"judge-x":{"inputPerMtok":10.0,"outputPerMtok":10.0}}}"#,
        )
        .unwrap();
        let server = MockServer::start().await;
        let one = r#"{"scores":{"A":{"accuracy":4,"fluency":4,"consistency":4}}}"#;
        Mock::given(method("POST")).respond_with(chat(one)).expect(1).mount(&server).await;
        let mut p = plan(dir.path(), &["mock"]);
        p.judge = Some(openai_judge(&server));
        p.judge_explicit = true;
        let r = run(&p, &registry()).await.unwrap().results;
        assert!(r.stopped.as_ref().unwrap().contains("--max-usd"));
        assert_eq!(r.judge.as_ref().unwrap().cost_usd, Some(10.0));
        assert_eq!(r.engines[0].passages_ok, 1);
        assert!(report::load(dir.path(), "2026-01-02").unwrap().stopped.is_some());
    }

    #[tokio::test]
    async fn update_readme_is_refused_for_mock() {
        let dir = repo();
        let mut p = plan(dir.path(), &["mock"]);
        p.update_readme = true;
        assert!(run(&p, &registry()).await.err().unwrap().contains("mock"));
        assert!(!report::path(dir.path(), "2026-01-02").exists());
    }

    #[tokio::test]
    async fn local_model_path_is_reduced_to_the_file_name() {
        let dir = repo();
        let server = MockServer::start().await;
        let model = "C:\\Models\\Qwen\\qwen4.gguf";
        Mock::given(method("GET"))
            .and(path("/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": model}]})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "model": "/srv/models/qwen4.gguf",
                "choices": [{"message": {"content": "[1] Lin Fan speaks.\n\n[2] Nice day."}}],
                "usage": {"prompt_tokens": 7, "completion_tokens": 3},
            })))
            .mount(&server)
            .await;
        std::fs::remove_file(dir.path().join("bench").join("passages").join("02-b.txt")).unwrap();
        let mut p = plan(dir.path(), &["local"]);
        p.base_urls.insert("local".into(), server.uri());
        let r = run(&p, &registry()).await.unwrap().results;
        assert_eq!(r.engines[0].model, "qwen4.gguf");
        assert_eq!(r.engines[0].passages_ok, 1);
        assert_eq!((r.engines[0].tokens.input, r.engines[0].tokens.output), (7, 3));
        let text = std::fs::read_to_string(report::path(dir.path(), "2026-01-02")).unwrap();
        assert!(!text.contains("Models") && !text.contains("srv") && !text.contains(&server.uri()));
        assert_eq!(model_name("openrouter", "meta-llama/llama-3"), "meta-llama/llama-3");
        assert_eq!(model_name("openai", "/m/x.gguf"), "x.gguf");
    }

    #[cfg(feature = "bench")]
    #[tokio::test]
    async fn results_hold_no_key_and_priced_engines_are_costed() {
        let dir = repo();
        std::fs::write(
            dir.path().join("bench").join("prices.json"),
            r#"{"as_of":"2026-01-01","models":{"gemini-2.5":{"inputPerMtok":1.0,"outputPerMtok":1.0}}}"#,
        )
        .unwrap();
        // SAFETY: only this test reads or writes this variable.
        unsafe { std::env::set_var("TRANSTATO_BENCH_KEY_GEMINI", "SECRET123") };
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "modelVersion": "gemini-2.5-flash",
                "candidates": [{"content": {"parts": [{"text": "[1] Lin Fan\n\n[2] Nice"}]}}],
                "usageMetadata": {"promptTokenCount": 500_000, "candidatesTokenCount": 500_000},
            })))
            .mount(&server)
            .await;
        std::fs::remove_file(dir.path().join("bench").join("passages").join("02-b.txt")).unwrap();
        let mut p = plan(dir.path(), &["gemini"]);
        p.base_urls.insert("gemini".into(), server.uri());
        let r = run(&p, &registry()).await.unwrap().results;
        assert_eq!(r.engines[0].cost_usd, Some(1.0));
        assert_eq!(r.engines[0].cost_basis, cost::BY_TOKENS);
        assert_eq!(r.prices_as_of.as_deref(), Some("2026-01-01"));
        let text = std::fs::read_to_string(report::path(dir.path(), "2026-01-02")).unwrap();
        assert!(!text.contains("SECRET123") && !text.contains(&server.uri()));
    }
}
