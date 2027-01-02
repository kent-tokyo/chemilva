//! `chemilva mhlw`: the offline and LLM-assisted MHLW SDS commands ported from
//! `sdsforge` (commit 8c4d441). Network access happens only for `to-json`,
//! `assist`, URL inputs and `generate --enrich`.

mod eval;
mod evidence;
mod qc;
mod tasks;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chemilva_mhlw::{Language, SdsRoot, SourceCountry};
use clap::{Subcommand, ValueEnum};
use futures::stream::{self, StreamExt};

use tasks::{
    AssistParams, LogFn, Provider, Quality, RenderFormat, RenderParams, ToJsonParams,
    check_json_file_size, collect_files,
};

// ---------------------------------------------------------------------------
// CLI-specific enums (thin wrappers around tasks::{Provider, Quality, ...})
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, ValueEnum, Default)]
pub enum CliQuality {
    Low,
    #[default]
    Medium,
    High,
    /// Maximum output tokens (65 536) for very long SDS documents.
    Max,
}

impl From<CliQuality> for Quality {
    fn from(q: CliQuality) -> Self {
        match q {
            CliQuality::Low => Quality::Low,
            CliQuality::Medium => Quality::Medium,
            CliQuality::High => Quality::High,
            CliQuality::Max => Quality::Max,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CliLanguage {
    Ja,
    En,
    ZhCn,
    ZhTw,
    Ko,
}

impl From<CliLanguage> for Language {
    fn from(l: CliLanguage) -> Self {
        match l {
            CliLanguage::Ja => Language::Japanese,
            CliLanguage::En => Language::English,
            CliLanguage::ZhCn => Language::ChineseSimplified,
            CliLanguage::ZhTw => Language::ChineseTraditional,
            CliLanguage::Ko => Language::Korean,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CliCountry {
    /// Japan (JIS Z 7253 / MHLW)
    Jp,
    /// China (GB/T 16483)
    Cn,
    /// Taiwan (CNS 15030)
    Tw,
    /// Korea (K-GHS Rev.6)
    Kr,
    /// European Union (REACH Annex II)
    Eu,
    /// United States (OSHA HazCom)
    Us,
}

impl From<CliCountry> for SourceCountry {
    fn from(c: CliCountry) -> Self {
        match c {
            CliCountry::Jp => SourceCountry::Japan,
            CliCountry::Cn => SourceCountry::China,
            CliCountry::Tw => SourceCountry::Taiwan,
            CliCountry::Kr => SourceCountry::Korea,
            CliCountry::Eu => SourceCountry::Eu,
            CliCountry::Us => SourceCountry::UnitedStates,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum, Default)]
pub enum CliProvider {
    #[default]
    Anthropic,
    Openai,
    Gemini,
    Mistral,
    Groq,
    Cohere,
    Local,
}

impl From<CliProvider> for Provider {
    fn from(p: CliProvider) -> Self {
        match p {
            CliProvider::Anthropic => Provider::Anthropic,
            CliProvider::Openai => Provider::Openai,
            CliProvider::Gemini => Provider::Gemini,
            CliProvider::Mistral => Provider::Mistral,
            CliProvider::Groq => Provider::Groq,
            CliProvider::Cohere => Provider::Cohere,
            CliProvider::Local => Provider::Local,
        }
    }
}

/// `--to` value for `chemilva mhlw render`, named by clap's default
/// `ValueEnum` naming.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CliRenderFormat {
    Docx,
    Html,
    Pdf,
    Md,
    Txt,
    Xlsx,
}

impl From<CliRenderFormat> for RenderFormat {
    fn from(f: CliRenderFormat) -> Self {
        match f {
            CliRenderFormat::Docx => RenderFormat::Docx,
            CliRenderFormat::Html => RenderFormat::Html,
            CliRenderFormat::Pdf => RenderFormat::Pdf,
            CliRenderFormat::Md => RenderFormat::Markdown,
            CliRenderFormat::Txt => RenderFormat::Text,
            CliRenderFormat::Xlsx => RenderFormat::Xlsx,
        }
    }
}

// ---------------------------------------------------------------------------
// Clap CLI definition
// ---------------------------------------------------------------------------

/// `--source-kind` value for `sdsforge assist`. Assist v1 only accepts
/// supplier SDS documents — a typed, required (no default) enum so the
/// caller states out loud what kind of document `--source` is, since that
/// becomes `AssistRun::source_evidence_level`.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CliSourceKind {
    SupplierSds,
}

/// `--profile` value for `sdsforge generate`. Only `mhlw-v1` exists today —
/// a typed enum (rather than a free-form string) so requesting an
/// unsupported profile fails clearly through clap rather than silently
/// falling back to MHLW.
#[derive(Clone, Copy, Debug, ValueEnum, Default)]
pub enum CliGenerationProfile {
    #[default]
    MhlwV1,
}

#[derive(clap::Args, Debug)]
pub struct EvalCorpusArgs {
    /// Directory containing SDS files (any `extract-text` file format)
    #[arg(long)]
    input_dir: PathBuf,
    /// Output directory for all reports and generated JSON
    #[arg(long)]
    output_dir: PathBuf,
    /// Number of parallel workers
    #[arg(long, default_value = "8")]
    jobs: usize,
    /// Exit 1 if any HIGH or CRIT finding exists across the corpus
    #[arg(long)]
    strict_mhlw: bool,
    /// Run validation-driven correction pass (extra LLM call)
    #[arg(long)]
    correct: bool,
    /// Enrich CAS numbers via PubChem
    #[arg(long)]
    enrich: bool,
    #[arg(long)]
    lang: Option<CliLanguage>,
    #[arg(long)]
    country: Option<CliCountry>,
    #[arg(long, default_value = "anthropic")]
    provider: CliProvider,
    #[arg(long)]
    api_key: Option<String>,
    #[arg(long)]
    model: Option<String>,
    #[arg(long, default_value = "medium")]
    quality: CliQuality,
    #[arg(long)]
    base_url: Option<String>,
    /// Evaluate only the first N files
    #[arg(long)]
    max_files: Option<usize>,
}

#[derive(Subcommand, Debug)]
pub enum OcrModelsAction {
    /// Download the models now (about 44 MB), so that a later scan needs no network
    Fetch,
    /// Tell where the models are and check each file; fails unless all are ready
    Status,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Generate an SDS draft (official JSON + generation report + review report) from a product formulation
    Generate {
        /// Product formulation input (.json, .yaml, or .yml)
        #[arg(short, long)]
        input: PathBuf,
        /// Directory to write official_sds.json / generation_report.json / review_report.md
        #[arg(short, long)]
        output_dir: PathBuf,
        #[arg(long, value_enum, default_value = "mhlw-v1")]
        profile: CliGenerationProfile,
        /// Resolve CAS numbers through PubChem and normalize returned structures.
        /// Only CAS numbers are sent -- product name, concentrations, supplier, and
        /// evidence data never leave the machine.
        #[arg(long)]
        enrich: bool,
        /// Exit with a non-zero status if the generated draft is Blocked (artifacts are still written).
        #[arg(long)]
        strict: bool,
        /// Permit replacing existing generation artifacts in --output-dir.
        #[arg(long)]
        force: bool,
    },

    /// Convert a document, spreadsheet, scanned image or URL to MHLW standard JSON
    ToJson {
        #[arg(short, long, conflicts_with = "input_dir")]
        input: Option<String>,
        #[arg(long, conflicts_with = "input")]
        input_dir: Option<PathBuf>,
        #[arg(short, long, conflicts_with = "output_dir")]
        output: Option<PathBuf>,
        #[arg(long, conflicts_with = "output")]
        output_dir: Option<PathBuf>,
        /// API key (or set ANTHROPIC_API_KEY / OPENAI_API_KEY env var)
        #[arg(long, hide_env_values = true)]
        api_key: Option<String>,
        #[arg(long, value_enum)]
        lang: Option<CliLanguage>,
        /// Target country for country-specific extraction rules, validation, and compliance report.
        /// Inferred from --lang when omitted (zh-cn → cn, zh-tw → tw, ko → kr, ja → jp).
        #[arg(long, value_enum)]
        country: Option<CliCountry>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, value_enum, default_value = "anthropic")]
        provider: CliProvider,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long, value_enum, default_value = "medium")]
        quality: CliQuality,
        #[arg(long, default_value = "4")]
        concurrency: usize,
        #[arg(long)]
        enrich: bool,
        /// Run the validation-driven correction pass after primary extraction.
        ///
        /// Fixes invalid GHS H/P-codes via a targeted second LLM call and
        /// corrects CAS check-digit errors deterministically.
        #[arg(long)]
        correct: bool,
        /// Use the MHLW-recommended filename: SDS_<date>_<product_code>.json
        #[arg(long)]
        suggested_name: bool,
    },

    /// Propose Section 4 (first-aid measures) candidate values from a supplier SDS,
    /// for a human to review. Writes exactly one JSON proposal file — never touches
    /// official_sds.json, generation artifacts, or any ProductInput file.
    Assist {
        /// Supplier SDS document (any `extract-text` file format) — assist v1 accepts exactly one.
        #[arg(long)]
        source: PathBuf,
        /// What kind of document `--source` is. Assist v1 only accepts supplier-sds.
        #[arg(long, value_enum)]
        source_kind: CliSourceKind,
        /// SDS section to extract candidates for. Assist v1 only supports 4 (first-aid measures).
        #[arg(long)]
        section: u32,
        #[arg(long)]
        output: PathBuf,
        /// API key (or set ANTHROPIC_API_KEY / OPENAI_API_KEY env var)
        #[arg(long, hide_env_values = true)]
        api_key: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, value_enum, default_value = "anthropic")]
        provider: CliProvider,
        #[arg(long)]
        base_url: Option<String>,
    },

    /// Render a structured SDS/JSON document as DOCX, HTML, PDF, Markdown, text or XLSX
    Render {
        #[arg(short, long, conflicts_with = "input_dir")]
        input: Option<PathBuf>,
        #[arg(long, conflicts_with = "input")]
        input_dir: Option<PathBuf>,
        #[arg(short, long, conflicts_with = "output_dir")]
        output: Option<PathBuf>,
        #[arg(long, conflicts_with = "output")]
        output_dir: Option<PathBuf>,
        /// Output format
        #[arg(long, value_enum)]
        to: CliRenderFormat,
        /// Output language. Default: ja, except that DOCX follows the input's
        /// language.
        #[arg(long, value_enum)]
        lang: Option<CliLanguage>,
        /// Word template (.docx) — only used with `--to docx`
        #[arg(long)]
        template: Option<PathBuf>,
    },

    /// Validate a MHLW standard JSON file and report structural issues
    Validate {
        #[arg(short, long)]
        input: PathBuf,
        /// Output warnings as a JSON array (useful for CI)
        #[arg(long)]
        json: bool,
        /// Strict MHLW mode: exit 1 if any HIGH or CRIT finding is present
        #[arg(long)]
        strict_mhlw: bool,
    },

    /// Extract raw text from a document or URL (no LLM)
    ExtractText {
        #[arg(short, long)]
        input: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// For a PDF or an image: write the words with their places and, for
        /// scans, the OCR confidence, as JSON that `chemilva sds --extract` reads
        #[arg(long)]
        words: bool,
    },

    /// The OCR models that scans are read with
    OcrModels {
        #[command(subcommand)]
        action: OcrModelsAction,
    },

    /// Detect the language of an SDS document or URL
    DetectLang {
        #[arg(short, long)]
        input: String,
    },

    /// Convert a folder of SDS files and score the results
    EvalCorpus(EvalCorpusArgs),
}

