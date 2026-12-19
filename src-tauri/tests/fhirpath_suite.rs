//! Conformance harness for the official HL7 FHIRPath test suite.
//!
//! The suite is third-party material and is not vendored here; run
//! `./scripts/fetch-fhirpath-suite.sh` to download it, then point this test
//! at the result:
//!
//! ```text
//! BL_FHIRPATH_SUITE=.fhirpath-suite cargo test --test fhirpath_suite -- --nocapture
//! ```
//!
//! Without `BL_FHIRPATH_SUITE` the test reports that it was skipped and
//! passes, so a normal `cargo test` run stays offline and self-contained.
//!
//! The engine implements a large subset of FHIRPath rather than the whole
//! language (see `parser::fhir::fhirpath`), so the harness asserts against a
//! recorded baseline pass rate instead of demanding 100%: it fails when a
//! change makes conformance *worse*, and prints every failure so the gap is
//! visible rather than hidden.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use bridgelab_lib::parser::fhir::{self, fhirpath};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::Value;

/// Pass rate the engine is known to reach over the runnable cases. Raise it
/// whenever conformance improves; never lower it to make a change pass.
///
/// It is measured on the suite at the commit `scripts/fetch-fhirpath-suite.sh`
/// pins: 1,327 of 1,521 runnable cases pass. The 194 that fail, by cause:
///
/// - FHIR types and System types (55). The suite keeps them apart: content
///   read from the resource has a FHIR type (`Patient.active is boolean`,
///   its `type().namespace` is `FHIR`), and a literal or the result of an
///   operator has a System type (`'abc' is string` and `(1 + 2) is integer`
///   are false). The engine types a value by its JSON shape, so either name
///   matches either kind of value.
/// - Type names (7) are case sensitive, and an unknown one (`FHIR.String`,
///   `string1`) is an error; the engine accepts either case and gives empty
///   for an unknown name.
/// - Cases evaluated from a node inside the resource (30): the harness
///   evaluates every expression from the resource root and ignores a test's
///   `context`. 29 of them are the `isSemanticChecks` group, which also
///   checks type guards against a declared `contextType` before evaluation;
///   the engine has no such static check.
/// - The element definitions, needed at evaluation time (17): rejecting an
///   unknown element (`name.given1`, `Observation.valueQuantity`) or a path
///   from the wrong resource (`Encounter.name.given` on a Patient), the
///   declared type of an ordinary primitive (`Patient.gender.is(id)`,
///   `ofType(string)` on a `code`), strict-mode rejections
///   (`children().skip(1)`) and `conformsTo()`. Choice elements are typed
///   from their key.
/// - Quantities (48):
///   - a plain number, or a unit of `'1'`, added to or subtracted from a
///     quantity takes its unit (`1 'mg' + 1` is `2 'mg'`), and compared with
///     one gives empty; the engine rejects them or gives empty (18);
///   - `+` and `-` give their result in the more granular unit
///     (`3 'm' + 3 'cm'` is `303 'cm'`); the engine keeps the left one (13);
///   - calendar durations (11): `year` and `month` go only with each other,
///     a calendar year is not the UCUM `'a'`, and a result keeps the
///     keyword (`(4 days + 1 day).unit` is `days`);
///   - compound units (`2 'cm' * 2 'm'`) need a full UCUM engine (6).
/// - Function arguments (6) are evaluated against the context (`$this`),
///   not against the function's input: in
///   `name.where(family.startsWith(family.substring(0,1)))`,
///   `family.substring(0,1)` starts from the name, not from `family`.
/// - Expressions written to break engines (6). The engine stops on each,
///   but not the way the suite expects: a `distinct()` and an
///   `isDistinct()` over a million items reach the step limit, where the
///   suite also accepts a stop at the limit but the harness checks the
///   answer only; `repeat()` stops after 1,000 rounds with a result rather
///   than an error; `power()` with a huge exponent does not give empty;
///   `lowBoundary(999999999)` gives empty rather than an error.
/// - `toDate()` and `convertsToDate()` on a DateTime (5).
/// - Operands that should be rejected (4): `&` on a number or a quantity,
///   and `.code` or `.system` on a quantity literal.
/// - The suite's `observation-example.xml` has a `patient-age` extension
///   that the specification's JSON example, which the fetch script
///   downloads, does not have (3).
/// - An empty argument (3): `skip({})`, `substring(3, {})`.
/// - A time literal with a timezone (`@T14:34:28Z`) is accepted, where it
///   should be an error (2).
/// - One case each (6): the 32-bit range of `convertsToInteger()`, a `\u`
///   escape in `unescape('json')`, `join()` on an empty collection, the
///   type of `5.5 div 2` and of `1.toDecimal()`, and `sameSubject()`, a
///   function of the HL7 Java reference implementation, not of FHIRPath.
/// - Two cases expect `@2014-01-01T08.highBoundary(17)` to be
///   `08:00:59.999`; the engine follows the specification's own example
///   for that expression, `08:59:59.999`. Otherwise, apart from the huge
///   precision above, `lowBoundary()` / `highBoundary()` pass, on literals
///   and on the decimals of `parameters-example-decimals.xml` alike
///   (`9.5e2`: the precision is in the mantissa).
const BASELINE_PASS_RATE: f64 = 0.87;

