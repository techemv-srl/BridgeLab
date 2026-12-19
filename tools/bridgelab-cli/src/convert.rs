//! `convert`: HL7 v2 messages to FHIR R4 Bundles, with the converter the
//! desktop app runs. The mappings are those of the HL7 Version 2 to FHIR
//! implementation guide, compiled into the binary; `convert --list` names
//! the messages they cover and prints their notice.
//!
//! Each message of each input becomes one Bundle, checked as `validate`
//! checks a FHIR file (the built-in R4 core, installed packages, plugin
//! FHIR rules). One line per message goes to standard error; `--report`
//! writes the conversion notes, the message's values the Bundle does not
//! hold (positions only unless `--report-values`) and the findings.

use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};

use clap::{ArgAction, Args, ValueEnum};
use serde::Serialize;

use bridgelab_lib::convert::v2fhir::{
    self, model::Source, BundleType, ConversionResult, ConvertError, ConvertOptions, Dg1Context, IdMode, Location,
    NotConverted, Note, Reason, Severity, Stats, TimeZone,
};
use bridgelab_lib::parser::fhir;

use super::{
    cli_version, expand_paths_skipping, file_id, json_controls_escaped, not_hl7_v2, read_message_text, terminal_safe,
    validate_fhir, write_out, write_output, Engines, FileId, Report,
};

pub(crate) const EXAMPLES_CONVERT: &str = "\
Examples:
  bridgelab-cli convert message.hl7 --output message.fhir.json
  bridgelab-cli convert \"inbox/*.hl7\" --output-dir fhir --report report.json
  bridgelab-cli convert batch.hl7 --ndjson --output bundles.ndjson
  cat message.hl7 | bridgelab-cli convert - --timezone +01:00 --compact
  bridgelab-cli convert oru.hl7 --option service-request=on --bundle-type transaction
  bridgelab-cli convert --list";

/// Where the mappings come from and under which licence, at the end of
/// `convert --help`: the binary is often copied alone, without the notices
/// file. Text, not read from the data: clap builds every command's help
/// at each start, and the data is half a megabyte of JSON. A test checks
/// it against the data.
const ATTRIBUTION: &str = "\
Mappings: the HL7 Version 2 to FHIR implementation guide (hl7.fhir.uv.v2mappings 1.0.0)
by HL7 International, https://github.com/HL7/v2-to-fhir, commit 873b331.
Licence: CC0-1.0 (implementation guide content); Apache-2.0 (repository).
Modified by TECHEMV SRL: converted to JSON, normalised and corrected.
`bridgelab-cli convert --list` prints the full notice. HL7 and FHIR are
registered trademarks of Health Level Seven International.";

/// `convert --help` ends with the examples and the attribution.
pub(crate) fn after_help() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| format!("{EXAMPLES_CONVERT}\n\n{ATTRIBUTION}"))
}

/// `Bundle.type`, as the command line spells it.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum BundleKind {
    Message,
    Collection,
    Transaction,
}

impl From<BundleKind> for BundleType {
    fn from(k: BundleKind) -> Self {
        match k {
            BundleKind::Message => BundleType::Message,
            BundleKind::Collection => BundleType::Collection,
            BundleKind::Transaction => BundleType::Transaction,
        }
    }
}

/// A conversion policy given with `--option`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Policy {
    Provenance(bool),
    ServiceRequest(bool),
    Dg1Context(Dg1Context),
    SftIsSource(bool),
    EmbedSource(bool),
}

const POLICIES: &str = "provenance=on|off, service-request=on|off, \
dg1-context=patient|encounter|episode-of-care, sft-is-source=on|off, embed-source=on|off";

fn parse_policy(text: &str) -> Result<Policy, String> {
    let Some((key, value)) = text.split_once('=') else {
        return Err(format!("expected KEY=VALUE: {POLICIES}"));
    };
    let (key, value) = (key.trim().to_ascii_lowercase(), value.trim().to_ascii_lowercase());
    let on_off = || match value.as_str() {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        _ => Err(format!("{key} is on or off")),
    };
    match key.as_str() {
        "provenance" => on_off().map(Policy::Provenance),
        "service-request" => on_off().map(Policy::ServiceRequest),
        "sft-is-source" => on_off().map(Policy::SftIsSource),
        "embed-source" => on_off().map(Policy::EmbedSource),
        "dg1-context" => match value.as_str() {
            "patient" => Ok(Policy::Dg1Context(Dg1Context::Patient)),
            "encounter" => Ok(Policy::Dg1Context(Dg1Context::Encounter)),
            "episode-of-care" => Ok(Policy::Dg1Context(Dg1Context::EpisodeOfCare)),
            _ => Err("dg1-context is patient, encounter or episode-of-care".into()),
        },
        _ => Err(format!("unknown policy: {POLICIES}")),
    }
}

fn parse_zone(text: &str) -> Result<TimeZone, String> {
    TimeZone::parse(text).ok_or_else(|| "expected local, Z, or an offset such as +01:00 or -0500".into())
}