/// Silence pdf-extract's caught panics and initialise logging.
fn init() {
    {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let file = info.location().map(|l| l.file()).unwrap_or("");
            if file.contains("pdf-extract") || file.contains("pdf_extract") {
                // Panic is caught upstream by catch_unwind — silently discard.
                return;
            }
            default_hook(info);
        }));
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();
}

/// Run one `chemilva mhlw` command. Failures that the command reports itself
/// exit 1, as in `sdsforge`.
pub fn run(command: Commands) -> anyhow::Result<()> {
    init();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(execute(command))
}

async fn execute(command: Commands) -> anyhow::Result<()> {
    let log: LogFn = tasks::stdout_log();
    match command {
        Commands::Generate {
            input,
            output_dir,
            profile: CliGenerationProfile::MhlwV1,
            enrich,
            strict,
            force,
        } => {
            let outcome = tasks::run_generate(
                tasks::GenerateParams {
                    input,
                    output_dir,
                    enrich,
                    force,
                },
                Arc::clone(&log),
            )
            .await?;

            if outcome.release_status == chemilva_mhlw::ReleaseStatus::Blocked {
                eprintln!(
                    "Release status: BLOCKED ({} blocking finding(s), {} unresolved field(s)) — see review_report.md",
                    outcome.blocking_findings_count, outcome.unresolved_count
                );
            }
            if strict && outcome.release_status == chemilva_mhlw::ReleaseStatus::Blocked {
                std::process::exit(1);
            }
        }

        Commands::EvalCorpus(args) => exec_eval_corpus(args).await?,

        Commands::Assist {
            source,
            source_kind: CliSourceKind::SupplierSds,
            section,
            output,
            api_key,
            model,
            provider,
            base_url,
        } => exec_assist(source, section, output, api_key, model, provider, base_url).await?,

        Commands::ToJson {
            input,
            input_dir,
            output,
            output_dir,
            api_key,
            lang,
            country,
            model,
            provider,
            base_url,
            quality,
            concurrency,
            enrich,
            correct,
            suggested_name,
        } => {
            exec_to_json(ToJsonArgs {
                input,
                input_dir,
                output,
                output_dir,
                api_key,
                lang,
                country,
                model,
                provider,
                base_url,
                quality,
                concurrency,
                enrich,
                correct,
                suggested_name,
            })
            .await?
        }

        Commands::Render {
            input,
            input_dir,
            output,
            output_dir,
            to,
            lang,
            template,
        } => exec_render(input, input_dir, output, output_dir, to, lang, template).await?,

        Commands::Validate {
            input,
            json,
            strict_mhlw,
        } => exec_validate(input, json, strict_mhlw).await?,

        Commands::ExtractText {
            input,
            output,
            words,
        } => exec_extract_text(input, output, words).await?,

        Commands::OcrModels { action } => exec_ocr_models(action).await?,

        Commands::DetectLang { input } => {
            use chemilva_mhlw::{
                detect_language_from_file, detect_language_from_url,
                detect_other_language_from_file, detect_other_language_from_url,
            };
            let is_url = input.starts_with("http://") || input.starts_with("https://");
            let other = if is_url {
                detect_other_language_from_url(&input).await?
            } else {
                detect_other_language_from_file(Path::new(&input)).await?
            };
            if let Some(code) = other {
                println!("Told by its section titles ({code})");
                return Ok(());
            }
            let lang = if is_url {
                detect_language_from_url(&input).await?
            } else {
                detect_language_from_file(Path::new(&input)).await?
            };
            println!("{} ({})", lang.name_en(), lang.bcp47());
        }
    }
    Ok(())
}

