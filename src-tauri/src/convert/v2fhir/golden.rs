//! Golden tests: every message in `tests/fixtures/v2fhir/` converts to the
//! Bundle and report stored beside it, the Bundle validates against the R4
//! core the app embeds with no error and only the warnings listed in
//! [`EXPECTED_WARNINGS`], every reference in it resolves, and converting
//! twice gives the same bytes.
//!
//! `BL_BLESS=1 cargo test --lib convert::v2fhir::golden` rewrites the
//! expected files; review the diff field by field before committing.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::*;
use crate::parser::fhir::profile::model::ProfileIndex;
use crate::parser::fhir::profile::{package, validate};
use crate::parser::fhir::{parse_fhir_json, validate_fhir_json, FhirValidationIssue};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v2fhir")
}

/// The options a fixture converts with: fixed clock, converter version and
/// time zone, so expected output does not move; a few fixtures turn a
/// policy on (their name says which).
pub(super) fn options_for(name: &str) -> ConvertOptions {
    let mut o = ConvertOptions {
        timezone: TimeZone::Offset(60),
        now: Some("2026-12-17T10:00:00+01:00".into()),
        converter_version: Some("2.2.0".into()),
        ..Default::default()
    };
    if name.contains("service_request") {
        o.create_service_request = true;
    }
    if name.contains("dg1_encounter") {
        o.dg1_context = Dg1Context::Encounter;
    }
    if name.contains("dg1_episode_of_care") {
        o.dg1_context = Dg1Context::EpisodeOfCare;
    }
    if name.contains("collection") {
        o.bundle_type = BundleType::Collection;
    }
    if name.contains("transaction") {
        o.bundle_type = BundleType::Transaction;
    }
    if name.contains("embed_source") {
        o.embed_source = true;
    }
    o
}

/// Decode a fixture as the app and the CLI do (MSH-18, else UTF-8, else
/// Windows-1252).
pub(super) fn read_fixture(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    crate::parser::hl7::charset::decode_input(&bytes).text
}

fn index() -> &'static ProfileIndex {
    static INDEX: std::sync::OnceLock<ProfileIndex> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut i = ProfileIndex::default();
        i.add_builtin(package::builtin().expect("the built-in R4 core loads"));
        i
    })
}

/// What the app's validation reports for a Bundle: the built-in checks and
/// conformance to the R4 core.
pub(super) fn validate_bundle(json: &str) -> Vec<FhirValidationIssue> {
    let resource = parse_fhir_json(json).expect("the Bundle parses");
    let mut issues = validate_fhir_json(&resource);
    let value = resource.json_value.as_ref().expect("JSON");
    issues.extend(validate::validate_declared(value, index()).unwrap_or_default());
    issues
}

/// Every `reference` in the Bundle names an entry's fullUrl.
pub(super) fn unresolved_references(bundle: &Value) -> Vec<String> {
    let urls: std::collections::HashSet<&str> = bundle["entry"].as_array().into_iter().flatten().filter_map(|e| e["fullUrl"].as_str()).collect();
    let mut out = Vec::new();
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    if k == "reference" {
                        if let Some(s) = x.as_str() {
                            out.push(s);
                        }
                    }
                    walk(x, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut refs = Vec::new();
    walk(bundle, &mut refs);
    for r in refs {
        if !urls.contains(r) {
            out.push(r.to_string());
        }
    }
    out
}

/// The report as stored: notes and values not converted.
fn report_json(r: &ConversionResult) -> String {
    let v = serde_json::json!({
        "message_type": r.message_type,
        "map": r.map,
        "version": r.version,
        "stats": r.stats,
        "notes": r.notes,
        "not_converted": r.not_converted,
    });
    let mut s = serde_json::to_string_pretty(&v).unwrap();
    s.push('\n');
    s
}

/// The validator's warnings on the golden Bundles, each with why it is
/// accepted: a new one fails the test until it is looked at.
const EXPECTED_WARNINGS: &[(&str, &str)] = &[
    // The message's PID has no name (PID-5 is empty on purpose): R4 allows
    // a Patient without one, which the validator points out.
    ("adt_a04_minimal_v2.3", "entry[6].resource.name: Patient resource should have a 'name' field"),
];

#[test]
fn golden_bundles_validate_and_match() {
    let bless = std::env::var_os("BL_BLESS").is_some();
    let mut names: Vec<PathBuf> = std::fs::read_dir(fixtures()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "hl7")).collect();
    names.sort();
    assert!(names.len() >= 20, "{} fixtures", names.len());
    let mut failures = Vec::new();
    for path in names {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let text = read_fixture(&path);
        let opts = options_for(&name);
        let r = convert(&text, &opts).unwrap_or_else(|e| panic!("{name}: {e}"));
        let again = convert(&text, &opts).unwrap();
        assert_eq!(r.bundle_json, again.bundle_json, "{name}: not deterministic");

        let issues = validate_bundle(&r.bundle_json);
        let errors: Vec<String> = issues.iter().filter(|i| i.severity == "error").map(|i| format!("{}: {}", i.path, i.message)).collect();
        if !errors.is_empty() {
            failures.push(format!("{name}: {} R4 errors:\n  {}", errors.len(), errors.join("\n  ")));
        }
        let warnings: Vec<String> = issues.iter().filter(|i| i.severity == "warning").map(|i| format!("{}: {}", i.path, i.message)).collect();
        let expected: Vec<String> = EXPECTED_WARNINGS.iter().filter(|(n, _)| *n == name).map(|(_, w)| w.to_string()).collect();
        if warnings != expected {
            failures.push(format!("{name}: R4 warnings {warnings:?}, EXPECTED_WARNINGS lists {expected:?}"));
        }
        let bundle: Value = serde_json::from_str(&r.bundle_json).unwrap();
        let unresolved = unresolved_references(&bundle);
        if !unresolved.is_empty() {
            failures.push(format!("{name}: unresolved references {unresolved:?}"));
        }

        let report = report_json(&r);
        let bundle_file = path.with_file_name(format!("{name}.fhir.json"));
        let report_file = path.with_file_name(format!("{name}.report.json"));
        if bless {
            std::fs::write(&bundle_file, &r.bundle_json).unwrap();
            std::fs::write(&report_file, &report).unwrap();
            continue;
        }
        let expected = std::fs::read_to_string(&bundle_file).unwrap_or_default();
        if expected != r.bundle_json {
            failures.push(format!("{name}: Bundle differs from {} (BL_BLESS=1 to rewrite, then review)", bundle_file.display()));
        }
        let expected = std::fs::read_to_string(&report_file).unwrap_or_default();
        if expected != report {
            failures.push(format!("{name}: report differs from {}", report_file.display()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