#[derive(Args)]
pub(crate) struct ConvertArgs {
    /// HL7 v2 files or glob patterns to convert (- for standard input)
    #[arg(required_unless_present = "list")]
    paths: Vec<OsString>,
    /// Write the Bundle to this file instead of standard output (UTF-8,
    /// written atomically). Several messages need --ndjson, or
    /// --output-dir instead
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Write each Bundle to a file of its own in this folder:
    /// <name>.fhir.json, or <name>-<n>.fhir.json for message n of a file
    /// that holds several (created if missing)
    #[arg(short = 'd', long, value_name = "DIR", conflicts_with_all = ["output", "ndjson"])]
    output_dir: Option<PathBuf>,
    /// One Bundle per line, to standard output or --output: for several
    /// messages
    #[arg(long)]
    ndjson: bool,
    /// JSON without indentation (default: indented)
    #[arg(long)]
    compact: bool,
    /// Bundle.type of the result (transaction: every entry a POST)
    #[arg(long, value_enum, ignore_case = true, default_value = "message")]
    bundle_type: BundleKind,
    /// Time zone of a time that has none, when MSH-7 has none either:
    /// local (this computer's), or a fixed offset such as +01:00, -0500, Z.
    /// Set it in CI, so the Bundle does not depend on the machine
    #[arg(long, value_name = "ZONE", default_value = "local", value_parser = parse_zone, allow_hyphen_values = true)]
    timezone: TimeZone,
    /// Random resource ids (UUID v4) instead of ids derived from the
    /// message, which give the same Bundle for the same message
    #[arg(long)]
    random_ids: bool,
    /// A conversion policy, KEY=VALUE; repeat it or separate with commas:
    /// provenance=on|off (default on), service-request=on|off (ORU, default
    /// off), dg1-context=patient|encounter|episode-of-care (default
    /// patient), sft-is-source=on|off (default off), embed-source=on|off
    /// (the original message in the Provenance, base64; default off)
    #[arg(long = "option", value_name = "KEY=VALUE", value_delimiter = ',', value_parser = parse_policy)]
    policies: Vec<Policy>,
    /// Write a JSON report to this file: notes, the message's values the
    /// Bundle does not hold (their positions), validation findings and
    /// the version of the mappings (UTF-8, written atomically)
    #[arg(long, value_name = "FILE")]
    report: Option<PathBuf>,
    /// Put the message's values in the report too (personal data; by
    /// default it holds positions only)
    #[arg(long, requires = "report")]
    report_values: bool,
    /// Do not validate the Bundles
    #[arg(long)]
    no_validate: bool,
    /// Exit 1 when a Bundle has validation errors (the default;
    /// --strict=false or --no-strict to exit 0 anyway)
    #[arg(
        short,
        long,
        action = ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        default_value_t = true
    )]
    strict: bool,
    /// Exit 0 even when a Bundle has validation errors
    #[arg(long)]
    no_strict: bool,
    /// Exit 1 when a valued field, component or repetition of a message is
    /// not in its Bundle (delimiters and Set IDs aside)
    #[arg(long)]
    fail_on_unmapped: bool,
    /// Directory of distilled FHIR packages (see `validate`)
    #[arg(long, value_name = "DIR")]
    fhir_packages: Option<PathBuf>,
    /// Ignore plugin packs from the app's config directory
    #[arg(long)]
    no_plugins: bool,
    /// List the messages the mappings cover, their version and their
    /// notice, then exit
    #[arg(long, exclusive = true)]
    list: bool,
    /// The conversion time (Provenance.recorded), a FHIR instant; for tests
    #[arg(long, hide = true, value_name = "INSTANT")]
    now: Option<String>,
    /// The version the converter Device reports; for tests
    #[arg(long, hide = true, value_name = "VERSION")]
    converter_version: Option<String>,
}

impl ConvertArgs {
    fn convert_options(&self) -> ConvertOptions {
        let mut o = ConvertOptions {
            bundle_type: self.bundle_type.into(),
            ids: if self.random_ids { IdMode::Random } else { IdMode::Deterministic },
            timezone: self.timezone.clone(),
            now: self.now.clone(),
            converter_version: self.converter_version.clone(),
            ..Default::default()
        };
        for p in &self.policies {
            match p {
                Policy::Provenance(v) => o.include_provenance = *v,
                Policy::ServiceRequest(v) => o.create_service_request = *v,
                Policy::Dg1Context(c) => o.dg1_context = *c,
                Policy::SftIsSource(v) => o.sft_is_source = *v,
                Policy::EmbedSource(v) => o.embed_source = *v,
            }
        }
        o
    }
}

// ---------------------------------------------------------------------------
// Inputs

/// One input file, read, with its messages.
struct InputFile {
    /// As given (`-` for standard input).
    name: String,
    /// The file name an `--output-dir` file is named after.
    stem: OsString,
    /// Each message's text, or why the file gives none.
    messages: Result<Vec<String>, String>,
}

/// The messages of `path`, where the app's message list finds them (each
/// MSH starts one; batch envelopes, log text and MLLP frame bytes are
/// part of none) and in its order, so message n here is message n there.
/// Each is the text the converter takes for that index of the file, so
/// its Bundle is the one `convert` makes from the whole file, without
/// looking for the message again (which, for each message of a large
/// batch, would read the whole file again).
fn read_source(path: &Path) -> InputFile {
    let name = path.display().to_string();
    let stem = if path.as_os_str() == "-" {
        OsString::from("stdin")
    } else {
        path.file_stem().map(OsStr::to_os_string).unwrap_or_else(|| OsString::from("message"))
    };
    let messages = read_message_text(path).and_then(|decoded| {
        let text = decoded.text;
        if let Some(why) = not_hl7_v2(&text, "convert") {
            return Err(why);
        }
        // Each message as the converter reads it for its index, so that
        // converting it alone gives the Bundle of the whole file's.
        let found = v2fhir::messages(&text);
        if found.is_empty() {
            return Err("not an HL7 v2 message: the text holds no MSH segment".into());
        }
        Ok(found.into_iter().map(str::to_string).collect())
    });
    InputFile { name, stem, messages }
}