async fn exec_validate(input: PathBuf, json: bool, strict_mhlw: bool) -> anyhow::Result<()> {
    let log: LogFn = tasks::stdout_log();
    let findings = tasks::run_validate(input, Arc::clone(&log)).await?;
    if json {
        println!("{}", serde_json::to_string_pretty(&findings)?);
    }
    if strict_mhlw {
        let has_high_or_crit = findings
            .iter()
            .any(|f| f.level == "HIGH" || f.level == "CRIT");
        if has_high_or_crit {
            eprintln!("strict-mhlw: HIGH/CRIT findings present — see warnings above.");
            std::process::exit(1);
        }
    } else if !findings.is_empty() && !json {
        std::process::exit(1);
    }
    Ok(())
}

async fn exec_assist(
    source: PathBuf,
    section: u32,
    output: PathBuf,
    api_key: Option<String>,
    model: Option<String>,
    provider: CliProvider,
    base_url: Option<String>,
) -> anyhow::Result<()> {
    let log: LogFn = tasks::stdout_log();
    if section != 4 {
        anyhow::bail!("assist v1 only supports --section 4 (first-aid measures)");
    }
    let provider = Provider::from(provider);
    let api_key = resolve_api_key(api_key, provider)?;
    let model = model.unwrap_or_else(|| provider.default_model(Quality::Medium).to_string());

    tasks::run_assist(
        AssistParams {
            source,
            output,
            provider,
            api_key,
            model,
            base_url,
        },
        Arc::clone(&log),
    )
    .await?;
    Ok(())
}