#[derive(Debug, Default, Clone)]
struct TestCase {
    group: String,
    name: String,
    input_file: String,
    expression: String,
    /// `invalid="syntax"` / `invalid="semantic"`: the expression must fail.
    expect_error: bool,
    /// `predicate="true"`: the expected output is whether the expression
    /// produced anything, not the values themselves.
    predicate: bool,
    outputs: Vec<(String, String)>,
}

#[test]
fn official_fhirpath_suite() {
    let Ok(dir) = std::env::var("BL_FHIRPATH_SUITE") else {
        eprintln!(
            "skipped: set BL_FHIRPATH_SUITE to the directory produced by \
             scripts/fetch-fhirpath-suite.sh to run the official suite"
        );
        return;
    };
    let dir = PathBuf::from(dir);
    let xml_path = dir.join("tests-fhir-r4.xml");
    let xml = fs::read_to_string(&xml_path)
        .unwrap_or_else(|e| panic!("cannot read {}: {}", xml_path.display(), e));

    let cases = parse_suite(&xml).expect("the suite XML should parse");
    assert!(!cases.is_empty(), "no test cases found in {}", xml_path.display());

    let mut inputs: BTreeMap<String, Option<Value>> = BTreeMap::new();
    let mut passed = 0usize;
    let mut failed: Vec<(TestCase, String)> = Vec::new();
    let mut skipped: BTreeMap<String, usize> = BTreeMap::new();

    for case in &cases {
        let input = inputs
            .entry(case.input_file.clone())
            .or_insert_with(|| load_input(&dir, &case.input_file));

        let Some(root) = input else {
            *skipped.entry(case.input_file.clone()).or_default() += 1;
            continue;
        };

        match check_case(case, root) {
            Ok(()) => passed += 1,
            Err(why) => failed.push((case.clone(), why)),
        }
    }

    let runnable = passed + failed.len();
    let rate = if runnable == 0 {
        0.0
    } else {
        passed as f64 / runnable as f64
    };

    if !failed.is_empty() {
        eprintln!("\n--- failures ({}) ---", failed.len());
        for (case, why) in &failed {
            eprintln!("{}/{}: {}\n    {}", case.group, case.name, case.expression, why);
        }
    }
    if !skipped.is_empty() {
        eprintln!("\n--- skipped, input resource not available ---");
        for (file, n) in &skipped {
            eprintln!("{:<40} {} cases", file, n);
        }
    }
    eprintln!(
        "\nFHIRPath conformance: {}/{} runnable cases pass ({:.1}%), \
         {} skipped for missing inputs, {} total",
        passed,
        runnable,
        rate * 100.0,
        cases.len() - runnable,
        cases.len()
    );

    assert!(
        rate >= BASELINE_PASS_RATE,
        "conformance regressed: {:.1}% is below the {:.1}% baseline",
        rate * 100.0,
        BASELINE_PASS_RATE * 100.0
    );
}