// ---------------------------------------------------------------------------
// The report

/// The `--report` file.
#[derive(Serialize)]
struct RunReport<'a> {
    /// `bridgelab-cli --version`.
    bridgelab_cli: &'static str,
    /// Where the mappings come from: guide, version, commit, licence.
    mappings: &'static Source,
    options: ReportOptions,
    /// Whether the message's values are in the report (`--report-values`).
    values: bool,
    summary: Summary,
    inputs: Vec<InputReport<'a>>,
}

#[derive(Serialize)]
struct ReportOptions {
    bundle_type: &'static str,
    ids: &'static str,
    timezone: String,
    provenance: bool,
    service_request: bool,
    dg1_context: &'static str,
    sft_is_source: bool,
    embed_source: bool,
    validate: bool,
    strict: bool,
    fail_on_unmapped: bool,
}

#[derive(Serialize, Default)]
struct Summary {
    inputs: usize,
    messages: usize,
    converted: usize,
    failed: usize,
    resources: usize,
    /// Values not in a Bundle, delimiters and Set IDs aside.
    not_converted: usize,
    errors: usize,
    warnings: usize,
    exit_code: i32,
}

#[derive(Serialize)]
struct InputReport<'a> {
    file: String,
    /// Why the file gave no message (it could not be read, is not HL7 v2,
    /// matched nothing).
    error: Option<String>,
    messages: Vec<MessageReport<'a>>,
}

#[derive(Serialize)]
struct MessageReport<'a> {
    /// 1-based, in the file.
    index: usize,
    /// The file the Bundle was written to, when it has one of its own.
    output: Option<String>,
    /// As sent, `ADT^A04`.
    message_type: Option<String>,
    /// The guide's map used, `ADT_A01`.
    map: Option<String>,
    /// MSH-12.
    version: Option<String>,
    /// Why there is no Bundle.
    error: Option<String>,
    stats: Option<Stats>,
    notes: Vec<NoteOut<'a>>,
    not_converted: Vec<NotConvertedOut<'a>>,
    /// `null` with --no-validate.
    validation: Option<ValidationOut>,
}

/// A conversion note. Its parameters and message are left out, unless
/// values are asked for, when the note may quote the message.
#[derive(Serialize)]
struct NoteOut<'a> {
    code: &'static str,
    severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<&'a Location>,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<&'a BTreeMap<&'static str, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<&'a str>,
}

/// Notes whose parameters and message say nothing taken from the
/// message's values: the map used, the version, the time zone assumed,
/// resources and links of the guide. Any other note (a code or coding
/// system the message sent, an escape sequence) is reported by its code
/// and position only, unless values are asked for.
const NOTES_WITHOUT_VALUES: [&str; 8] = [
    "map_fallback",
    "bundle_unnamed",
    "version_outside_range",
    "timezone_assumed",
    "required_fallback",
    "resource_dropped",
    "reference_target_missing",
    "guide_error_condition",
];

fn note_out(n: &Note, values: bool) -> NoteOut<'_> {
    let open = values || NOTES_WITHOUT_VALUES.contains(&n.code);
    NoteOut {
        code: n.code,
        severity: n.severity,
        at: n.location.as_ref().map(Location::label),
        location: n.location.as_ref(),
        params: open.then_some(&n.params),
        message: open.then_some(n.message.as_str()),
    }
}

/// A value of the message the Bundle does not hold: where, which field,
/// why. The value itself, and the detail (which can quote it), only with
/// --report-values.
#[derive(Serialize)]
struct NotConvertedOut<'a> {
    /// `PID-18`, `OBX-5[2].1`.
    at: String,
    location: &'a Location,
    name: Option<&'a str>,
    reason: Reason,
    /// The delimiters and Set IDs: values nobody expects in FHIR.
    technical: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<&'a str>,
}

fn not_converted_out(n: &NotConverted, values: bool) -> NotConvertedOut<'_> {
    NotConvertedOut {
        at: n.location.label(),
        location: &n.location,
        name: n.name.as_deref(),
        reason: n.reason,
        technical: n.technical,
        detail: n.detail.as_deref().filter(|_| values),
        value: values.then_some(n.value.as_str()),
    }
}

#[derive(Serialize)]
struct ValidationOut {
    valid: bool,
    error_count: usize,
    warning_count: usize,
    info_count: usize,
    issues: Vec<IssueOut>,
}