async fn exec_ocr_models(action: OcrModelsAction) -> anyhow::Result<()> {
    use chemilva_mhlw::{OcrModelState, fetch_ocr_models, ocr_model_files};
    if matches!(action, OcrModelsAction::Fetch) {
        let manifest = fetch_ocr_models().await.map_err(anyhow::Error::msg)?;
        println!("{}", manifest.display());
        return Ok(());
    }
    let (dir, files) = ocr_model_files()
        .ok_or_else(|| anyhow::anyhow!("no cache directory for the OCR models"))?;
    println!("Directory: {}", dir.display());
    if let Some(value) = std::env::var_os("CHEMILVA_MOJIFOLIA_MODELS").filter(|v| !v.is_empty()) {
        println!(
            "CHEMILVA_MOJIFOLIA_MODELS={} is used in place of this directory",
            value.to_string_lossy()
        );
    }
    let mut not_ready = 0;
    for file in &files {
        let state = match file.state {
            OcrModelState::Ready => "ready",
            OcrModelState::Missing => "missing",
            OcrModelState::Different => "different",
        };
        not_ready += usize::from(file.state != OcrModelState::Ready);
        println!(
            "{state}\t{}\trevision {}\tsha256 {}",
            file.path.display(),
            file.revision,
            file.sha256
        );
    }
    anyhow::ensure!(
        not_ready == 0,
        "{not_ready} of {} files are not ready; run `chemilva mhlw ocr-models fetch`",
        files.len()
    );
    Ok(())
}

