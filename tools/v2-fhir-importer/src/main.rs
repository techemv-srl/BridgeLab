//! `v2-fhir-importer`: compile the HL7 v2-to-FHIR mappings for BridgeLab.
//!
//! ```text
//! scripts/fetch-v2-to-fhir.sh            # the guide's CSVs, into .v2-to-fhir/
//! cargo run --release --manifest-path tools/v2-fhir-importer/Cargo.toml -- --source .v2-to-fhir
//! ```
//!
//! writes `src-tauri/resources/v2-to-fhir/` (the JSON and its NOTICE) and
//! `tools/v2-fhir-importer/REPORT.md`. With `--check` it writes nothing and
//! fails if any of the three differs from what it would write.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use clap::Parser;

use v2_fhir_importer::{run, Options, JSON_FILE, PINNED_COMMIT, SHIPPED_MESSAGES};

#[derive(Parser)]
#[command(version, about = "Compile the HL7 v2-to-FHIR mapping CSVs into BridgeLab's converter data")]
struct Args {
    /// The v2-to-fhir repository as fetched by scripts/fetch-v2-to-fhir.sh
    /// (the folder holding mappings/).
    #[arg(long, default_value = ".v2-to-fhir")]
    source: PathBuf,
    /// The commit the source was fetched at. Read from <source>/COMMIT,
    /// which the fetch script writes, when not given.
    #[arg(long)]
    commit: Option<String>,
    /// Message structures to ship (default: ADT and ORU_R01).
    #[arg(long, value_delimiter = ',')]
    messages: Vec<String>,
    /// The BridgeLab repository root (default: two levels above this
    /// crate).
    #[arg(long)]
    repo: Option<PathBuf>,
    /// Write nothing; fail if the shipped files differ from what this run
    /// produces.
    #[arg(long)]
    check: bool,
}

fn main() -> ExitCode {
    match real_main() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn real_main() -> Result<ExitCode> {
    let args = Args::parse();
    let repo = match args.repo {
        Some(r) => r,
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    };
    let repo = repo.canonicalize().with_context(|| format!("no repository at {}", repo.display()))?;
    let commit = match args.commit {
        Some(c) => c,
        None => {
            let file = args.source.join("COMMIT");
            std::fs::read_to_string(&file)
                .with_context(|| format!("reading {} (or pass --commit)", file.display()))?
                .trim()
                .to_string()
        }
    };
    if commit != PINNED_COMMIT {
        bail!("the source is at {commit}, the importer is pinned to {PINNED_COMMIT}");
    }
    let messages = if args.messages.is_empty() {
        SHIPPED_MESSAGES.iter().map(|s| s.to_string()).collect()
    } else {
        args.messages
    };
    let tool = repo.join("tools/v2-fhir-importer");
    let resources = repo.join("src-tauri/resources/v2-to-fhir");
    let opts = Options {
        source: args.source,
        commit,
        overrides: tool.join("overrides"),
        r4_core: repo.join("src-tauri/resources/fhir/hl7.fhir.r4.core-4.0.1.json.gz"),
        v2_catalogue: repo.join("src-tauri/resources/hl7"),
        messages,
    };
    let out = run(&opts)?;
    let files = [
        (resources.join(JSON_FILE), out.json.as_str()),
        (resources.join("NOTICE"), out.notice.as_str()),
        (tool.join("REPORT.md"), out.report.as_str()),
    ];
    if args.check {
        let mut stale = Vec::new();
        for (path, text) in &files {
            if std::fs::read_to_string(path).ok().as_deref() != Some(*text) {
                stale.push(path.display().to_string());
            }
        }
        if !stale.is_empty() {
            eprintln!("out of date (run scripts/refresh-v2-to-fhir-maps.sh):");
            for s in stale {
                eprintln!("  {s}");
            }
            return Ok(ExitCode::FAILURE);
        }
        eprintln!("up to date: {} messages, {} bytes of mapping data", out.set.messages.len(), out.json.len());
        return Ok(ExitCode::SUCCESS);
    }
    std::fs::create_dir_all(&resources).with_context(|| format!("creating {}", resources.display()))?;
    for (path, text) in &files {
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
    }
    eprintln!(
        "wrote {} ({} messages, {} segment, {} data type and {} concept maps, {} bytes)",
        files[0].0.display(),
        out.set.messages.len(),
        out.set.segments.len(),
        out.set.datatypes.len(),
        out.set.vocab.len(),
        out.json.len()
    );
    Ok(ExitCode::SUCCESS)
}