/// A finding on the Bundle. Its message is left out, unless values are
/// asked for, when it quotes something other than a FHIR name: what it
/// quotes may be a value of the Bundle (`'1980-02-30' is not a valid date`).
#[derive(Serialize)]
struct IssueOut {
    severity: String,
    /// A JSON path in the Bundle.
    location: String,
    rule_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

fn validation_out(r: Report, values: bool) -> ValidationOut {
    ValidationOut {
        valid: r.valid,
        error_count: r.error_count,
        warning_count: r.warning_count,
        info_count: r.info_count,
        issues: r
            .issues
            .into_iter()
            .map(|i| IssueOut {
                severity: i.severity,
                location: i.location,
                rule_id: i.rule_id,
                message: Some(i.message).filter(|m| values || quotes_only_names(m)),
            })
            .collect(),
    }
}

/// Whether everything `message` puts in quotes names a FHIR type or
/// element (`'meta'`, `'Patient.name'`), as R4 defines them for the
/// converter. A quote that does not pair up counts as a value.
fn quotes_only_names(message: &str) -> bool {
    static NAMES: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let order = &v2fhir::mappings().fhir.order;
        let types = order.keys().flat_map(|t| t.split('.'));
        let elements = order.values().flatten().map(|e| e.trim_end_matches("[x]"));
        types.chain(elements).map(str::to_string).collect()
    });
    let is_name = |quoted: &str| {
        !quoted.is_empty()
            && quoted.split('.').all(|part| {
                let bare = part.split('[').next().unwrap_or_default();
                let index = &part[bare.len()..];
                names.contains(bare) && (index.is_empty() || (index.starts_with('[') && index.ends_with(']')))
            })
    };
    ['\'', '"'].iter().all(|q| {
        let parts: Vec<&str> = message.split(*q).collect();
        parts.len() % 2 == 1 && parts.iter().skip(1).step_by(2).all(|quoted| is_name(quoted))
    })
}

// ---------------------------------------------------------------------------
// The files a run writes

/// Where a write to `path` lands, spelled one way: absolute, `.` and `..`
/// resolved, and every symbolic link on the way followed, as the write
/// follows them. The part of the path that does not exist yet holds no
/// link, so a `..` there is the folder before it; `out/` and `out` are one
/// folder.
fn landing(path: &Path) -> PathBuf {
    walk(path, 0)
}

/// [`landing`], `depth` links deep.
fn walk(path: &Path, depth: u8) -> PathBuf {
    // A path that exists in one call: each input of a large batch does.
    if let Ok(real) = fs::canonicalize(path) {
        return real;
    }
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            // `out` is a real folder, whose `..` is its parent, or a path
            // that does not exist yet.
            Component::ParentDir => {
                out.pop();
            }
            // `C:` alone is the current folder of that drive: never resolved.
            Component::Prefix(_) => out.push(part),
            Component::RootDir | Component::Normal(_) => {
                out.push(part);
                out = resolved(out, depth);
            }
        }
    }
    out
}

/// `path`, whose folder is resolved already, with its last part resolved
/// too: what it names when that exists, and for a link to a file that is
/// not there yet the file the link names, which a write creates.
fn resolved(path: PathBuf, depth: u8) -> PathBuf {
    if let Ok(real) = fs::canonicalize(&path) {
        return real;
    }
    let link = fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) && depth < 40;
    match link.then(|| fs::read_link(&path)) {
        Some(Ok(next)) => walk(&path.parent().map_or_else(|| next.clone(), |dir| dir.join(&next)), depth + 1),
        _ => path,
    }
}

/// Whether two names that differ only in letter case can be one file.
/// Windows (NTFS) and macOS (APFS and HFS+, as they are formatted by
/// default) ignore case, and a file that does not exist yet has no
/// identity to compare: there such names are taken for one file, even on
/// a volume formatted to tell them apart, rather than let one write
/// replace the other. Linux file systems tell case apart; a folder made to
/// ignore it (ext4 casefold, a FAT drive) is caught by the identity check
/// once its files exist.
const CASE_BLIND: bool = cfg!(any(windows, target_os = "macos"));

/// `place`, a [`landing`], as two targets are compared.
fn place_key(place: &Path) -> PathBuf {
    if CASE_BLIND {
        PathBuf::from(place.to_string_lossy().to_lowercase())
    } else {
        place.to_path_buf()
    }
}

/// A file the run writes.
struct Target {
    /// What writes it: `--report`, `the Bundle of batch.hl7 #2`.
    what: String,
    /// The option whose path it is: `None` for a Bundle's file.
    option: Option<&'static str>,
    /// As given, or as `--output-dir` makes it.
    path: PathBuf,
}

/// The files a run writes, each by where the write lands and, when the
/// file exists, by its identity too. On Unix that is the device and inode,
/// so a hard link is the same file under another name (a hard-linked file
/// is written in place, through every name); on Windows it is the
/// canonical path, which covers links and case but not a hard link.
#[derive(Default)]
struct Targets {
    list: Vec<Target>,
    by_place: HashMap<PathBuf, usize>,
    by_id: HashMap<FileId, usize>,
}

impl Targets {
    /// The target at `key` (a [`place_key`]) or with identity `id`.
    fn index(&self, key: &Path, id: Option<&FileId>) -> Option<usize> {
        self.by_place.get(key).or_else(|| id.and_then(|id| self.by_id.get(id))).copied()
    }