async fn exec_extract_text(
    input: String,
    output: Option<PathBuf>,
    words: bool,
) -> anyhow::Result<()> {
    use anyhow::Context as _;
    use chemilva_mhlw::{extract_text, extract_text_from_url, extract_words};
    let is_url = input.starts_with("http://") || input.starts_with("https://");
    let text = if words {
        anyhow::ensure!(!is_url, "--words reads a file, not a URL");
        let pages = extract_words(Path::new(&input)).await?;
        serde_json::to_string(&serde_json::json!({ "pages": pages }))? + "\n"
    } else if is_url {
        extract_text_from_url(&input).await?
    } else {
        extract_text(Path::new(&input)).await?
    };
    match output {
        Some(path) => {
            std::fs::write(&path, &text).with_context(|| format!("writing {}", path.display()))?;
            eprintln!("Saved text to {}", path.display());
        }
        None => print!("{text}"),
    }
    Ok(())
}

struct ToJsonArgs {
    input: Option<String>,
    input_dir: Option<PathBuf>,
    output: Option<PathBuf>,
    output_dir: Option<PathBuf>,
    api_key: Option<String>,
    lang: Option<CliLanguage>,
    country: Option<CliCountry>,
    model: Option<String>,
    provider: CliProvider,
    base_url: Option<String>,
    quality: CliQuality,
    concurrency: usize,
    enrich: bool,
    correct: bool,
    suggested_name: bool,
}

