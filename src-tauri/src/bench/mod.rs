//! The translation benchmark (`bench` feature; never part of the shipped app).

mod agreement;
mod corpus;
mod cost;
mod judge;
mod mock;
mod report;
mod run;
pub(crate) mod usage;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::engines::registry::Registry;

const HELP: &str = "Translation benchmark.

  run [--engines a,b]        engines to measure (default google_free; mock needs no network)
      [--model id=MODEL]..   model of an engine
      [--base-url id=URL]..  address of an engine's server
      [--judge claude-cli|openai|none]   default claude-cli
      [--judge-model M]      default claude-sonnet-5-5
      [--judge-base-url URL] required with --judge openai
      [--max-usd N]          default 5
      [--update-readme]      put the table in README.md
  agreement <date> [--update-readme]     compare the filled rating sheet with the judge
  --help

Keys come from the app's key store, or TRANSTATO_BENCH_KEY_<ENGINE> (and _JUDGE).";

/// FNV-1a 64.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}

/// A shuffle that depends only on `seed`.
fn shuffled<T>(items: &mut [T], seed: &str) {
    let mut state = hash(seed) | 1;
    for i in (1..items.len()).rev() {
        // xorshift64
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        items.swap(i, (state % (i as u64 + 1)) as usize);
    }
}

fn repo_root() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    dir.parent().unwrap_or(dir).to_path_buf()
}

enum Command {
    Help,
    Run(Box<run::Plan>),
    Agreement { date: String, update_readme: bool },
}

fn pair(map: &mut HashMap<String, String>, flag: &str, value: &str) -> Result<(), String> {
    match value.split_once('=') {
        Some((id, v)) if !id.is_empty() && !v.is_empty() => {
            map.insert(id.to_string(), v.to_string());
            Ok(())
        }
        _ => Err(format!("{flag} takes engine=value")),
    }
}

fn parse(args: &[String]) -> Result<Command, String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(Command::Help);
    }
    let mut rest = args[1..].iter();
    match args[0].as_str() {
        "agreement" => {
            let usage = "usage: agreement <date> [--update-readme]";
            let (mut date, mut update_readme) = (None, false);
            for a in rest {
                match a.as_str() {
                    "--update-readme" => update_readme = true,
                    d if date.is_none() && !d.is_empty() && d.chars().all(|c| c.is_ascii_digit() || c == '-') => {
                        date = Some(d.to_string())
                    }
                    _ => return Err(usage.into()),
                }
            }
            Ok(Command::Agreement { date: date.ok_or(usage)?, update_readme })
        }
        "run" => {
            let mut plan = run::Plan {
                root: repo_root(),
                date: chrono::Local::now().format("%Y-%m-%d").to_string(),
                engines: vec!["google_free".to_string()],
                models: HashMap::new(),
                base_urls: HashMap::new(),
                judge: None,
                judge_explicit: false,
                max_usd: 5.0,
                update_readme: false,
                retry_wait: Duration::from_secs(60),
            };
            let (mut kind, mut model, mut base) = (None, judge::DEFAULT_MODEL.to_string(), None);
            while let Some(flag) = rest.next() {
                if flag == "--update-readme" {
                    plan.update_readme = true;
                    continue;
                }
                let value = rest.next().ok_or_else(|| format!("{flag} needs a value (see --help)"))?;
                match flag.as_str() {
                    "--engines" => {
                        plan.engines = value.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
                    }
                    "--model" => pair(&mut plan.models, flag, value)?,
                    "--base-url" => pair(&mut plan.base_urls, flag, value)?,
                    "--judge" => kind = Some(value.clone()),
                    "--judge-model" => model = value.clone(),
                    "--judge-base-url" => base = Some(value.clone()),
                    "--max-usd" => {
                        plan.max_usd = value
                            .parse()
                            .ok()
                            .filter(|n: &f64| n.is_finite() && *n >= 0.0)
                            .ok_or("--max-usd takes a number")?
                    }
                    other => return Err(format!("unknown option {other} (see --help)")),
                }
            }
            plan.judge_explicit = kind.is_some();
            let kind = match kind.as_deref().unwrap_or("claude-cli") {
                "none" => None,
                "claude-cli" => Some(judge::Kind::ClaudeCli),
                "openai" => Some(judge::Kind::OpenAi { base_url: base.ok_or("--judge openai needs --judge-base-url")? }),
                other => return Err(format!("unknown judge \"{other}\"")),
            };
            plan.judge = kind.map(|kind| judge::Judge { kind, model });
            Ok(Command::Run(Box::new(plan)))
        }
        other => Err(format!("unknown command \"{other}\" (see --help)")),
    }
}

fn agreement_command(root: &Path, date: &str, update_readme: bool) -> Result<(), String> {
    let mut results = report::load(root, date)?;
    let a = agreement::score_files(root, date)?;
    results.agreement = Some(a);
    report::save(root, date, &results)?;
    println!("rated {}, pairs {}, agreed {}, judge ties {}", a.rated, a.pairs, a.agreed, a.judge_ties);
    if a.pairs > 0 {
        println!("judge-human agreement: {:.0}%", a.agreed as f64 * 100.0 / a.pairs as f64);
    } else {
        println!("no comparable pairs yet: rate at least two outputs of a passage differently");
    }
    if update_readme {
        report::update_readme(root, &results)?;
    }
    Ok(())
}

pub fn cli(args: Vec<String>) -> Result<(), String> {
    match parse(&args)? {
        Command::Help => {
            println!("{HELP}");
            Ok(())
        }
        Command::Agreement { date, update_readme } => agreement_command(&repo_root(), &date, update_readme),
        Command::Run(plan) => {
            let mut engines = Registry::default_engines();
            engines.push(Arc::new(mock::Mock));
            let registry = Registry::new(engines);
            let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|e| e.to_string())?;
            let out = runtime.block_on(run::run(&plan, &registry))?;
            println!("\n{}", report::markdown(&out.results));
            println!("wrote bench/results/{}.json", out.stem);
            if out.sheet {
                println!("wrote bench/rating/{}-sheet.csv", out.stem);
            }
            match out.results.stopped {
                Some(reason) => Err(reason),
                None => Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_run_options() {
        let Ok(Command::Run(p)) = parse(&args("run")) else { panic!() };
        assert_eq!(p.engines, ["google_free"]);
        assert_eq!(p.judge.as_ref().unwrap().model, judge::DEFAULT_MODEL);
        assert!(!p.judge_explicit);
        let line = "run --engines mock,local --model local=m --base-url local=http://x/v1 --judge none --max-usd 1";
        let Ok(Command::Run(p)) = parse(&args(line)) else { panic!() };
        assert_eq!(p.engines, ["mock", "local"]);
        assert_eq!(p.base_urls["local"], "http://x/v1");
        assert!(p.judge.is_none() && p.judge_explicit && p.max_usd == 1.0);
        assert!(parse(&args("run --judge openai")).is_err());
        assert!(parse(&args("run --model local")).is_err());
        assert!(parse(&args("agreement ../x")).is_err());
    }

    #[test]
    fn shuffle_is_deterministic() {
        let mix = |seed: &str| {
            let mut v: Vec<u32> = (0..8).collect();
            shuffled(&mut v, seed);
            v
        };
        assert_eq!(mix("a"), mix("a"));
        assert_ne!(mix("a"), mix("b"));
    }
}