    /// Add the file `what` writes at `path`, landing at `place`. `Err` says
    /// which target already writes that file, and what to change.
    fn add(&mut self, what: String, option: Option<&'static str>, path: &Path, place: PathBuf) -> Result<(), String> {
        let (key, id) = (place_key(&place), file_id(&place));
        if let Some(i) = self.index(&key, id.as_ref()) {
            let earlier = &self.list[i];
            let options = [earlier.option, option];
            let hint = if options.contains(&Some("--report")) {
                "give --report another path".to_string()
            } else if let Some(o) = options.into_iter().flatten().next() {
                format!("give {o} another path")
            } else {
                "convert them in separate runs, or rename one".to_string()
            };
            return Err(if earlier.path == path {
                format!("{} and {} name the same file, {}: {}", earlier.what, what, path.display(), hint)
            } else {
                format!(
                    "{} ({}) and {} ({}) name the same file: {}",
                    earlier.what,
                    earlier.path.display(),
                    what,
                    path.display(),
                    hint
                )
            });
        }
        let i = self.list.len();
        self.by_place.insert(key, i);
        if let Some(id) = id {
            self.by_id.insert(id, i);
        }
        self.list.push(Target { what, option, path: path.to_path_buf() });
        Ok(())
    }

    /// The target that writes the file at `path`, if any.
    fn find(&self, path: &Path) -> Option<&Target> {
        let place = landing(path);
        self.index(&place_key(&place), file_id(&place).as_ref()).map(|i| &self.list[i])
    }
}

// ---------------------------------------------------------------------------
// The command

/// Where the Bundles go.
enum Sink {
    Stdout,
    /// `--output`: written once every message is converted.
    File(PathBuf, Vec<u8>),
    /// `--output-dir`: one file per message.
    Dir(PathBuf),
}

/// A converted message, with what the report keeps of it.
struct Done {
    result: ConversionResult,
    validation: Option<Report>,
    output: Option<String>,
}

/// A message that gave no Bundle: its type when known, and why.
struct Failed {
    message_type: Option<String>,
    why: String,
}

/// Each message of an input, by its 1-based number in the file.
type Outcomes = Vec<(usize, Result<Done, Failed>)>;