async fn exec_to_json(args: ToJsonArgs) -> anyhow::Result<()> {
    let ToJsonArgs {
        input,
        input_dir,
        output,
        output_dir,
        api_key,
        lang,
        country,
        model,
        provider,
        base_url,
        quality,
        concurrency,
        enrich,
        correct,
        suggested_name,
    } = args;
    let log: LogFn = tasks::stdout_log();
    let provider = Provider::from(provider);
    let quality = Quality::from(quality);
    let api_key = resolve_api_key(api_key, provider)?;
    let model = model.unwrap_or_else(|| provider.default_model(quality).to_string());
    let country = country.map(SourceCountry::from);

    eprintln!(
        "Quality: {} (max_chars={}, max_tokens={}, model={})",
        quality.label(),
        quality.max_chars(),
        quality.max_tokens(),
        model
    );

    let params = |input: String, output: PathBuf| ToJsonParams {
        input,
        output,
        provider,
        api_key: api_key.clone(),
        model: model.clone(),
        quality,
        lang: lang.map(Language::from),
        country,
        base_url: base_url.clone(),
        enrich,
        correct,
        use_suggested_filename: suggested_name,
    };
    match (input, input_dir) {
        (Some(input), None) => {
            let output = output.ok_or_else(|| anyhow::anyhow!("--output required"))?;
            tasks::run_to_json(params(input, output), log).await?;
        }
        (None, Some(dir)) => {
            let out_dir = output_dir.ok_or_else(|| anyhow::anyhow!("--output-dir required"))?;
            std::fs::create_dir_all(&out_dir)?;
            batch_to_json(&dir, &out_dir, concurrency, params).await;
        }
        _ => anyhow::bail!("Specify either --input or --input-dir"),
    }
    Ok(())
}

async fn exec_render(
    input: Option<PathBuf>,
    input_dir: Option<PathBuf>,
    output: Option<PathBuf>,
    output_dir: Option<PathBuf>,
    to: CliRenderFormat,
    lang: Option<CliLanguage>,
    template: Option<PathBuf>,
) -> anyhow::Result<()> {
    let log: LogFn = tasks::stdout_log();
    let requested = lang.map(Language::from);
    let lang = requested.unwrap_or_default();
    let format = RenderFormat::from(to);
    match (input, input_dir) {
        (Some(input), None) => {
            let output = output.ok_or_else(|| anyhow::anyhow!("--output required"))?;
            tasks::run_render(
                RenderParams {
                    input,
                    output,
                    lang: requested,
                    format,
                    template,
                },
                Arc::clone(&log),
            )
            .await?;
        }
        (None, Some(dir)) => {
            let out_dir = output_dir.ok_or_else(|| anyhow::anyhow!("--output-dir required"))?;
            std::fs::create_dir_all(&out_dir)?;
            let extension = format.extension();
            match format {
                RenderFormat::Docx => batch_convert(&dir, &out_dir, extension, None, |i, o| {
                    json_to_docx(i, o, requested, template.as_deref())
                }),
                RenderFormat::Html => batch_convert(&dir, &out_dir, extension, None, |i, o| {
                    json_to_html(i, o, lang)
                }),
                RenderFormat::Pdf => batch_convert(&dir, &out_dir, extension, None, |i, o| {
                    json_to_pdf(i, o, lang)
                }),
                RenderFormat::Markdown | RenderFormat::Text | RenderFormat::Xlsx => {
                    batch_convert(&dir, &out_dir, extension, Some("sds"), |i, o| {
                        tasks::export_file(i, o, lang, format)
                    })
                }
            }
        }
        _ => anyhow::bail!("Specify either --input or --input-dir"),
    }
    Ok(())
}

fn resolve_api_key(cli_key: Option<String>, provider: Provider) -> anyhow::Result<String> {
    if let Some(k) = cli_key {
        eprintln!(
            "Warning: passing --api-key on the command line may expose it to other local \
             processes. Prefer setting the environment variable instead."
        );
        return Ok(k);
    }
    let env_var = provider.api_key_env();
    if let Ok(k) = std::env::var(env_var) {
        return Ok(k);
    }
    if provider == Provider::Local {
        return Ok("ollama".to_string());
    }
    anyhow::bail!("API key not provided. Set --api-key or {env_var}")
}

async fn batch_to_json(
    input_dir: &Path,
    output_dir: &Path,
    concurrency: usize,
    params: impl Fn(String, PathBuf) -> ToJsonParams,
) {
    let files = tasks::collect_documents(input_dir);
    if files.is_empty() {
        eprintln!("No files found in {}", input_dir.display());
        return;
    }
    let results: Vec<bool> = stream::iter(files)
        .map(|(path, stem)| {
            let params = params(
                path.to_string_lossy().into_owned(),
                output_dir.join(format!("{stem}.json")),
            );
            async move {
                let result = tasks::run_to_json(params, tasks::stdout_log()).await;
                if let Err(e) = &result {
                    eprintln!("[ERROR] {}: {e}", path.display());
                }
                result.is_ok()
            }
        })
        .buffer_unordered(concurrency.max(1))
        .collect()
        .await;
    let ok = results.iter().filter(|&&ok| ok).count();
    eprintln!("Done: {ok} ok, {} failed", results.len() - ok);
}