/// Run one case and describe the mismatch, if any.
fn check_case(case: &TestCase, root: &Value) -> Result<(), String> {
    let result = fhirpath::evaluate(&case.expression, root);

    if case.expect_error {
        return match result.error {
            Some(_) => Ok(()),
            None => Err(format!(
                "expected the expression to be rejected, got {:?}",
                result.results
            )),
        };
    }

    if let Some(e) = result.error {
        return Err(format!("evaluation failed: {}", e));
    }

    // A predicate test asserts only whether the expression produced
    // anything, so compare existence rather than values.
    if case.predicate {
        let expected = case
            .outputs
            .first()
            .map(|(_, v)| v == "true")
            .unwrap_or(false);
        let got = !result.results.is_empty();
        return if got == expected {
            Ok(())
        } else {
            Err(format!("predicate: expected {}, got {}", expected, got))
        };
    }

    if result.results.len() != case.outputs.len() {
        return Err(format!(
            "expected {} value(s) {:?}, got {} {:?}",
            case.outputs.len(),
            case.outputs.iter().map(|(_, v)| v).collect::<Vec<_>>(),
            result.results.len(),
            result.results
        ));
    }

    for (actual, (kind, expected)) in result.results.iter().zip(case.outputs.iter()) {
        if !output_matches(actual, kind, expected) {
            return Err(format!(
                "expected {} {:?}, got {:?}",
                kind, expected, actual
            ));
        }
    }
    Ok(())
}

fn output_matches(actual: &Value, kind: &str, expected: &str) -> bool {
    match kind {
        "boolean" => actual.as_bool() == expected.parse::<bool>().ok(),
        "integer" => actual.as_i64() == expected.parse::<i64>().ok(),
        "decimal" => match (actual.as_f64(), expected.parse::<f64>()) {
            (Some(a), Ok(b)) => (a - b).abs() < 1e-9,
            _ => false,
        },
        "Quantity" => {
            // Rendered by the suite as `4 'mg'`.
            let Some(obj) = actual.as_object() else {
                return false;
            };
            let value = obj.get("value").map(render).unwrap_or_default();
            let unit = obj
                .get("code")
                .or_else(|| obj.get("unit"))
                .and_then(|u| u.as_str())
                .unwrap_or("");
            expected == format!("{} '{}'", value, unit)
        }
        // The suite writes temporal outputs as literals, `@` and all.
        "date" | "dateTime" | "time" => render(actual) == expected.trim_start_matches('@'),
        // Newer cases (the boundaries, precision()) give no type: read the
        // value the way the typed cases above would.
        "" => untyped_matches(actual, expected),
        // string, code, id — plain text.
        _ => render(actual) == expected,
    }
}

/// An output without a type attribute: a temporal by its literal, a
/// quantity as `4 'mg'`, a number by value (`1.58650000` and 1.5865 are the
/// same number), else plain text.
fn untyped_matches(actual: &Value, expected: &str) -> bool {
    if let Some(literal) = expected.strip_prefix('@') {
        return render(actual) == literal;
    }
    if let (Some(obj), Some((value, unit))) = (actual.as_object(), expected.split_once(" '")) {
        let unit = unit.trim_end_matches('\'');
        let actual_unit = obj.get("code").or_else(|| obj.get("unit")).and_then(|u| u.as_str());
        return match (obj.get("value").and_then(|v| v.as_f64()), value.parse::<f64>()) {
            (Some(a), Ok(b)) => (a - b).abs() < 1e-9 && actual_unit == Some(unit),
            _ => false,
        };
    }
    if let (Some(a), Ok(b)) = (actual.as_f64(), expected.parse::<f64>()) {
        return (a - b).abs() < 1e-9;
    }
    render(actual) == expected
}