pub(crate) fn cmd_convert(args: &ConvertArgs) -> i32 {
    if args.list {
        print_list();
        return 0;
    }
    let options = args.convert_options();
    let strict = args.strict && !args.no_strict;
    let values = args.report_values;

    // Every file the run writes, checked before anything is written: two
    // that are one file would leave one in the place of the other.
    let mut targets = Targets::default();
    let named = [(&args.output, "--output"), (&args.report, "--report"), (&args.output_dir, "--output-dir")];
    for (path, option) in named {
        let Some(path) = path else { continue };
        let what = if option == "--output-dir" { "the --output-dir folder".to_string() } else { option.to_string() };
        let place = landing(path);
        if let Err(why) = targets.add(what, Some(option), path, place) {
            esafeln!("Error: {}", why);
            return 2;
        }
    }
    let mut written = Vec::new();
    if let Some(id) = args.output.as_deref().and_then(file_id) {
        written.push((id, "--output"));
    }
    if let Some(id) = args.report.as_deref().and_then(file_id) {
        written.push((id, "--report"));
    }
    let inputs = match expand_paths_skipping(&args.paths, &written) {
        Ok(i) => i,
        Err(e) => {
            esafeln!("Error: {}", e);
            return 2;
        }
    };
    // Several Bundles cannot be one JSON document.
    let one_document = !args.ndjson && args.output_dir.is_none();
    let too_many = |what: String| {
        esafeln!(
            "Error: {} to convert, one Bundle each, and a JSON document holds one: write them with --ndjson (one Bundle per line, to standard output or --output) or --output-dir (one file each)",
            what
        );
        2
    };
    if one_document && inputs.files.len() > 1 {
        return too_many(format!("{} inputs", inputs.files.len()));
    }

    let sources: Vec<InputFile> = inputs.files.iter().map(|f| read_source(f)).collect();
    let total: usize = sources.iter().map(|s| s.messages.as_ref().map_or(0, Vec::len)).sum();
    if one_document && total > 1 {
        return too_many(format!("{} messages", total));
    }
    // File names for --output-dir, checked before anything is written: two
    // inputs named alike (`a/x.hl7`, `b/x.hl7`) would write the same file.
    let mut names: Vec<Vec<OsString>> = Vec::new();
    if let Some(dir) = &args.output_dir {
        let mut seen: HashMap<String, &str> = HashMap::new();
        for s in &sources {
            let count = s.messages.as_ref().map_or(0, Vec::len);
            let mut mine = Vec::new();
            for i in 1..=count {
                let mut name = s.stem.clone();
                if count > 1 {
                    name.push(format!("-{i}"));
                }
                name.push(".fhir.json");
                // File systems that ignore case (Windows, macOS) see one name.
                let key = name.to_string_lossy().to_lowercase();
                if let Some(other) = seen.insert(key, s.name.as_str()) {
                    esafeln!(
                        "Error: {} and {} would both write {}: convert them in separate runs, or rename one",
                        other,
                        s.name,
                        dir.join(&name).display()
                    );
                    return 2;
                }
                mine.push(name);
            }
            names.push(mine);
        }
        // Each Bundle's file, against the --report file and one another:
        // the folder is found once, each name in it then.
        let folder = landing(dir);
        for (s, mine) in sources.iter().zip(&names) {
            for (i, name) in mine.iter().enumerate() {
                let what = if mine.len() > 1 { format!("the Bundle of {} #{}", s.name, i + 1) } else { format!("the Bundle of {}", s.name) };
                if let Err(why) = targets.add(what, None, &dir.join(name), resolved(folder.join(name), 0)) {
                    esafeln!("Error: {}", why);
                    return 2;
                }
            }
        }
    }
    // An input the run would write over (an earlier run's Bundle that a
    // pattern matched): refused, rather than read back as an input. The
    // --output and --report files were left out of the inputs already.
    for path in inputs.files.iter().filter(|p| p.as_os_str() != "-") {
        if let Some(target) = targets.find(path) {
            let hint = match target.option {
                Some(option) => format!("give {option} another path"),
                None => "leave it out of the inputs, or write the Bundles to another folder".to_string(),
            };
            esafeln!("Error: {} would be written over the input {}: {}", target.what, path.display(), hint);
            return 2;
        }
    }
    if let Some(dir) = &args.output_dir {
        if let Err(e) = fs::create_dir_all(dir) {
            esafeln!("Error: cannot create the --output-dir folder {}: {}", dir.display(), e);
            return 1;
        }
    }

    let engines = (!args.no_validate).then(|| Engines::new(args.fhir_packages.as_deref(), args.no_plugins));
    let mut sink = match (&args.output, &args.output_dir) {
        (Some(path), _) => Sink::File(path.clone(), Vec::new()),
        (None, Some(dir)) => Sink::Dir(dir.clone()),
        (None, None) => Sink::Stdout,
    };

    let mut failed = false;
    let mut summary = Summary { inputs: sources.len() + inputs.unmatched.len(), messages: total, ..Default::default() };
    let mut bundles_written = 0usize;
    let mut zone_assumed = 0usize;
    // Per input: its messages' outcomes, for the report.
    let mut outcomes: Vec<Outcomes> = Vec::new();
    for (si, source) in sources.iter().enumerate() {
        let mut mine = Vec::new();
        let texts = match &source.messages {
            Ok(t) => t,
            Err(e) => {
                esafeln!("Error: {}: {}", source.name, e);
                failed = true;
                outcomes.push(mine);
                continue;
            }
        };
        let count = texts.len();
        for (mi, text) in texts.iter().enumerate() {
            let label = if count > 1 { format!("{} #{}", source.name, mi + 1) } else { source.name.clone() };
            let mut result = match v2fhir::convert(text, &options) {
                Ok(r) => r,
                Err(e) => {
                    let (message_type, why) = describe_error(&e);
                    esafeln!("Error: {}: not converted: {}", label, why);
                    failed = true;
                    summary.failed += 1;
                    mine.push((mi + 1, Err(Failed { message_type, why })));
                    continue;
                }
            };
            summary.converted += 1;
            let bundle = std::mem::take(&mut result.bundle_json);
            let validation = engines.as_ref().map(|engines| match fhir::parse_fhir_json(&bundle) {
                Ok(resource) => validate_fhir(&resource, engines),
                // The converter writes JSON; should it ever not, that is an error.
                Err(e) => Report::from_issues(
                    "fhir",
                    "Bundle".into(),
                    String::new(),
                    vec![super::Issue { severity: "error".into(), message: e, location: "-".into(), rule_id: String::new() }],
                ),
            });
            let unmapped = result.not_converted.iter().filter(|n| !n.technical).count();
            let (errors, warnings) = validation.as_ref().map_or((0, 0), |v| (v.error_count, v.warning_count));
            summary.resources += result.stats.entries;
            summary.not_converted += unmapped;
            summary.errors += errors;
            summary.warnings += warnings;
            if result.notes.iter().any(|n| n.code == "timezone_assumed") && options.timezone == TimeZone::Local {
                zone_assumed += 1;
            }
            if (strict && errors > 0) || (args.fail_on_unmapped && unmapped > 0) {
                failed = true;
            }
            let checks = match &validation {
                None => "not validated".to_string(),
                Some(_) if warnings > 0 => format!("{} error{}, {} warning{}", errors, plural(errors), warnings, plural(warnings)),
                Some(_) => format!("{} error{}", errors, plural(errors)),
            };
            esafeln!(
                "{}: Converted {} ({}): {} resource{}, {} field{} not converted, {}",
                label,
                result.message_type,
                result.map,
                result.stats.entries,
                plural(result.stats.entries),
                unmapped,
                plural(unmapped),
                checks
            );

            let pretty = !args.compact && !args.ndjson;
            let json = json_controls_escaped(if pretty { bundle } else { compact(&bundle) });
            let mut output = None;
            match &mut sink {
                Sink::Stdout if args.ndjson => outln!("{}", json),
                Sink::Stdout => out!("{}", ensure_newline(json)),
                Sink::File(path, buf) => {
                    buf.extend_from_slice(ensure_newline(json).as_bytes());
                    output = Some(path.display().to_string());
                }
                Sink::Dir(dir) => {
                    let path = dir.join(&names[si][mi]);
                    match write_output(&path, ensure_newline(json).as_bytes()) {
                        Ok(()) => {
                            bundles_written += 1;
                            output = Some(path.display().to_string());
                        }
                        Err(e) => {
                            esafeln!("Write error: {}", e);
                            failed = true;
                        }
                    }
                }
            }
            mine.push((mi + 1, Ok(Done { result, validation, output })));
        }
        outcomes.push(mine);
    }
    for (p, why) in &inputs.unmatched {
        esafeln!("Error: {}: {}", p, why);
        failed = true;
    }

    match &sink {
        // A run that made no Bundle leaves an earlier file as it was.
        Sink::File(path, buf) if summary.converted > 0 => match write_output(path, buf) {
            Ok(()) => {
                if summary.converted == 1 {
                    esafeln!("Bundle written to: {}", path.display());
                } else {
                    esafeln!("{} Bundles written to: {}", summary.converted, path.display());
                }
            }
            Err(e) => {
                esafeln!("Write error: {}", e);
                failed = true;
            }
        },
        Sink::Dir(dir) if bundles_written > 0 => {
            esafeln!("{} Bundle{} written to: {}", bundles_written, plural(bundles_written), dir.display());
        }
        _ => {}
    }
    if zone_assumed > 0 {
        esafeln!(
            "note: {} message{} had times without a time zone, read in this computer's local time zone: pass --timezone (e.g. --timezone +01:00) for Bundles that do not depend on the machine",
            zone_assumed,
            plural(zone_assumed)
        );
    }

    let code = if failed { 1 } else { 0 };
    if let Some(path) = &args.report {
        summary.exit_code = code;
        let report = run_report(args, &options, strict, values, summary, &sources, &inputs.unmatched, &outcomes);
        let mut text = json_controls_escaped(serde_json::to_string_pretty(&report).unwrap_or_default());
        text.push('\n');
        match write_output(path, text.as_bytes()) {
            Ok(()) => esafeln!("Report written to: {}", path.display()),
            Err(e) => {
                esafeln!("Write error: {}", e);
                return 1;
            }
        }
    }
    code
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

fn ensure_newline(mut s: String) -> String {
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Why a message gives no Bundle, and its type when that is known. A
/// message type the mappings do not cover points to `--list` rather than
/// naming every supported event.
fn describe_error(e: &ConvertError) -> (Option<String>, String) {
    match e {
        ConvertError::Unsupported { message_type, structure, .. } => (
            Some(message_type.clone()),
            format!(
                "the HL7 v2-to-FHIR mappings have no map for {}{} (`bridgelab-cli convert --list` names the messages they cover)",
                message_type,
                if structure.is_empty() { String::new() } else { format!(" ({structure})") }
            ),
        ),
        other => (None, other.to_string()),
    }
}

/// JSON without the whitespace between tokens; strings, and so the order
/// of keys and the digits of numbers, stay exactly as they are.
fn compact(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in json.chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !matches!(c, ' ' | '\n' | '\r' | '\t') {
            out.push(c);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn run_report<'a>(
    args: &ConvertArgs,
    options: &ConvertOptions,
    strict: bool,
    values: bool,
    summary: Summary,
    sources: &[InputFile],
    unmatched: &[(String, String)],
    outcomes: &'a [Outcomes],
) -> RunReport<'a> {
    let mut inputs: Vec<InputReport> = sources
        .iter()
        .zip(outcomes)
        .map(|(source, done)| InputReport {
            file: source.name.clone(),
            error: source.messages.as_ref().err().cloned(),
            messages: done
                .iter()
                .map(|(index, outcome)| match outcome {
                    Ok(d) => MessageReport {
                        index: *index,
                        output: d.output.clone(),
                        message_type: Some(d.result.message_type.clone()),
                        map: Some(d.result.map.clone()),
                        version: Some(d.result.version.clone()),
                        error: None,
                        stats: Some(d.result.stats.clone()),
                        notes: d.result.notes.iter().map(|n| note_out(n, values)).collect(),
                        not_converted: d.result.not_converted.iter().map(|n| not_converted_out(n, values)).collect(),
                        validation: d.validation.clone().map(|v| validation_out(v, values)),
                    },
                    Err(failed) => MessageReport {
                        index: *index,
                        output: None,
                        message_type: failed.message_type.clone(),
                        map: None,
                        version: None,
                        error: Some(failed.why.clone()),
                        stats: None,
                        notes: Vec::new(),
                        not_converted: Vec::new(),
                        validation: None,
                    },
                })
                .collect(),
        })
        .collect();
    inputs.extend(unmatched.iter().map(|(p, why)| InputReport {
        file: p.clone(),
        error: Some(why.clone()),
        messages: Vec::new(),
    }));
    RunReport {
        bridgelab_cli: cli_version(),
        mappings: &v2fhir::mappings().source,
        options: ReportOptions {
            bundle_type: options.bundle_type.code(),
            ids: match options.ids {
                IdMode::Deterministic => "deterministic",
                IdMode::Random => "random",
            },
            timezone: zone_text(&options.timezone),
            provenance: options.include_provenance,
            service_request: options.create_service_request,
            dg1_context: match options.dg1_context {
                Dg1Context::Patient => "patient",
                Dg1Context::Encounter => "encounter",
                Dg1Context::EpisodeOfCare => "episode-of-care",
            },
            sft_is_source: options.sft_is_source,
            embed_source: options.embed_source,
            validate: !args.no_validate,
            strict,
            fail_on_unmapped: args.fail_on_unmapped,
        },
        values,
        summary,
        inputs,
    }
}

/// `local`, or the offset as `+01:00`.
fn zone_text(z: &TimeZone) -> String {
    match z {
        TimeZone::Local => "local".into(),
        TimeZone::Offset(m) => format!("{}{:02}:{:02}", if *m < 0 { '-' } else { '+' }, m.abs() / 60, m.abs() % 60),
    }
}

/// `--list`: each message structure the mappings cover and the trigger
/// events converted with it, the fallbacks, and the notice of the data.
fn print_list() {
    let set = v2fhir::mappings();
    let s = &set.source;
    outln!("HL7 v2 messages converted to FHIR R4 (4.0.1), one Bundle each, with the HL7 v2-to-FHIR mappings");
    outln!("{} {} (commit {}):", s.package, s.version, s.commit);
    outln!("");
    for m in v2fhir::supported() {
        // An event with a map of its own (ADT^A11) is converted with that
        // map, not with the structure table 0354 gives it.
        let events: Vec<&str> = m
            .events
            .iter()
            .filter(|e| {
                let own = e.replacen('^', "_", 1);
                own == m.structure || !set.messages.contains_key(&own)
            })
            .map(String::as_str)
            .collect();
        outln!("  {:<9} {}", m.structure, events.join(", "));
    }
    for (event, fallback) in &set.events {
        outln!("");
        outln!("{}: {}", event, fallback.note);
    }
    outln!("");
    out!("{}", v2fhir::notice());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_attribution_names_the_data_shipped() {
        let s = &v2fhir::mappings().source;
        for part in [
            format!("({} {})", s.package, s.version),
            format!("{}, commit {}.", s.repository, &s.commit[..7]),
            format!("Licence: {}.", s.license),
            format!("Modified by {}:", s.modified_by),
        ] {
            assert!(ATTRIBUTION.contains(&part), "{part} not in:\n{ATTRIBUTION}");
        }
    }

    #[test]
    fn compact_json_keeps_strings_and_numbers() {
        let pretty = "{\n  \"a\": \"x y\\\"  z\",\n  \"n\": 6.30,\n  \"l\": [\n    1,\n    2\n  ]\n}\n";
        assert_eq!(compact(pretty), "{\"a\":\"x y\\\"  z\",\"n\":6.30,\"l\":[1,2]}");
        assert_eq!(compact("{\"k\": \"\\\\\", \"m\": \" \"}"), "{\"k\":\"\\\\\",\"m\":\" \"}");
    }

    #[test]
    fn policies_parse_and_refuse_the_unknown() {
        assert_eq!(parse_policy("service-request=on"), Ok(Policy::ServiceRequest(true)));
        assert_eq!(parse_policy(" Provenance = OFF "), Ok(Policy::Provenance(false)));
        assert_eq!(parse_policy("dg1-context=episode-of-care"), Ok(Policy::Dg1Context(Dg1Context::EpisodeOfCare)));
        for bad in ["service-request", "service-request=maybe", "dg1-context=visit", "colour=red"] {
            assert!(parse_policy(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn findings_keep_their_message_when_they_quote_only_names() {
        assert!(quotes_only_names("Resource has no 'meta' field (recommended)"));
        assert!(quotes_only_names("Patient resource should have a 'name' field"));
        assert!(quotes_only_names("'Bundle.entry[5].resource' is fine, no quotes at all is too"));
        assert!(quotes_only_names("no quote"));
        for valued in [
            "Provenance.recorded is a instant but '2026-12-17' is not a valid instant",
            "Invalid gender value 'Rossi'",
            "a value 'O'Brien' with a quote in it",
            "Reference 'urn:uuid:1' does not resolve",
            "the \"name\" holds \"Anna Rossi\"",
        ] {
            assert!(!quotes_only_names(valued), "{valued}");
        }
    }

    #[test]
    fn a_path_lands_in_one_place_however_it_is_spelled() {
        let d = std::env::temp_dir().join(format!("bl-cli-landing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("real")).unwrap();
        let real = fs::canonicalize(&d).unwrap();
        // Nothing below `out` exists: its dots are taken as they read.
        let want = real.join("out").join("p.fhir.json");
        for spelled in ["out/p.fhir.json", "out/./p.fhir.json", "out/x/../p.fhir.json", "real/../out/p.fhir.json", "./out//p.fhir.json"] {
            assert_eq!(landing(&d.join(spelled)), want, "{spelled}");
        }
        assert_eq!(landing(&d.join("out/")), landing(&d.join("out")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            // A link to the folder; links to links to a file not there yet.
            symlink(d.join("real"), d.join("to-real")).unwrap();
            assert_eq!(landing(&d.join("to-real/../out/p.fhir.json")), want);
            assert_eq!(landing(&d.join("to-real/new.json")), real.join("real").join("new.json"));
            symlink("b.json", d.join("a.json")).unwrap();
            symlink("real/c.json", d.join("b.json")).unwrap();
            assert_eq!(landing(&d.join("a.json")), real.join("real").join("c.json"));
            // A loop of links ends.
            symlink("loop.json", d.join("loop.json")).unwrap();
            assert_eq!(landing(&d.join("loop.json")), real.join("loop.json"));
        }
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn notes_that_may_quote_the_message_keep_only_code_and_place() {
        let mut params = BTreeMap::new();
        params.insert("system", "SECRET".to_string());
        let note = Note {
            code: "coding_system_unknown",
            severity: Severity::Info,
            params,
            message: "The coding system 'SECRET' has no known FHIR URI".into(),
            location: None,
        };
        let shown = serde_json::to_string(&note_out(&note, false)).unwrap();
        assert!(!shown.contains("SECRET"), "{shown}");
        assert!(serde_json::to_string(&note_out(&note, true)).unwrap().contains("SECRET"));
        let zone = Note { code: "timezone_assumed", message: "read in UTC+01:00".into(), ..note };
        assert!(serde_json::to_string(&note_out(&zone, false)).unwrap().contains("UTC+01:00"));
    }
}