/// Convert every `.json` file under `input_dir` with `convert(input, output)`,
/// going on after a failure. A file without a UTF-8 stem is written as
/// `fallback_stem`, or counted as failed when there is none.
fn batch_convert(
    input_dir: &Path,
    output_dir: &Path,
    extension: &str,
    fallback_stem: Option<&str>,
    convert: impl Fn(&Path, &Path) -> anyhow::Result<()>,
) {
    let files = collect_files(input_dir, &["json"]);
    if files.is_empty() {
        eprintln!("No .json files found");
        return;
    }
    let (mut ok, mut failed) = (0usize, 0usize);
    for path in &files {
        let stem = path.file_stem().and_then(|s| s.to_str()).or(fallback_stem);
        let Some(stem) = stem else {
            failed += 1;
            continue;
        };
        match convert(path, &output_dir.join(format!("{stem}.{extension}"))) {
            Ok(()) => ok += 1,
            Err(e) => {
                eprintln!("[ERROR] {}: {e}", path.display());
                failed += 1;
            }
        }
    }
    eprintln!("Done: {ok} ok, {failed} failed");
}

fn read_json(path: &Path) -> anyhow::Result<String> {
    check_json_file_size(path)?;
    Ok(std::fs::read_to_string(path)?)
}

fn json_to_docx(
    input: &Path,
    output: &Path,
    lang: Option<Language>,
    template: Option<&Path>,
) -> anyhow::Result<()> {
    use chemilva_mhlw::{ConvertConfig, convert_from_json, convert_from_template};
    let raw = read_json(input)?;
    let sds: SdsRoot = serde_json::from_str(&raw)?;
    if let Some(template) = template {
        return Ok(convert_from_template(&sds, template, output)?);
    }
    let config = ConvertConfig {
        source_language: None,
        // Auto-detect the language of each file when none was requested.
        output_language: lang.unwrap_or_else(|| chemilva_mhlw::detect_language(&raw)),
        ..Default::default()
    };
    Ok(convert_from_json(&sds, output, &config)?)
}

fn json_to_html(input: &Path, output: &Path, lang: Language) -> anyhow::Result<()> {
    let sds: SdsRoot = serde_json::from_str(&read_json(input)?)?;
    let html = chemilva_mhlw::converter::html::render_html(&sds, lang)?;
    Ok(std::fs::write(output, html)?)
}

fn json_to_pdf(input: &Path, output: &Path, lang: Language) -> anyhow::Result<()> {
    let sds: SdsRoot = serde_json::from_str(&read_json(input)?)?;
    let pdf = chemilva_mhlw::converter::render_pdf(&sds, lang)?;
    Ok(std::fs::write(output, pdf)?)
}

async fn exec_eval_corpus(args: EvalCorpusArgs) -> anyhow::Result<()> {
    let provider = Provider::from(args.provider);
    let quality = Quality::from(args.quality);
    let api_key = resolve_api_key(args.api_key, provider)?;
    let model = args
        .model
        .unwrap_or_else(|| provider.default_model(quality).to_string());
    std::fs::create_dir_all(&args.output_dir)?;
    eval::run_eval_corpus(
        eval::EvalCorpusParams {
            input_dir: args.input_dir,
            output_dir: args.output_dir,
            provider,
            api_key,
            model,
            quality,
            lang: args.lang.map(Language::from),
            country: args.country.map(SourceCountry::from),
            base_url: args.base_url,
            jobs: args.jobs,
            correct: args.correct,
            enrich: args.enrich,
            strict_mhlw: args.strict_mhlw,
            max_files: args.max_files,
        },
        tasks::stdout_log(),
    )
    .await
}