fn render(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

/// The suite names inputs by their XML filename; this engine evaluates JSON,
/// so look for the JSON encoding of the same example, or else for the XML
/// file itself, converted the way the app converts an XML resource. Some
/// inputs exist only as XML (`parameters-example-decimals.xml`).
fn load_input(dir: &Path, input_file: &str) -> Option<Value> {
    // Many cases are pure literal arithmetic and declare no input at all.
    if input_file.is_empty() {
        return Some(Value::Object(Default::default()));
    }
    let stem = Path::new(input_file).file_stem()?.to_str()?;
    let path = dir.join("input").join(format!("{}.json", stem));
    if let Ok(text) = fs::read_to_string(path) {
        return serde_json::from_str(&text).ok();
    }
    if !input_file.ends_with(".xml") {
        return None;
    }
    let text = fs::read_to_string(dir.join("input").join(input_file)).ok()?;
    fhir::parse_fhir_xml(&text).ok()?.json_value
}

/// Minimal reader for the suite's XML shape:
/// `<group name><test name inputfile><expression invalid?/><output type/></test></group>`.
fn parse_suite(xml: &str) -> Result<Vec<TestCase>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut cases = Vec::new();
    let mut group = String::new();
    let mut current: Option<TestCase> = None;
    let mut field: Option<String> = None;
    let mut output_type = String::new();
    let mut text = String::new();

    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Eof => break,
            Event::Empty(e) => {
                // Self-closing elements carry no text and get no End event.
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let attrs = attributes(&e)?;
                if name == "output" {
                    if let Some(c) = current.as_mut() {
                        c.outputs
                            .push((attrs.get("type").cloned().unwrap_or_default(), String::new()));
                    }
                }
            }
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let attrs = attributes(&e)?;
                match name.as_str() {
                    "group" => group = attrs.get("name").cloned().unwrap_or_default(),
                    "test" => {
                        current = Some(TestCase {
                            group: group.clone(),
                            name: attrs.get("name").cloned().unwrap_or_default(),
                            input_file: attrs.get("inputfile").cloned().unwrap_or_default(),
                            predicate: attrs.get("predicate").map(String::as_str) == Some("true"),
                            ..TestCase::default()
                        });
                    }
                    "expression" => {
                        if let Some(c) = current.as_mut() {
                            c.expect_error = attrs.contains_key("invalid");
                        }
                        field = Some("expression".into());
                        text.clear();
                    }
                    "output" => {
                        output_type = attrs.get("type").cloned().unwrap_or_default();
                        field = Some("output".into());
                        text.clear();
                    }
                    _ => {}
                }
            }
            // quick-xml 0.41 splits text at entity references: an
            // expression such as `a &lt; b` arrives as Text, GeneralRef,
            // Text, and each piece is appended to the current field.
            Event::Text(t) => {
                if field.is_some() {
                    text.push_str(&t.xml10_content().map_err(|e| e.to_string())?);
                }
            }
            Event::GeneralRef(r) => {
                if field.is_some() {
                    if let Some(ch) = r.resolve_char_ref().map_err(|e| e.to_string())? {
                        text.push(ch);
                    } else {
                        let name = r.decode().map_err(|e| e.to_string())?;
                        match quick_xml::escape::resolve_predefined_entity(&name) {
                            Some(s) => text.push_str(s),
                            None => return Err(format!("unknown entity &{};", name)),
                        }
                    }
                }
            }
            Event::CData(t) => {
                if field.is_some() {
                    text.push_str(&String::from_utf8_lossy(&t));
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match name.as_str() {
                    "expression" => {
                        if let Some(c) = current.as_mut() {
                            c.expression = text.trim().to_string();
                        }
                        field = None;
                    }
                    "output" => {
                        if let Some(c) = current.as_mut() {
                            c.outputs.push((output_type.clone(), text.trim().to_string()));
                        }
                        field = None;
                    }
                    "test" => {
                        if let Some(c) = current.take() {
                            cases.push(c);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(cases)
}

fn attributes(e: &quick_xml::events::BytesStart) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for attr in e.attributes() {
        let attr = attr.map_err(|e| e.to_string())?;
        let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
        let value = attr
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|e| e.to_string())?
            .to_string();
        out.insert(key, value);
    }
    Ok(out)
}
