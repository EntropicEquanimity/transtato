# Translation benchmark

How each Transtato engine does on web-novel text. The runner calls the app's own translation pipeline (`translate::run_translate`), so chunking, glossary prompts and glossary substitution are what a user gets.

## Test material

`passages/` holds 15 short Chinese passages in cultivation web-novel style, and `glossary.csv` their terms in Transtato's glossary layout. They are original, written for this benchmark, and licensed with the repository (GPL-3.0). No published novel is quoted.

**Status: AI-revised, read by a fluent reader.** The passages were drafted by an AI model, then revised by Claude Opus 5.5 on 2026-12-21 for continuity and wording (nine lines in eight passages; see the git history). A fluent reader (the owner) then read them on 2026-12-22 and found them natural; they were not corrected line by line.

## Running it

From the repository root, in PowerShell.

A free run with the default engine and a mock engine, without a judge:

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --features bench --example bench -- run --engines google_free,mock --judge none
```

The published run (unofficial Google, Gemini free key, local model):

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --features bench --example bench -- run --engines google_free,gemini,local --model gemini=gemini-3.5-flash-lite --base-url local=http://127.0.0.1:8080/v1 --update-readme
```

- **Gemini key:** the runner reads the key saved in Transtato's Settings. To use another, set `TRANSTATO_BENCH_KEY_GEMINI` in that terminal. Keys are never written to any file.
- **Local model:** start the server first, and point `--base-url local=` at it. Without the flag it uses Ollama's address. Make sure nothing else is using the server during the run: a shared server answers one request at a time, so other work makes the benchmark's requests wait, inflates latency and can push them past the app's 60-second request limit, which counts as a failed passage.
- **Paid engines:** add `deepl`, `claude`, `openai`, `deepseek` or `openrouter` to `--engines`. OpenAI, DeepSeek and OpenRouter also need `--model openai=<model id>`. A model with no entry in `prices.json` shows its cost as n/a, and the budget cap can't see it.
- **Judge:** by default `claude -p` with `claude-sonnet-5-5`, which uses your Claude Code sign-in. The judge can't be one of the judged models. If you include the `claude` engine, add `--judge-model claude-opus-5-5`.
- **Budget:** the run stops once known cost passes `--max-usd` (default 5).

## Rating the blind sample

The run writes `rating/<date>-sheet.csv`. Open it in a spreadsheet, give each row a score from 1 (unusable) to 5 (publishable as is) in the `score` column (half points such as 3.5 are fine), and save as CSV. Don't open the `-key.json` file beside it, which says which engine wrote what. Then:

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --features bench --example bench -- agreement <date> --update-readme
```

Agreement is the share of output pairs from the same passage that the judge ranks in the same order you do. Pairs you scored equally are left out.

## What the numbers mean

- **Glossary kept:** of the glossary terms found in each source paragraph, the share whose English (or a listed alternative) appears in the output. No AI judge: it is the app's own "output ignored a glossary term" check, a case-insensitive text match.
- For non-AI engines the app first writes the English term into the Chinese source (unless the term's rules say not to), so their glossary score measures that step plus the engine leaving the English alone.
- **Accuracy, fluency, consistency:** an LLM's scores against `rubric.md`. It sees shuffled, unlabelled translations.
- **Latency:** wall time to translate one passage through the app's pipeline. A hosted service may answer text it has seen before much faster (the unofficial Google endpoint did on a repeat run), so only a first run on new passages shows normal latency.
- **Cost:** from the token counts the provider returns and the list prices in `prices.json`. A free tier can make the real bill zero.
- A passage that failed or came back empty is counted as failed and left out of the other columns.
