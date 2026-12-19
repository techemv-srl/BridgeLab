//! End-to-end checks of [`super::convert`] on small messages.

use super::golden::{options_for, read_fixture, unresolved_references, validate_bundle};
use super::*;

fn opts() -> ConvertOptions {
    options_for("unit")
}

/// Dump every fixture's conversion, errors and report (a debugging aid:
/// `cargo test --lib v2fhir::tests::dump -- --ignored --nocapture`).
#[test]
#[ignore]
fn dump() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v2fhir");
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "hl7")).collect();
    names.sort();
    for path in names {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        if !only.is_empty() && !name.contains(&only) {
            continue;
        }
        let r = convert(&read_fixture(&path), &options_for(&name)).unwrap();
        println!("===== {name}: {:?}", r.stats.resources);
        if std::env::var_os("BUNDLE").is_some() {
            println!("{}", r.bundle_json);
        }
        for i in validate_bundle(&r.bundle_json) {
            println!("  {} {}: {}", i.severity.to_uppercase(), i.path, i.message);
        }
        let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
        for u in unresolved_references(&b) {
            println!("  UNRESOLVED {u}");
        }
        for n in &r.notes {
            println!("  NOTE {:?} {} {}", n.severity, n.location.as_ref().map(|l| l.label()).unwrap_or_default(), n.message);
        }
        for n in r.not_converted.iter().filter(|n| !n.technical) {
            println!("  NC {} {:?} [{:?}] {} = {:?}", n.location.label(), n.name.as_deref().unwrap_or(""), n.reason, n.detail.as_deref().unwrap_or(""), n.value);
        }
    }
}

#[test]
fn a_small_adt_converts_and_validates() {
    let msg = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260915083012||ADT^A01^ADT_A01|MSG1|P|2.5.1\rEVN|A01|20260915083012\rPID|1||MRN1^^^RGH^MR||Bianchi^Laura||19740322|F\rPV1|1|I|CARD^204^B^RGH\r";
    let r = convert(msg, &opts()).unwrap();
    assert_eq!(r.map, "ADT_A01");
    let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
    assert!(errors.is_empty(), "{errors:?}");
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    assert!(unresolved_references(&b).is_empty());
    assert_eq!(b["entry"][0]["resource"]["resourceType"], "MessageHeader");
}

/// An ORU with `n` results in two orders, each with a note: the shape of
/// a large laboratory report.
fn large_oru(n: usize) -> String {
    let mut m = String::from(
        "MSH|^~\\&|LIS|LAB|HIS|HOSP|20260916093000+0200||ORU^R01^ORU_R01|BIG1|P|2.5.1\r\
         PID|1||MRN1^^^HOSP^MR||Rossi^Mario||19700101|M\r\
         PV1|1|I|WARD^1^2^HOSP\r",
    );
    for order in 0..2 {
        m.push_str(&format!("ORC|RE|ORD{order}|FIL{order}\rOBR|{order}|ORD{order}|FIL{order}|24331-1^Lipid panel^LN|||20260916070000||||||||||||||20260916092500|||F\r"));
        for i in 0..n / 2 {
            m.push_str(&format!(
                "OBX|{i}|NM|{code}-{check}^Analyte number {i} in Serum or Plasma^LN||{value}.{dec}|mg/dL^mg/dL^UCUM|10-200|N|||F|||20260916080000\rNTE|1||Comment on result {i}.\r",
                code = 10000 + i,
                check = i % 10,
                value = 50 + i % 100,
                dec = i % 10
            ));
        }
    }
    m
}

/// Converting is linear in the size of the message: four times the
/// results take about four times as long, never sixteen.
#[test]
fn conversion_time_grows_linearly() {
    let time = |n: usize| {
        let text = large_oru(n);
        let start = std::time::Instant::now();
        let r = convert(&text, &opts()).unwrap();
        assert_eq!(r.stats.resources["Observation"], n);
        start.elapsed()
    };
    time(50);
    let small = time(250).as_secs_f64();
    let large = time(1000).as_secs_f64();
    assert!(large < small * 10.0, "250 results: {small:.3}s, 1000: {large:.3}s");
}

/// The fixture `oru_r01_identical_repetitions_v2.5.1` with `value`, which
/// one of its fields holds `sent` times, repeated `n` times.
fn identical_repetitions(value: &str, sent: usize, n: usize) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v2fhir/oru_r01_identical_repetitions_v2.5.1.hl7");
    let text = read_fixture(&path);
    let field = vec![value; sent].join("~");
    assert_eq!(text.matches(&field).count(), 1);
    text.replacen(&field, &vec![value; n].join("~"), 1)
}

/// Converts the fixture `oru_r01_identical_repetitions_v2.5.1` with
/// `value` repeated `n` times in place of the `sent` times it has, within
/// `bound`, and checks that the Bundle is the one stored for the fixture
/// with the list `list` of its resource of type `resource` (each item the
/// same) holding `n` items: the same Bundle with the value repeated more.
/// Each repetition makes `merged` resources that merge into one already
/// made (the report counts them).
fn converts_like_the_fixture(value: &str, sent: usize, n: usize, bound: std::time::Duration, resource: &str, list: &str, merged: usize) {
    let name = "oru_r01_identical_repetitions_v2.5.1";
    let stored = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/v2fhir/{name}.fhir.json"));
    let small = convert(&identical_repetitions(value, sent, sent), &options_for(name)).unwrap();
    assert_eq!(small.bundle_json, std::fs::read_to_string(stored).unwrap());

    // In a thread of its own, so that a conversion past the bound fails
    // the test then, not when it ends.
    let (text, options) = (identical_repetitions(value, sent, n), options_for(name));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(convert(&text, &options)));
    let big = rx.recv_timeout(bound).unwrap_or_else(|_| panic!("{n} repetitions of {value} not converted within {bound:?}")).unwrap();
    let mut stats = big.stats.clone();
    stats.deduplicated -= (n - sent) * merged;
    assert_eq!((&big.notes, &big.not_converted, &stats), (&small.notes, &small.not_converted, &small.stats));

    // The stored Bundle, its list repeated n times, with the ids of the
    // larger message (they are derived from its text).
    let mut expected: serde_json::Value = serde_json::from_str(&small.bundle_json).unwrap();
    let mut got: serde_json::Value = serde_json::from_str(&big.bundle_json).unwrap();
    let ids = |b: &serde_json::Value| -> Vec<String> {
        std::iter::once(&b["id"]).chain(b["entry"].as_array().unwrap().iter().map(|e| &e["resource"]["id"])).map(|i| i.as_str().unwrap().to_string()).collect()
    };
    let renamed: std::collections::HashMap<String, String> = ids(&got).into_iter().zip(ids(&expected)).collect();
    fn rename(v: &mut serde_json::Value, renamed: &std::collections::HashMap<String, String>) {
        match v {
            serde_json::Value::String(s) => {
                let (prefix, id) = s.split_at(if s.starts_with("urn:uuid:") { 9 } else { 0 });
                if let Some(to) = renamed.get(id) {
                    *s = format!("{prefix}{to}");
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(|x| rename(x, renamed)),
            serde_json::Value::Object(m) => m.values_mut().for_each(|x| rename(x, renamed)),
            _ => {}
        }
    }
    rename(&mut got, &renamed);
    let holder = expected["entry"].as_array_mut().unwrap().iter_mut().map(|e| &mut e["resource"]).find(|r| r["resourceType"] == resource).unwrap();
    let items = holder[list].as_array_mut().unwrap();
    assert_eq!(items.len(), sent);
    let first = value.split('^').next().unwrap();
    assert!(items.iter().all(|c| *c == items[0]) && items[0].to_string().contains(first), "{items:?}");
    *items = vec![items[0].clone(); n];
    let count = |b: &serde_json::Value| b["entry"].as_array().unwrap().iter().filter_map(|e| e["resource"][list].as_array()).map(Vec::len).collect::<Vec<_>>();
    assert_eq!(count(&got), count(&expected));
    assert!(got == expected, "the Bundle for {n} repetitions of {value} is not the one for {sent} with more of them");
}

/// One coded value repeated thousands of times, every repetition the
/// same, converts in a pass over the repetitions: 20,000 of them (a
/// message of 420 KB) take a few seconds in a debug build, where comparing
/// each with every earlier one took minutes even in a release build. Each
/// repetition is still a component of its own, as the Bundle stored for
/// three of them has it.
#[test]
fn identical_repetitions_convert_in_linear_time() {
    converts_like_the_fixture("NEG^Negative^HL70078", 3, 20_000, std::time::Duration::from_secs(30), "Observation", "component", 0);
}

/// One identifier repeated thousands of times in PID-3, each repetition
/// naming its assigning authority, is mapped in a pass over the
/// repetitions. The authority's Organization is a resource each
/// repetition makes, and finding the resources one repetition made went
/// through those of every earlier one: mapping 100,000 of them (a message
/// of 1.9 MB) takes a few seconds in a debug build, where that took over a
/// minute. Each repetition is still an identifier of its own, as the
/// Bundle stored for two of them has it.
#[test]
fn identical_identifiers_convert_in_linear_time() {
    const N: usize = 100_000;
    const BOUND: std::time::Duration = std::time::Duration::from_secs(20);
    let (value, name) = ("MRN100245^^^RGH^MR", "oru_r01_identical_repetitions_v2.5.1");
    converts_like_the_fixture(value, 2, 1_000, BOUND, "Patient", "identifier", 1);

    // Only the mapping is timed: that is where the time went, and the
    // rest of the conversion, a pass too but longer still in a debug
    // build, would leave the bound less room. In a thread of its own, so
    // that mapping past the bound fails the test then, not when it ends.
    let text = identical_repetitions(value, 2, N);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let parsed = crate::parser::hl7::lexer::Hl7Lexer::new().parse(text.into_bytes()).unwrap();
        let (set, options) = (mappings(), options_for(name));
        let types: Vec<&str> = parsed.segments.iter().map(|s| s.segment_type.as_str()).collect();
        let matched = structure::match_segments(&set.messages["ORU_R01"].structure, &types);
        let zones = Zones { message: None, fallback: options.timezone.clone(), assumed: Default::default() };
        let mut eng = Engine::new(set, &options, View::new(&parsed), matched, zones, "2026-12-17T10:00:00+01:00".into());
        eng.fill();
        let patient = eng.resources.iter().find(|r| &*r.node.ty == "Patient").unwrap();
        tx.send(patient.node.field("identifier").map(|f| f.items.len()))
    });
    let identifiers = rx.recv_timeout(BOUND).unwrap_or_else(|_| panic!("{N} repetitions of {value} not mapped within {BOUND:?}"));
    assert_eq!(identifiers, Some(N));
}

/// The time a release build may take for the large conversions below
/// (about half of it on a 4-core machine of 2026).
const RELEASE_BOUND_SECS: f64 = 1.0;

/// An ORU with 5,000 results converts within [`RELEASE_BOUND_SECS`] in a
/// release build (`cargo test --release --lib v2fhir::tests::large_oru_performance
/// -- --ignored --nocapture`); a debug build only reports its time.
#[test]
#[ignore]
fn large_oru_performance() {
    let text = large_oru(5000);
    let start = std::time::Instant::now();
    let r = convert(&text, &opts()).unwrap();
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "{} bytes, {} segments, {} entries, {} bytes of Bundle: {elapsed:.3}s",
        text.len(),
        r.stats.segments,
        r.stats.entries,
        r.bundle_json.len(),
    );
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    assert!(unresolved_references(&b).is_empty());
    assert_eq!(r.stats.resources["Observation"], 5000);
    if !cfg!(debug_assertions) {
        assert!(elapsed < RELEASE_BOUND_SECS, "{elapsed:.3}s for 5,000 results");
    }
}

/// An ORU carrying 5 MB of base64 (a scanned document) converts within
/// [`RELEASE_BOUND_SECS`] in a release build, its payload written once
/// (run as `large_oru_performance`).
#[test]
#[ignore]
fn large_base64_performance() {
    use base64::Engine as _;
    let bytes: Vec<u8> = (0..3_750_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let payload = base64::engine::general_purpose::STANDARD.encode(&bytes);
    assert_eq!(payload.len(), 5_000_000);
    let text = format!(
        "MSH|^~\\&|PACS|RAD|EMR|HOSP|20260916093000+0200||ORU^R01^ORU_R01|B64|P|2.5.1\rPID|1||MRN1^^^HOSP^MR||Rossi^Mario\rOBR|1|O1|F1|18748-4^Imaging^LN|||20260916070000||||||||||||||20260916092500|||F\rOBX|1|ED|18748-4^Imaging^LN||PACS^AP^PDF^Base64^{payload}||||||F\r"
    );
    let start = std::time::Instant::now();
    let r = convert(&text, &opts()).unwrap();
    let elapsed = start.elapsed().as_secs_f64();
    println!("{} bytes, {} bytes of Bundle: {elapsed:.3}s", text.len(), r.bundle_json.len());
    assert_eq!(r.bundle_json.matches(&payload).count(), 1, "one copy");
    if !cfg!(debug_assertions) {
        assert!(elapsed < RELEASE_BOUND_SECS, "{elapsed:.3}s for 5 MB of base64");
    }
}

/// Where the time of a large conversion goes, phase by phase (`RESULTS=n`
/// sets its size; run in release as `large_oru_performance`).
#[test]
#[ignore]
fn phase_timings() {
    let n = std::env::var("RESULTS").ok().and_then(|n| n.parse().ok()).unwrap_or(8000);
    let text = large_oru(n);
    let t = std::time::Instant::now();
    let parsed = crate::parser::hl7::lexer::Hl7Lexer::new().parse(text.as_bytes().to_vec()).unwrap();
    println!("parse {:?}", t.elapsed());
    let o = opts();
    let set = mappings();
    let view = View::new(&parsed);
    let types: Vec<&str> = parsed.segments.iter().map(|s| s.segment_type.as_str()).collect();
    let t = std::time::Instant::now();
    let matched = structure::match_segments(&set.messages["ORU_R01"].structure, &types);
    println!("match {:?}", t.elapsed());
    let zones = Zones { message: None, fallback: o.timezone.clone(), assumed: Default::default() };
    let mut eng = Engine::new(set, &o, view, matched, zones, "2026-12-17T10:00:00+01:00".into());
    let t = std::time::Instant::now();
    eng.fill();
    println!("fill {:?}", t.elapsed());
    let t = std::time::Instant::now();
    eng.link();
    println!("link {:?}", t.elapsed());
    let t = std::time::Instant::now();
    eng.survive();
    println!("survive {:?}", t.elapsed());
    let t = std::time::Instant::now();
    eng.merge();
    println!("merge {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let nc = unconverted(&eng, &parsed, &structure::groups_of(&set.messages["ORU_R01"].structure));
    println!("report {:?} {}", t.elapsed(), nc.len());
    let t = std::time::Instant::now();
    let json = write_bundle(&mut eng, &parsed, &o);
    println!("write {:?} {}", t.elapsed(), json.len());
}

/// xorshift64*: deterministic random choices, no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.below(xs.len())]
    }
}

/// `text` with header fields that ids and references are made from
/// blanked at random, each to empty or the HL7 null: MSH-3 to MSH-7,
/// MSH-10, one of MSH-9's components (when `msh9`), and EVN-2 and PID-3 of
/// the first EVN and PID. Also says which.
fn blank_headers(text: &str, msh9: bool, rng: &mut Rng) -> (String, Vec<String>) {
    let mut blanked = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let lines: Vec<String> = text
        .split('\r')
        .map(|line| {
            let mut parts: Vec<String> = line.split('|').map(String::from).collect();
            let seg = parts[0].clone();
            let fields: &[usize] = match seg.as_str() {
                "MSH" => &[3, 4, 5, 6, 7, 9, 10],
                "EVN" => &[2],
                "PID" => &[3],
                _ => &[],
            };
            if fields.is_empty() || !seen.insert(seg.clone()) {
                return line.to_string();
            }
            for &f in fields {
                // MSH-1 is the separator itself: MSH-n is part n - 1.
                let k = if seg == "MSH" { f - 1 } else { f };
                if k >= parts.len() || rng.below(3) != 0 || (seg == "MSH" && f == 9 && !msh9) {
                    continue;
                }
                let blank = if rng.below(2) == 0 { "" } else { "\"\"" };
                if seg == "MSH" && f == 9 {
                    let mut components: Vec<String> = parts[k].split('^').map(String::from).collect();
                    let c = rng.below(components.len());
                    components[c] = blank.into();
                    parts[k] = components.join("^");
                    blanked.push(format!("MSH-9.{} {blank:?}", c + 1));
                } else {
                    parts[k] = blank.into();
                    blanked.push(format!("{seg}-{f} {blank:?}"));
                }
            }
            parts.join("|")
        })
        .collect();
    (lines.join("\r"), blanked)
}

/// Convert `segments` after a standard ADT^A01 header; the Bundle as JSON.
fn adt(segments: &str) -> serde_json::Value {
    let msg = format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20260915083012+0200||ADT^A01^ADT_A01|M1|P|2.5.1\rEVN|A01|20260915083012+0200\r{segments}");
    let r = convert(&msg.replace('\n', "\r"), &opts()).unwrap();
    let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
    assert!(errors.is_empty(), "{errors:?}\n{}", r.bundle_json);
    serde_json::from_str(&r.bundle_json).unwrap()
}

/// Convert `segments` after an ORU^R01 header, PID and OBR.
fn oru(obx: &str) -> (serde_json::Value, ConversionResult) {
    let msg = format!(
        "MSH|^~\\&|LIS|LAB|HIS|RGH|20260915083012+0200||ORU^R01^ORU_R01|M2|P|2.5.1\rPID|1||MRN1^^^RGH^MR||Rossi^Mario\rOBR|1|O1|F1|24331-1^Lipid panel^LN|||20260915070000|||||||||||||||20260915080000|||F\r{obx}"
    );
    let r = convert(&msg.replace('\n', "\r"), &opts()).unwrap();
    let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
    assert!(errors.is_empty(), "{errors:?}\n{}", r.bundle_json);
    (serde_json::from_str(&r.bundle_json).unwrap(), r)
}

fn resources<'a>(b: &'a serde_json::Value, ty: &str) -> Vec<&'a serde_json::Value> {
    b["entry"].as_array().unwrap().iter().map(|e| &e["resource"]).filter(|r| r["resourceType"] == ty).collect()
}

fn by_url<'a>(b: &'a serde_json::Value, url: &str) -> &'a serde_json::Value {
    &b["entry"].as_array().unwrap().iter().find(|e| e["fullUrl"] == url).unwrap()["resource"]
}

#[test]
fn xpn_names_with_their_use_and_called_by() {
    let b = adt("PID|1||X1^^^RGH^MR||Bianchi^Laura^Maria^Jr^Dr^^L^^^^^^^^Lalla\rPV1|1|I\r");
    let name = &resources(&b, "Patient")[0]["name"];
    assert_eq!(name[0]["family"], "Bianchi");
    assert_eq!(name[0]["given"], serde_json::json!(["Laura", "Maria"]));
    assert_eq!(name[0]["prefix"], serde_json::json!(["Dr"]));
    assert_eq!(name[0]["suffix"], serde_json::json!(["Jr"]));
    assert_eq!(name[0]["use"], "official");
    // XPN.15 "Called By": a second HumanName of the same XPN.
    assert_eq!(name[1]["given"], serde_json::json!(["Lalla"]));
    assert_eq!(name[1]["use"], "nickname");
}

#[test]
fn cx_identifiers_take_an_oid_system_or_an_assigner() {
    let b = adt("PID|1||123^^^HOSP&2.16.840.1.113883.19.5&ISO^MR~456^^^LOCAL^PI\rPV1|1|I\r");
    let ids = &resources(&b, "Patient")[0]["identifier"];
    assert_eq!(ids[0]["system"], "urn:oid:2.16.840.1.113883.19.5");
    assert!(ids[0].get("assigner").is_none(), "a system, not an assigner");
    assert_eq!(ids[0]["type"]["coding"][0]["code"], "MR");
    assert_eq!(ids[0]["type"]["coding"][0]["system"], "http://terminology.hl7.org/CodeSystem/v2-0203");
    assert!(ids[1].get("system").is_none());
    let assigner = by_url(&b, ids[1]["assigner"]["reference"].as_str().unwrap());
    assert_eq!(assigner["identifier"][0]["value"], "LOCAL");
}

#[test]
fn xad_lines_and_address_type() {
    let b = adt("PID|1||X1||Rossi^Anna|||F|||Via Roma 1^Scala B^Milano^MI^20121^IT^H~Casella 5^^Milano^^^^M\rPV1|1|I\r");
    let a = &resources(&b, "Patient")[0]["address"];
    assert_eq!(a[0]["line"], serde_json::json!(["Via Roma 1", "Scala B"]));
    assert_eq!(a[0]["city"], "Milano");
    assert_eq!(a[0]["postalCode"], "20121");
    assert_eq!(a[0]["use"], "home");
    assert_eq!(a[1]["type"], "postal");
}

#[test]
fn xtn_numbers_and_email() {
    let b = adt("PID|1||X1||Rossi^Anna||||||||^PRN^PH^^39^02^5550142~^NET^Internet^anna@example.it\rPV1|1|I\r");
    let t = &resources(&b, "Patient")[0]["telecom"];
    assert_eq!(t[0]["system"], "phone");
    assert_eq!(t[0]["value"], "+39 02 5550142");
    assert_eq!(t[0]["use"], "home");
    assert_eq!(t[1]["system"], "email");
    assert_eq!(t[1]["value"], "anna@example.it");
}

#[test]
fn coded_values_translate_or_keep_their_coding() {
    let (b, r) = oru("OBX|1|CWE|5778-6^Color of Urine^LN||YEL^Yellow^99COL||||||F\rOBX|2|NM|2345-7^Glucose^LN||98|mg/dL|||||F\r");
    let obs = resources(&b, "Observation");
    // LN is LOINC.
    assert_eq!(obs[0]["code"]["coding"][0]["system"], "http://loinc.org");
    // A local coding system: the code stays, without a system, and the
    // report says why.
    assert_eq!(obs[0]["valueCodeableConcept"]["coding"][0]["code"], "YEL");
    assert!(obs[0]["valueCodeableConcept"]["coding"][0].get("system").is_none());
    assert!(r.notes.iter().any(|n| n.code == "coding_system_unknown"));
    // OBX-11 F through the guide's concept map.
    assert_eq!(obs[1]["status"], "final");
}

#[test]
fn numbers_keep_their_digits_and_sn_becomes_quantity_range_ratio() {
    let (b, _) = oru("OBX|1|NM|1||6.30|mg/dL|||||F\rOBX|2|SN|2||>=^5|mg/dL|||||F\rOBX|3|SN|3||^1^:^128||||||F\rOBX|4|SN|4||^2^-^5|mg/dL|||||F\r");
    let raw = serde_json::to_string(&b).unwrap();
    assert!(raw.contains("\"value\":6.30"), "digits kept");
    let obs = resources(&b, "Observation");
    assert_eq!(obs[1]["valueQuantity"]["comparator"], ">=");
    assert_eq!(obs[2]["valueRatio"]["denominator"]["value"], 128);
    assert_eq!(obs[3]["valueRange"]["low"]["value"], 2);
    assert_eq!(obs[3]["valueRange"]["high"]["unit"], "mg/dL");
}

#[test]
fn dates_keep_precision_and_take_the_message_time_zone() {
    let (b, r) = oru("OBX|1|DTM|1||202609||||||F|||20260915101500\r");
    let o = &resources(&b, "Observation")[0];
    assert_eq!(o["valueDateTime"], "2026-09");
    // No offset on OBX-14: MSH-7's (+0200).
    assert_eq!(o["effectiveDateTime"], "2026-09-15T10:15:00+02:00");
    assert!(!r.notes.iter().any(|n| n.code == "timezone_assumed"));
    let report = resources(&b, "DiagnosticReport");
    assert_eq!(report[0]["issued"], "2026-09-15T08:00:00+02:00");
    // An impossible date is reported, not written.
    let (_, r) = oru("OBX|1|DTM|1||20260230||||||F\r");
    assert!(r.not_converted.iter().any(|n| n.reason == Reason::InvalidValue && n.location.label() == "OBX-5"));
}

#[test]
fn hd_xcn_and_pl_make_linked_resources() {
    let b = adt("PID|1||X1||Rossi^Anna\rPV1|1|I|CARD^204^B^RGH^^^^^Cardiology ward bed B||||DOC1^Verdi^Marco^^^Dr.^^^NPI&2.16.840.1.113883.4.6&ISO\r");
    let enc = &resources(&b, "Encounter")[0];
    // The most specific level, the bed, with the description; part of the
    // room, part of the point of care, part of the facility.
    let bed = by_url(&b, enc["location"][0]["location"]["reference"].as_str().unwrap());
    assert_eq!(bed["identifier"][0]["value"], "B");
    assert_eq!(bed["description"], "Cardiology ward bed B");
    let room = by_url(&b, bed["partOf"]["reference"].as_str().unwrap());
    assert_eq!(room["identifier"][0]["value"], "204");
    let ward = by_url(&b, room["partOf"]["reference"].as_str().unwrap());
    assert_eq!(ward["identifier"][0]["value"], "CARD");
    let facility = by_url(&b, ward["partOf"]["reference"].as_str().unwrap());
    assert_eq!(facility["physicalType"]["coding"][0]["code"], "si");
    // XCN: the attending doctor, with XCN.9's OID as the identifier system.
    let doc = by_url(&b, enc["participant"][0]["individual"]["reference"].as_str().unwrap());
    assert_eq!(doc["name"][0]["family"], "Verdi");
    assert_eq!(doc["identifier"][0]["system"], "urn:oid:2.16.840.1.113883.4.6");
    // HD: the sending facility as an Organization.
    let header = &resources(&b, "MessageHeader")[0];
    assert_eq!(by_url(&b, header["sender"]["reference"].as_str().unwrap())["identifier"][0]["value"], "RGH");
}

#[test]
fn id_values_become_booleans() {
    let b = adt("PID|1||X1||Rossi^Anna|||||||||||||||||||Y|2\rPV1|1|I\r");
    assert_eq!(resources(&b, "Patient")[0]["multipleBirthInteger"], 2);
    let b = adt("PID|1||X1||Rossi^Anna|||||||||||||||||||Y||||||N\rPV1|1|I\r");
    let p = &resources(&b, "Patient")[0];
    assert_eq!(p["multipleBirthBoolean"], true);
    assert_eq!(p["deceasedBoolean"], false);
}

#[test]
fn a_missing_required_field_drops_the_resource_with_a_note() {
    // OBX-3 is required in v2, and Observation.code in FHIR.
    let (b, r) = oru("OBX|1|NM|||42|mg/dL|||||F\r");
    assert!(resources(&b, "Observation").is_empty());
    assert!(r.notes.iter().any(|n| n.code == "resource_dropped" && n.message.contains("code")));
    let value = r.not_converted.iter().find(|n| n.location.label().starts_with("OBX-5")).unwrap();
    assert_eq!(value.reason, Reason::RequiredMissing);
    // No link to it either.
    assert!(resources(&b, "DiagnosticReport")[0].get("result").is_none());
}

#[test]
fn options_change_bundle_type_ids_and_policies() {
    let msg = "MSH|^~\\&|LIS|LAB|HIS|RGH|20260915083012+0200||ORU^R01^ORU_R01|M3|P|2.5.1\rPID|1||MRN1\rORC|RE|O1|F1\rOBR|1|O1|F1|24331-1^Lipid panel^LN||||||||||||DOC1^Verdi||||||20260915080000|||F\rOBX|1|NM|2345-7^Glucose^LN||98|mg/dL|||||F\r";
    let t = convert(msg, &ConvertOptions { bundle_type: BundleType::Transaction, ..opts() }).unwrap();
    let b: serde_json::Value = serde_json::from_str(&t.bundle_json).unwrap();
    assert_eq!(b["type"], "transaction");
    assert_eq!(b["entry"][0]["request"]["method"], "POST");
    // Deterministic ids by default; random ones differ between runs.
    let r1 = convert(msg, &ConvertOptions { ids: IdMode::Random, ..opts() }).unwrap();
    let r2 = convert(msg, &ConvertOptions { ids: IdMode::Random, ..opts() }).unwrap();
    assert_ne!(r1.bundle_json, r2.bundle_json);
    // ORU: no ServiceRequest unless asked; then OBR-16 is its requester.
    assert!(resources(&b, "ServiceRequest").is_empty());
    let sr = convert(msg, &ConvertOptions { create_service_request: true, ..opts() }).unwrap();
    let b: serde_json::Value = serde_json::from_str(&sr.bundle_json).unwrap();
    let request = &resources(&b, "ServiceRequest")[0];
    let requester = by_url(&b, request["requester"]["reference"].as_str().unwrap());
    assert_eq!(requester["resourceType"], "Practitioner");
    assert_eq!(requester["name"][0]["family"], "Verdi");
    // Without Provenance.
    let np = convert(msg, &ConvertOptions { include_provenance: false, ..opts() }).unwrap();
    assert!(!np.bundle_json.contains("\"Provenance\""));
    assert!(!np.bundle_json.contains("BridgeLab"), "no converter Device without its Provenance");
    let b: serde_json::Value = serde_json::from_str(&np.bundle_json).unwrap();
    assert!(unresolved_references(&b).is_empty());
}

#[test]
fn unsupported_messages_and_texts_are_refused() {
    let e = convert("MSH|^~\\&|A|B|C|D|20260101||DFT^P03|1|P|2.5\rEVN|P03\r", &opts()).unwrap_err();
    assert!(matches!(&e, ConvertError::Unsupported { message_type, .. } if message_type == "DFT^P03"), "{e:?}");
    assert!(matches!(convert("{\"resourceType\":\"Patient\"}", &opts()), Err(ConvertError::NotHl7 { .. })));
    let two = "MSH|^~\\&|A|B|C|D|20260101||ADT^A04|1|P|2.5\rPID|1||X\rMSH|^~\\&|A|B|C|D|20260101||ADT^A08|2|P|2.5\rPID|1||Y\r";
    let second = convert(two, &ConvertOptions { message_index: 1, ..opts() }).unwrap();
    assert_eq!(second.message_type, "ADT^A08");
    assert_eq!(second.map, "ADT_A01");
    assert!(matches!(convert(two, &ConvertOptions { message_index: 2, ..opts() }), Err(ConvertError::NoSuchMessage { count: 2, .. })));
    assert!(supported().iter().any(|s| s.structure == "ADT_A01" && s.events.iter().any(|e| e == "ADT^A03")));
}

/// Random and malformed messages never make the converter panic, and what
/// it writes is valid R4 with every reference resolved: values with
/// non-ASCII text, broken and truncated escapes, HL7 nulls, impossible
/// dates, huge repetitions, segments in any order, header fields that ids
/// and references are made from (MSH-3 to MSH-10, EVN-2, PID-3) empty or
/// null. Each also converts as before with empty and null repetitions
/// added.
#[test]
fn random_and_malformed_messages_never_panic() {
    const TOKENS: &[&str] = &[
        "A", "Rossi", "12", "6.30", "-", "+", ".", " ", "é", "ß", "中文", "😀", "\"\"", "^", "&", "~", "\\", "\\F\\", "\\S\\", "\\XAéA\\",
        "\\X41\\", "\\XC3A9\\", "\\X4\\", "\\X\\", "\\.br\\", "\\.sp3\\", "\\Zfoo\\", "\\H\\", "\\E", "20260915", "2026", "20261301",
        "202609150830+0100", "20260915083012.1234-0500", "2026091525", "+2500", "NM", "SN", "CWE", "ST", "TX", "ED", "RP", "DT", "TM",
        "<", ">=", ":", "/", "F", "R", "X", "N", "Y", "ISO", "UUID", "URI", "2.16.840.1", "HL70001", "LN", "L", "MR", "PP", "EMR",
    ];
    const SEGMENTS: &[&str] = &["EVN", "PID", "PD1", "NK1", "PV1", "PV2", "ROL", "OBX", "NTE", "AL1", "DG1", "PR1", "IN1", "IN3", "ORC", "OBR", "SPM", "SFT", "PRT", "ZXX", "MRG"];
    const TYPES: &[&str] = &["ADT^A01", "ADT^A02", "ADT^A04^ADT_A01", "ADT^A05", "ADT^A06", "ADT^A08", "ADT^A09", "ADT^A11", "ADT^A17", "ADT^A03", "ORU^R01", "ORU^R01^ORU_R01"];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    // Kept apart, so the messages stay the same whatever is added to them.
    let mut added = Rng(0x2545_F491_4F6C_DD1D);
    let mut blanks = Rng(0x94D0_49BB_1331_11EB);
    let value = |rng: &mut Rng| -> String {
        if rng.below(40) == 0 {
            // A huge repetition.
            return "1~".repeat(300 + rng.below(700));
        }
        (0..1 + rng.below(6)).map(|_| rng.pick(TOKENS)).collect()
    };
    // BL_FUZZ_ROUNDS=3000 for a longer run.
    let rounds: usize = std::env::var("BL_FUZZ_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(300);
    let mut converted = 0;
    for round in 0..rounds {
        let mut msg = format!("MSH|^~\\&|{}|{}|R|F|{}||{}|M{round}|P|2.{}\r", value(&mut rng), value(&mut rng), rng.pick(&["20260915083012", "2026", "", "x"]), rng.pick(TYPES), rng.pick(&["3", "4", "5", "5.1", "7", "9", "1"]));
        for _ in 0..rng.below(14) {
            let seg = rng.pick(SEGMENTS);
            msg.push_str(seg);
            for _ in 0..1 + rng.below(45) {
                msg.push('|');
                if rng.below(3) == 0 {
                    msg.push_str(&value(&mut rng));
                }
            }
            msg.push('\r');
        }
        // Header fields ids and references are made from, sometimes empty
        // or null, with an EVN and a PID to blank in half the rounds.
        if blanks.below(2) == 0 {
            msg = msg.replacen('\r', "\rEVN|A01|20260915083012\rPID|1||X1^^^RGH^MR||Rossi^Anna\r", 1);
        }
        let (msg, _) = blank_headers(&msg, true, &mut blanks);
        let outcome = std::panic::catch_unwind(|| convert(&msg, &opts()));
        let Ok(result) = outcome else { panic!("convert panicked on {msg:?}") };
        let Ok(r) = result else { continue };
        converted += 1;
        let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
        assert!(errors.is_empty(), "{errors:?}\non {msg:?}");
        let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
        assert!(unresolved_references(&b).is_empty(), "on {msg:?}");
        // Empty and null repetitions added change nothing, however odd the
        // message (see `empty_and_null_repetitions_change_nothing`).
        let original = Repetitions::new(&msg);
        let mut reps = Repetitions::new(&msg);
        let fields = reps.fields();
        for _ in 0..1 + added.below(4) {
            let how = Add::ALL[added.below(Add::ALL.len())];
            reps.add(fields[added.below(fields.len())], how, &mut added);
        }
        assert_same_conversion(&format!("round {round}"), &r, &original, &reps, &opts());
    }
    assert!(converted > rounds * 2 / 3, "{converted} converted");
}

/// With `embed_source`, the original message goes into the Bundle once,
/// base64-encoded with its content type, and both Provenance point at it.
#[test]
fn the_original_message_is_embedded_once_when_asked() {
    let msg = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260922081500+0200||ADT^A01^ADT_A01|E1|P|2.5.1\rEVN|A01|20260922081500+0200\rPID|1||X1^^^RGH^MR||Galli^Teresa\rPV1|1|I\r";
    let r = convert(msg, &ConvertOptions { embed_source: true, ..opts() }).unwrap();
    let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
    assert!(errors.is_empty(), "{errors:?}");
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    assert!(unresolved_references(&b).is_empty());
    let docs = resources(&b, "DocumentReference");
    assert_eq!(docs.len(), 1, "one copy");
    let attachment = &docs[0]["content"][0]["attachment"];
    // The text converted, in UTF-8, and the content type says so.
    assert_eq!(attachment["contentType"], "x-application/hl7-v2+er7; charset=utf-8");
    use base64::Engine as _;
    let decoded = base64::engine::general_purpose::STANDARD.decode(attachment["data"].as_str().unwrap()).unwrap();
    assert_eq!(String::from_utf8(decoded).unwrap(), msg);
    // A message declaring another character set (decoded from Latin-1
    // before conversion) is embedded as the UTF-8 text the charset names.
    let latin = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260922081500+0200||ADT^A01^ADT_A01|E2|P|2.5.1|||||ITA|8859/1\rEVN|A01\rPID|1||X1^^^RGH^MR||Rossì^Niccolò\rPV1|1|I\r";
    let r2 = convert(latin, &ConvertOptions { embed_source: true, ..opts() }).unwrap();
    let b2: serde_json::Value = serde_json::from_str(&r2.bundle_json).unwrap();
    let doc = &resources(&b2, "DocumentReference")[0]["content"][0]["attachment"];
    assert_eq!(doc["contentType"], "x-application/hl7-v2+er7; charset=utf-8");
    let decoded = base64::engine::general_purpose::STANDARD.decode(doc["data"].as_str().unwrap()).unwrap();
    assert_eq!(String::from_utf8(decoded).unwrap(), latin);
    let url = b["entry"].as_array().unwrap().iter().find(|e| e["resource"]["resourceType"] == "DocumentReference").unwrap()["fullUrl"].clone();
    let provenance = resources(&b, "Provenance");
    let pointing = provenance.iter().filter(|p| p["entity"].as_array().is_some_and(|es| es.iter().any(|e| e["what"]["reference"] == url && e["role"] == "source"))).count();
    assert_eq!(pointing, 2, "the source and the transformation Provenance");
    // Not asked: no copy.
    let r = convert(msg, &opts()).unwrap();
    assert!(!r.bundle_json.contains("DocumentReference"));
}

/// Text split over repetitions is written once even when the first ones
/// are empty or the HL7 null.
#[test]
fn text_starting_with_empty_repetitions_is_kept() {
    let (b, _) = oru("OBX|1|TX|1||~First line.~Second line.||||||F\rOBX|2|FT|2||\"\"~After a null.||||||F\rOBX|3|ST|3||~~Third only||||||F\r");
    let obs = resources(&b, "Observation");
    assert_eq!(obs[0]["valueString"], "First line.\nSecond line.");
    assert_eq!(obs[1]["valueString"], "After a null.");
    assert_eq!(obs[2]["valueString"], "Third only");
}

/// Each CWE triplet is translated in its own coding, found by where its
/// code was read, not by the code: the primary and an alternate can carry
/// the same code in two systems.
#[test]
fn codings_translate_from_their_own_triplet() {
    let (b, r) = oru("OBX|1|NM|1||5|mg/dL||H^Local high^99LOCAL^H^High^HL70078|||F\r");
    let codings = &resources(&b, "Observation")[0]["interpretation"][0]["coding"];
    assert_eq!(codings.as_array().unwrap().len(), 2, "{codings}");
    // The local coding as sent (its system has no URI) …
    assert_eq!(codings[0]["code"], "H");
    assert_eq!(codings[0]["display"], "Local high");
    assert!(codings[0].get("system").is_none());
    // … and the HL7 one translated.
    assert_eq!(codings[1]["system"], "http://terminology.hl7.org/CodeSystem/v3-ObservationInterpretation");
    assert_eq!(codings[1]["display"], "High");
    assert!(!r.not_converted.iter().any(|n| n.location.label().starts_with("OBX-8") && n.reason != Reason::VocabMiss));

    // The same code and system twice, with two texts: both translate to one
    // coding of the concept, and both triplets are in it.
    let (b, r) = oru("OBX|1|NM|1||5|mg/dL||H^High^HL70078^H^Above high normal^HL70078|||F\r");
    let codings = &resources(&b, "Observation")[0]["interpretation"][0]["coding"];
    assert_eq!(codings.as_array().unwrap().len(), 1, "{codings}");
    assert_eq!(codings[0]["display"], "High");
    assert!(!r.not_converted.iter().any(|n| n.location.label().starts_with("OBX-8")), "{:?}", r.not_converted);

    // Without a concept map, the two codings stay, each with its text.
    let (b, _) = oru("OBX|1|NM|X1^Text A^LN^X1^Text B^LN||5|mg/dL|||||F\r");
    let codings = &resources(&b, "Observation")[0]["code"]["coding"];
    assert_eq!(codings.as_array().unwrap().iter().map(|c| c["display"].as_str().unwrap()).collect::<Vec<_>>(), ["Text A", "Text B"]);
}

/// Equal values read from different places are different values: only the
/// same place written twice, or a constant written twice, goes once.
#[test]
fn equal_values_from_different_places_are_all_kept() {
    // Two given names that happen to be the same.
    let b = adt("PID|1||X1||Smith^John^John\rPV1|1|I\r");
    assert_eq!(resources(&b, "Patient")[0]["name"][0]["given"], serde_json::json!(["John", "John"]));
    // Two equal results: two components.
    let (b, _) = oru("OBX|1|NM|2345-7^Glucose^LN||98~98|mg/dL|||||F\r");
    let components = resources(&b, "Observation")[0]["component"].as_array().unwrap().clone();
    assert_eq!(components.iter().map(|c| c["valueQuantity"]["value"].as_i64().unwrap()).collect::<Vec<_>>(), [98, 98]);
    assert!(components.iter().all(|c| c["valueQuantity"]["unit"] == "mg/dL" && c["code"]["coding"][0]["code"] == "2345-7"));
    // The same identifier in PID-2 and PID-3: the guide maps them to two
    // Identifiers (identifier[1] and [2]), and both stay.
    let b = adt("PID|1|A123^^^RGH^MR|A123^^^RGH^MR||Rossi^Anna\rPV1|1|I\r");
    let ids: Vec<&str> = resources(&b, "Patient")[0]["identifier"].as_array().unwrap().iter().map(|i| i["value"].as_str().unwrap()).collect();
    assert_eq!(ids, ["A123", "A123"]);
    // Links written twice by two rows go once (EVN's and MSH-4's
    // Provenance target the MessageHeader).
    let b = adt("PID|1||X1||Rossi^Anna\rPV1|1|I\r");
    let header = b["entry"][0]["fullUrl"].as_str().unwrap().to_string();
    for p in resources(&b, "Provenance") {
        let targets: Vec<&serde_json::Value> = p["target"].as_array().unwrap().iter().filter(|t| t["reference"] == header).collect();
        assert!(targets.len() <= 1, "{p}");
    }
}

/// A field that repeats into an element holding one value: the first
/// repetition fills it, the same value again is in it, another value is
/// reported, never merged in.
#[test]
fn a_second_repetition_does_not_merge_into_a_single_value() {
    let msg = |pid7: &str, nk1: &str| {
        let text = format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20260915083012+0200||ADT^A01^ADT_A01|M1|P|2.5.1\rEVN|A01|20260915083012+0200\rPID|1||X1||Rossi^Anna||{pid7}\rNK1|1|{nk1}|EMC^Emergency contact^HL70063\rPV1|1|I\r");
        convert(&text, &opts()).unwrap()
    };
    let r = msg("19740322~19740322", "Neri^Carlo~Bassi^Ugo");
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    let patient = &resources(&b, "Patient")[0];
    assert_eq!(patient["birthDate"], "1974-03-22");
    assert!(!r.not_converted.iter().any(|n| n.location.label().starts_with("PID-7")), "the same date twice is converted");
    let contact = &patient["contact"][0]["name"];
    assert_eq!(contact["family"], "Neri");
    assert_eq!(contact["given"], serde_json::json!(["Carlo"]), "{contact}");
    // The second name is not lost: the RelatedPerson, whose names repeat,
    // has both.
    let related = &resources(&b, "RelatedPerson")[0]["name"];
    assert_eq!(related.as_array().unwrap().iter().map(|n| n["family"].as_str().unwrap()).collect::<Vec<_>>(), ["Neri", "Bassi"]);
    assert!(!r.not_converted.iter().any(|n| n.location.label().starts_with("NK1-2")));
    let r = msg("19740322~19800101", "Neri^Carlo");
    let other = r.not_converted.iter().find(|n| n.location.label() == "PID-7[2]").unwrap();
    assert_eq!(other.reason, Reason::SingleValueTaken);
}

/// Empty and HL7 null repetitions hold no value: OBX-5's values are
/// numbered by the values alone, so OBX-3's code and OBX-6's units, given
/// once, go with every value wherever the empty one sits.
#[test]
fn values_after_an_empty_or_null_repetition_keep_their_code_and_units() {
    for obx5 in ["98~105", "~98~105", "98~~105", "98~105~", "\"\"~98~105", "98~\"\"~105", "~\"\"~98~~105~"] {
        let (b, r) = oru(&format!("OBX|1|NM|2345-7^Glucose^LN||{obx5}|mg/dL|||||F\r"));
        let obs = resources(&b, "Observation");
        let components = obs[0]["component"].as_array().unwrap_or_else(|| panic!("{obx5}: no components in {}", obs[0]));
        let got: Vec<(i64, &str, &str)> = components
            .iter()
            .map(|c| (c["valueQuantity"]["value"].as_i64().unwrap(), c["code"]["coding"][0]["code"].as_str().unwrap(), c["valueQuantity"]["unit"].as_str().unwrap()))
            .collect();
        assert_eq!(got, [(98, "2345-7", "mg/dL"), (105, "2345-7", "mg/dL")], "{obx5}");
        let lost: Vec<_> = r.not_converted.iter().filter(|n| n.location.label().starts_with("OBX-") && n.reason != Reason::Hl7Null && !n.technical).map(|n| n.location.label()).collect();
        assert!(!lost.iter().any(|l| ["OBX-3", "OBX-5", "OBX-6"].iter().any(|f| l.starts_with(f))), "{obx5}: {lost:?}");
    }
    // Units that repeat as the values do pair by value too.
    let (b, _) = oru("OBX|1|NM|2345-7^Glucose^LN||~98~~5.4|~mg/dL~\"\"~mmol/L|||||F\r");
    let units: Vec<&str> = resources(&b, "Observation")[0]["component"].as_array().unwrap().iter().map(|c| c["valueQuantity"]["unit"].as_str().unwrap()).collect();
    assert_eq!(units, ["mg/dL", "mmol/L"]);
    // One value after a null is one value, as `98` alone; the null is
    // reported as such.
    let (b, r) = oru("OBX|1|NM|2345-7^Glucose^LN||\"\"~98|mg/dL|||||F\r");
    let (single, _) = oru("OBX|1|NM|2345-7^Glucose^LN||98|mg/dL|||||F\r");
    assert_eq!(resources(&b, "Observation")[0]["valueQuantity"], resources(&single, "Observation")[0]["valueQuantity"]);
    assert_eq!(resources(&b, "Observation")[0]["valueQuantity"]["unit"], "mg/dL");
    assert!(r.not_converted.iter().any(|n| n.location.label() == "OBX-5" && n.reason == Reason::Hl7Null), "{:?}", r.not_converted);
}

/// A repetition that holds no value, added to a field.
#[derive(Clone, Copy, Debug)]
enum Add {
    LeadingEmpty,
    MiddleEmpty,
    TrailingEmpty,
    LeadingNull,
    MiddleNull,
}

impl Add {
    const ALL: [Add; 5] = [Add::LeadingEmpty, Add::MiddleEmpty, Add::TrailingEmpty, Add::LeadingNull, Add::MiddleNull];
}

/// A repetition's text, and its number in the original message (`None`
/// for one added).
type Repetition = (String, Option<u16>);

/// A message read as segments of fields of repetitions.
struct Repetitions {
    segments: Vec<Vec<Vec<Repetition>>>,
}

impl Repetitions {
    fn new(text: &str) -> Repetitions {
        let segments = text
            .split('\r')
            .filter(|s| !s.is_empty())
            .map(|seg| {
                seg.split('|')
                    .enumerate()
                    .map(|(k, field)| {
                        // MSH-2 holds the separators themselves.
                        if seg.starts_with("MSH") && k == 1 {
                            return vec![(field.to_string(), Some(1))];
                        }
                        field.split('~').enumerate().map(|(r, v)| (v.to_string(), Some(r as u16 + 1))).collect()
                    })
                    .collect()
            })
            .collect();
        Repetitions { segments }
    }

    /// The fields that can take a repetition: every one but the segment
    /// name and MSH-1/MSH-2, as (segment, index in the segment's parts).
    fn fields(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (i, seg) in self.segments.iter().enumerate() {
            let first = if seg[0][0].0 == "MSH" { 2 } else { 1 };
            out.extend((first..seg.len()).map(|k| (i, k)));
        }
        out
    }

    /// Whether a field holds something: a value or the HL7 null.
    fn sent(&self, (i, k): (usize, usize)) -> bool {
        self.segments[i][k].iter().any(|(v, _)| v.chars().any(|c| !matches!(c, '^' | '&' | ' ')))
    }

    /// Adds one repetition to a field; false when `how` does not apply
    /// there.
    fn add(&mut self, (i, k): (usize, usize), how: Add, rng: &mut Rng) -> bool {
        let n = self.segments[i][k].len();
        let null = matches!(how, Add::LeadingNull | Add::MiddleNull);
        // A null next to nothing would make an empty field null.
        if null && !self.sent((i, k)) {
            return false;
        }
        let at = match how {
            Add::LeadingEmpty | Add::LeadingNull => 0,
            Add::TrailingEmpty => n,
            Add::MiddleEmpty | Add::MiddleNull if n < 2 => return false,
            Add::MiddleEmpty | Add::MiddleNull => 1 + rng.below(n - 1),
        };
        self.segments[i][k].insert(at, (if null { "\"\"" } else { "" }.to_string(), None));
        true
    }

    fn text(&self) -> String {
        let mut out = String::new();
        for seg in &self.segments {
            let fields: Vec<String> = seg.iter().map(|reps| reps.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>().join("~")).collect();
            out.push_str(&fields.join("|"));
            out.push('\r');
        }
        out
    }

    /// Where a position of the converted message was in the original one:
    /// `None` for a repetition added.
    fn original(&self, p: Position) -> Option<Position> {
        if p.field == 0 || p.repetition == 0 {
            return Some(p);
        }
        let seg = &self.segments[p.segment_index as usize];
        let k = if seg[0][0].0 == "MSH" { p.field as usize - 1 } else { p.field as usize };
        let reps = &seg[k];
        let rep = reps.get(p.repetition as usize - 1).map_or(Some(p.repetition), |(_, r)| *r)?;
        Some(Position { repetition: rep, ..p })
    }
}

/// The Bundle with its ids, which hash the message text, numbered by first
/// appearance, and the embedded copy of the message left out.
fn without_ids(json: &str) -> String {
    static UUID: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let uuid = UUID.get_or_init(|| regex::Regex::new(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap());
    let mut seen: Vec<String> = Vec::new();
    let text = uuid.replace_all(json, |c: &regex::Captures| {
        let id = c[0].to_string();
        let n = seen.iter().position(|s| *s == id).unwrap_or_else(|| {
            seen.push(id);
            seen.len() - 1
        });
        format!("id-{n}")
    });
    let mut b: serde_json::Value = serde_json::from_str(&text).unwrap();
    for e in b["entry"].as_array_mut().into_iter().flatten() {
        if e["resource"]["resourceType"] == "DocumentReference" {
            for c in e["resource"]["content"].as_array_mut().into_iter().flatten() {
                c["attachment"]["data"] = serde_json::Value::Null;
            }
        }
    }
    serde_json::to_string_pretty(&b).unwrap()
}

/// The report of a conversion as comparable text, positions read in the
/// original message; the `""` repetitions added are left out, and each must
/// be reported as the HL7 null.
fn report_in_original(r: &ConversionResult, reps: &Repetitions) -> Vec<String> {
    let mut out = vec![format!("{} {} {} {:?}", r.message_type, r.map, r.version, r.stats.resources), format!("{} {} {}", r.stats.entries, r.stats.segments, r.stats.deduplicated)];
    for n in &r.notes {
        let mut n = n.clone();
        if let Some(l) = n.location.as_mut() {
            let Some(p) = reps.original(l.position) else { panic!("a note on a repetition added: {} {}", n.code, n.message) };
            l.position = p;
        }
        out.push(serde_json::to_string(&n).unwrap());
    }
    for n in &r.not_converted {
        let mut n = n.clone();
        match reps.original(n.location.position) {
            Some(p) => n.location.position = p,
            None => {
                assert_eq!(n.reason, Reason::Hl7Null, "{n:?}");
                assert_eq!(n.value, "\"\"", "{n:?}");
                continue;
            }
        }
        out.push(serde_json::to_string(&n).unwrap());
    }
    out
}

/// Converts the message `reps` holds and checks it gives what `base`, the
/// conversion of `original`, gave: the same Bundle and report, as
/// `empty_and_null_repetitions_change_nothing` says.
fn assert_same_conversion(what: &str, base: &ConversionResult, original: &Repetitions, reps: &Repetitions, options: &ConvertOptions) {
    let changed = reps.text();
    let r = convert(&changed, options).unwrap_or_else(|e| panic!("{what}: {e:?}\nfor {changed:?}"));
    let (expected, got) = (without_ids(&base.bundle_json), without_ids(&r.bundle_json));
    if expected != got {
        let (a, b): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), got.lines().collect());
        let at = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        let around = |l: &[&str]| l[at.saturating_sub(8).min(l.len())..(at + 3).min(l.len())].join("\n");
        panic!("{what}: the Bundle differs at line {at}\nexpected:\n{}\ngot:\n{}\nfor {changed:?}", around(&a), around(&b));
    }
    assert_eq!(report_in_original(&r, reps), report_in_original(base, original), "{what}: the report differs for\n{changed:?}");
}

/// Adding empty repetitions (first, between two, last) or HL7 null ones
/// to any field changes nothing: the same Bundle (ids aside, as they hash
/// the text) and the same report, read in the original message, plus an
/// `hl7_null` entry for each `""` added. Every fixture, as it is and with
/// some header fields blanked (each converting to valid R4), with every
/// field changed at once in each way, and with a few repetitions added at
/// random.
#[test]
fn empty_and_null_repetitions_change_nothing() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v2fhir");
    let mut cases: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "hl7"))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().to_string(), read_fixture(&p).replace("\r\n", "\r").replace('\n', "\r")))
        .collect();
    cases.sort();
    // Values that repeat where shared fields are broadcast to them.
    cases.push((
        "repeated_obx".into(),
        "MSH|^~\\&|LIS|LAB|HIS|RGH|20260915083012+0200||ORU^R01^ORU_R01|M2|P|2.5.1\rPID|1||MRN1^^^RGH^MR~MRN2^^^RGH^PI||Rossi^Mario~Rossi^M\rOBR|1|O1|F1|24331-1^Lipid panel^LN|||20260915070000|||||||||||||||20260915080000|||F\rOBX|1|NM|2345-7^Glucose^LN||98~105|mg/dL|70-99|H~N|||F\rOBX|2|NM|2093-3^Cholesterol^LN||190~5.4|mg/dL~mmol/L|||||F\rOBX|3|TX|1||First~Second||||||F\r".into(),
    ));
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    // Each fixture also with header fields that ids and references are
    // made from blanked (MSH-9 kept: it picks the map).
    let blanked: Vec<(String, String)> = cases
        .iter()
        .map(|(name, text)| {
            let (text, which) = blank_headers(text, false, &mut rng);
            (format!("{name} with {which:?} blank"), text)
        })
        .collect();
    cases.extend(blanked);
    let mut compared = 0;
    for (name, text) in &cases {
        let options = options_for(name.split(' ').next().unwrap_or(name));
        let base = convert(text, &options).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let errors: Vec<_> = validate_bundle(&base.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
        assert!(errors.is_empty(), "{name}: {errors:?}");
        let original = Repetitions::new(text);
        let mut variants: Vec<(String, Repetitions)> = Vec::new();
        for how in Add::ALL {
            let mut reps = Repetitions::new(text);
            for field in reps.fields() {
                reps.add(field, how, &mut rng);
            }
            variants.push((format!("{how:?} everywhere"), reps));
        }
        for round in 0..6 {
            let mut reps = Repetitions::new(text);
            let fields = reps.fields();
            let mut added = Vec::new();
            for _ in 0..1 + rng.below(5) {
                let field = fields[rng.below(fields.len())];
                let how = Add::ALL[rng.below(Add::ALL.len())];
                if reps.add(field, how, &mut rng) {
                    added.push(format!("{how:?} at {field:?}"));
                }
            }
            variants.push((format!("round {round}: {added:?}"), reps));
        }
        for (what, reps) in variants {
            assert_same_conversion(&format!("{name}, {what}"), &base, &original, &reps, &options);
            compared += 1;
        }
    }
    assert!(compared >= cases.len() * 11, "{compared}");
}

/// A DG1 in the context of an episode of care: an EpisodeOfCare holds the
/// diagnosis with its role and rank. The guide's map gives it no status,
/// which R4 requires; it is written `active`, with a note, rather than the
/// episode being dropped. As the guide's message map has it, each DG1
/// makes its own EpisodeOfCare (as it makes its own Condition).
#[test]
fn a_diagnosis_of_an_episode_of_care_keeps_its_episode() {
    let msg = "MSH|^~\\&|HIS|RGH|EHR|RGH|20261002101500+0200||ADT^A01^ADT_A01|E2|P|2.5.1\rEVN|A01|20261002101500+0200\rPID|1||X1^^^RGH^MR||Conti^Paolo\rPV1|1|I\rDG1|1||C34.1^Lung cancer^I10||20260820|F|||||||||1\rDG1|2||J44.9^COPD^I10||20190311|W|||||||||2\r";
    let r = convert(msg, &ConvertOptions { dg1_context: Dg1Context::EpisodeOfCare, ..opts() }).unwrap();
    let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
    assert!(errors.is_empty(), "{errors:?}");
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    assert!(unresolved_references(&b).is_empty());
    let episodes = resources(&b, "EpisodeOfCare");
    let mut seen = Vec::new();
    for episode in &episodes {
        assert_eq!(episode["status"], "active");
        assert_eq!(by_url(&b, episode["patient"]["reference"].as_str().unwrap())["resourceType"], "Patient");
        for d in episode["diagnosis"].as_array().unwrap() {
            let condition = by_url(&b, d["condition"]["reference"].as_str().unwrap());
            let role = d["role"]["coding"][0]["code"].as_str().unwrap_or_else(|| panic!("no role in {d}"));
            seen.push((condition["code"]["coding"][0]["code"].as_str().unwrap(), role, d["rank"].as_i64().unwrap()));
        }
    }
    assert_eq!(seen, [("C34.1", "F", 1), ("J44.9", "W", 2)], "{}", r.bundle_json);
    let notes: Vec<_> = r.notes.iter().filter(|n| n.code == "required_fallback" && n.params.get("resource").is_some_and(|t| t == "EpisodeOfCare")).collect();
    assert_eq!(notes.len(), episodes.len(), "each status is noted");
    assert!(notes.iter().all(|n| n.params["value"] == "active" && n.params["element"] == "status"));
    assert!(!r.not_converted.iter().any(|n| ["DG1-3", "DG1-6", "DG1-15"].iter().any(|f| n.location.label().starts_with(f))), "{:?}", r.not_converted);
}

/// Every option value other than the default converts every fixture to
/// valid R4 with every reference resolved, and puts in the Bundle what it
/// asks for: a resource made only under an option must have every element
/// R4 requires in it, or it is dropped (a DG1 in the episode-of-care
/// context once made an EpisodeOfCare without a status, always dropped).
#[test]
fn every_option_value_converts_every_fixture() {
    use serde_json::Value;
    // Every option is named here: a new one does not compile until it is
    // given its values below.
    let ConvertOptions {
        bundle_type: _,
        ids: _,
        timezone: _,
        message_index: _,
        include_provenance: _,
        create_service_request: _,
        dg1_context: _,
        sft_is_source: _,
        embed_source: _,
        now: _,
        converter_version: _,
    } = opts();
    for c in [Dg1Context::Patient, Dg1Context::Encounter, Dg1Context::EpisodeOfCare] {
        match c {
            Dg1Context::Patient | Dg1Context::Encounter | Dg1Context::EpisodeOfCare => {}
        }
    }
    for t in [BundleType::Message, BundleType::Collection, BundleType::Transaction] {
        match t {
            BundleType::Message | BundleType::Collection | BundleType::Transaction => {}
        }
    }
    // The message the fixture holds, the Bundle with the default options,
    // and the one with the option.
    struct Case<'a> {
        text: &'a str,
        base: &'a Value,
        b: &'a Value,
    }
    impl Case<'_> {
        fn sends(&self, seg: &str) -> bool {
            self.text.split('\r').any(|s| s.split('|').next() == Some(seg))
        }
        fn target(&self, reference: &Value) -> &Value {
            by_url(self.b, reference.as_str().unwrap_or_default())
        }
    }
    // An option's name, how to set it, and what it must put in the Bundle.
    type Variant = (&'static str, fn(&mut ConvertOptions), fn(&Case) -> Result<(), String>);
    let variants: Vec<Variant> = vec![
        ("create_service_request", |o| o.create_service_request = true, |c| {
            // The guide makes it from an ORC of an ORU.
            if !(c.sends("ORC") && c.sends("OBR")) {
                return Ok(());
            }
            let requests = resources(c.b, "ServiceRequest");
            let based_on = resources(c.b, "DiagnosticReport").iter().any(|r| r["basedOn"].as_array().into_iter().flatten().any(|x| c.target(&x["reference"])["resourceType"] == "ServiceRequest"));
            (!requests.is_empty() && based_on).then_some(()).ok_or_else(|| "no ServiceRequest the report is based on".into())
        }),
        ("dg1_context=encounter", |o| o.dg1_context = Dg1Context::Encounter, |c| {
            // Where the default makes a Condition of a DG1, with a visit.
            if resources(c.base, "Condition").is_empty() || resources(c.b, "Encounter").is_empty() {
                return Ok(());
            }
            let diagnoses: Vec<&Value> = resources(c.b, "Encounter").iter().flat_map(|e| e["diagnosis"].as_array().into_iter().flatten()).collect();
            let conditions = diagnoses.iter().all(|d| c.target(&d["condition"]["reference"])["resourceType"] == "Condition");
            (!diagnoses.is_empty() && conditions).then_some(()).ok_or_else(|| "no Encounter.diagnosis".into())
        }),
        ("dg1_context=episode_of_care", |o| o.dg1_context = Dg1Context::EpisodeOfCare, |c| {
            if resources(c.base, "Condition").is_empty() {
                return Ok(());
            }
            let episodes = resources(c.b, "EpisodeOfCare");
            let complete = !episodes.is_empty()
                && episodes.iter().all(|e| {
                    e["status"].is_string()
                        && c.target(&e["patient"]["reference"])["resourceType"] == "Patient"
                        && e["diagnosis"].as_array().is_some_and(|ds| ds.iter().all(|d| c.target(&d["condition"]["reference"])["resourceType"] == "Condition"))
                });
            complete.then_some(()).ok_or_else(|| "no EpisodeOfCare with its status, patient and diagnoses".into())
        }),
        ("sft_is_source", |o| o.sft_is_source = true, |c| {
            if !c.sends("SFT") {
                return Ok(());
            }
            let source = resources(c.b, "Provenance").iter().flat_map(|p| p["entity"].as_array().into_iter().flatten()).any(|e| e["role"] == "source" && c.target(&e["what"]["reference"])["resourceType"] == "Device");
            source.then_some(()).ok_or_else(|| "the SFT Device is not the source".into())
        }),
        ("embed_source", |o| o.embed_source = true, |c| {
            let docs = resources(c.b, "DocumentReference");
            (docs.len() == 1 && docs[0]["content"][0]["attachment"]["data"].is_string()).then_some(()).ok_or_else(|| "the message is not embedded once".into())
        }),
        ("include_provenance=false", |o| o.include_provenance = false, |c| resources(c.b, "Provenance").is_empty().then_some(()).ok_or_else(|| "a Provenance".into())),
        ("bundle_type=collection", |o| o.bundle_type = BundleType::Collection, |c| (c.b["type"] == "collection").then_some(()).ok_or_else(|| "the type".into())),
        ("bundle_type=transaction", |o| o.bundle_type = BundleType::Transaction, |c| {
            let posts = c.b["entry"].as_array().unwrap().iter().all(|e| e["request"]["method"] == "POST");
            (c.b["type"] == "transaction" && posts).then_some(()).ok_or_else(|| "not a transaction".into())
        }),
        ("ids=random", |o| o.ids = IdMode::Random, |c| {
            let id = |b: &Value| b["entry"][0]["fullUrl"].clone();
            (id(c.b) != id(c.base)).then_some(()).ok_or_else(|| "the ids are the deterministic ones".into())
        }),
        ("timezone=local", |o| o.timezone = TimeZone::Local, |_| Ok(())),
    ];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v2fhir");
    let mut fixtures: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "hl7")).collect();
    fixtures.sort();
    let mut checked = 0;
    let mut applied: std::collections::BTreeMap<&str, usize> = Default::default();
    for path in &fixtures {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let text = read_fixture(path).replace("\r\n", "\r").replace('\n', "\r");
        let base: Value = serde_json::from_str(&convert(&text, &opts()).unwrap().bundle_json).unwrap();
        for (option, set, check) in &variants {
            let mut o = opts();
            set(&mut o);
            let r = convert(&text, &o).unwrap_or_else(|e| panic!("{name} with {option}: {e:?}"));
            let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
            assert!(errors.is_empty(), "{name} with {option}: {errors:?}");
            let b: Value = serde_json::from_str(&r.bundle_json).unwrap();
            assert!(unresolved_references(&b).is_empty(), "{name} with {option}: {:?}", unresolved_references(&b));
            let case = Case { text: &text, base: &base, b: &b };
            if let Err(e) = check(&case) {
                panic!("{name} with {option}: {e}\n{}", r.bundle_json);
            }
            // How many fixtures the option changes, so the checks above
            // are known to bite.
            if b != base {
                *applied.entry(option).or_default() += 1;
            }
            checked += 1;
        }
    }
    assert_eq!(checked, fixtures.len() * variants.len());
    for (option, _, _) in &variants {
        assert!(applied.get(option).copied().unwrap_or(0) > 0, "{option} changes no fixture: {applied:?}");
    }
}

const BATCH_ADT: &str = "MSH|^~\\&|HIS|RGH|LIS|LAB|20261001090000+0200||ADT^A01^ADT_A01|B1M1|P|2.5.1\rEVN|A01|20261001090000+0200\rPID|1||X1^^^RGH^MR||Rossi^Anna||19740322|F\rPV1|1|I|CARD^204^B^RGH\r";
const BATCH_ORU: &str = "MSH|^~\\&|LIS|LAB|HIS|RGH|20261001091500+0200||ORU^R01^ORU_R01|B1M2|P|2.5.1\rPID|1||X1^^^RGH^MR||Rossi^Anna\rOBR|1|O1|F1|24331-1^Lipid panel^LN|||20261001070000|||||||||||||||20261001080000|||F\rOBX|1|NM|2345-7^Glucose^LN||98|mg/dL|||||F\r";
const BATCH_HEADERS: &str = "FHS|^~\\&|HIS|RGH|LIS|LAB|20261001090000+0200||F1\rBHS|^~\\&|HIS|RGH|LIS|LAB|20261001090000+0200||B1\r";

/// Message `index` of `text`, checked: valid R4, every reference resolved,
/// and no batch envelope in the report.
fn convert_checked(text: &str, index: usize) -> ConversionResult {
    let r = convert(text, &ConvertOptions { message_index: index, ..opts() }).unwrap_or_else(|e| panic!("message {index}: {e:?} in {text:?}"));
    let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
    assert!(errors.is_empty(), "message {index}: {errors:?}");
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    assert!(unresolved_references(&b).is_empty(), "message {index}");
    let envelope = |l: &report::Location| ["FHS", "BHS", "BTS", "FTS"].contains(&l.segment.as_str());
    assert!(!r.not_converted.iter().any(|n| envelope(&n.location)), "message {index}: {:?}", r.not_converted);
    assert!(!r.notes.iter().filter_map(|n| n.location.as_ref()).any(envelope), "message {index}: {:?}", r.notes);
    r
}

/// The whole result as text, for comparing two conversions.
fn result_text(r: &ConversionResult) -> String {
    serde_json::to_string(r).unwrap()
}

/// Each message of a batch file converts as it does alone: the FHS and
/// BHS before the first and the BTS and FTS after the last are no part of
/// it, nor reported as values not converted. A batch of one message too.
#[test]
fn each_message_of_a_batch_converts_as_it_does_alone() {
    let alone = [result_text(&convert_checked(BATCH_ADT, 0)), result_text(&convert_checked(BATCH_ORU, 0))];
    let two = format!("{BATCH_HEADERS}{BATCH_ADT}{BATCH_ORU}BTS|2\rFTS|1\r");
    for (what, text) in [("CR", two.clone()), ("LF", two.replace('\r', "\n")), ("CR LF", two.replace('\r', "\r\n"))] {
        for (i, expected) in alone.iter().enumerate() {
            assert_eq!(&result_text(&convert_checked(&text, i)), expected, "{what}, message {i}");
        }
        assert_eq!(convert(&text, &ConvertOptions { message_index: 2, ..opts() }).unwrap_err(), ConvertError::NoSuchMessage { index: 2, count: 2 }, "{what}");
    }
    // A batch of one message, with its envelopes or a BHS alone.
    for text in [format!("{BATCH_HEADERS}{BATCH_ADT}BTS|1\rFTS|1\r"), format!("BHS|^~\\&|HIS|RGH\r{BATCH_ADT}BTS|1\r")] {
        assert_eq!(result_text(&convert_checked(&text, 0)), alone[0], "{text:?}");
        assert_eq!(convert(&text, &ConvertOptions { message_index: 1, ..opts() }).unwrap_err(), ConvertError::NoSuchMessage { index: 1, count: 1 });
    }
    // Envelopes alone hold no message.
    assert!(matches!(convert(&format!("{BATCH_HEADERS}BTS|0\rFTS|1\r"), &opts()), Err(ConvertError::NotHl7 { .. })));
}

/// The converter takes the messages the message list shows, by the same
/// index: past log text, a log prefix and MLLP frame bytes, and with a
/// header the parser refuses as a message of its own, which cannot be
/// converted.
#[test]
fn messages_are_the_ones_the_message_list_shows() {
    let alone = [result_text(&convert_checked(BATCH_ADT, 0)), result_text(&convert_checked(BATCH_ORU, 0))];
    // Log text before and between messages, a log prefix on an MSH line.
    let log = format!(
        "2026-10-01 09:00:00,001 INFO  [ADT_IN] Received:\n{}2026-10-01 09:00:00,050 INFO  [ADT_IN] ACK sent AA\n2026-10-01 09:15:00,002 INFO  [LAB_IN] Received: {}",
        BATCH_ADT.replace('\r', "\n"),
        BATCH_ORU
    );
    // MLLP frames, the end block after the last CR or right after the
    // last segment.
    let mllp = format!("\x0b{BATCH_ADT}\x1c\r\x0b{}\x1c\r", BATCH_ORU.trim_end_matches('\r'));
    for (what, text) in [("log", log), ("MLLP", mllp)] {
        for (i, expected) in alone.iter().enumerate() {
            assert_eq!(&result_text(&convert_checked(&text, i)), expected, "{what}, message {i}");
        }
    }
    // Everything at once, with an unreadable header after the first
    // message: the list's index is the converter's.
    let text = format!("{BATCH_HEADERS}log line\r\x0b{BATCH_ADT}\x1c\rMSH|^^\\&|A|B\rPID|2\r{BATCH_ORU}BTS|3\rFTS|1\r");
    let list = crate::parser::hl7::message_list::build(text.as_bytes());
    assert_eq!(list.len(), 3);
    for i in 0..list.len() {
        let own = std::str::from_utf8(list.message_bytes(i)).unwrap();
        match (convert(&text, &ConvertOptions { message_index: i, ..opts() }), convert(own, &opts())) {
            (Ok(a), Ok(b)) => assert_eq!(result_text(&a), result_text(&b), "message {i}"),
            (Err(ConvertError::NotHl7 { .. }), Err(ConvertError::NotHl7 { .. })) => assert!(list.entries()[i].bad_header(), "message {i}"),
            (a, b) => panic!("message {i}: {a:?} against {b:?}"),
        }
    }
    assert_eq!(result_text(&convert_checked(&text, 2)), alone[1]);
    assert_eq!(convert(&text, &ConvertOptions { message_index: 3, ..opts() }).unwrap_err(), ConvertError::NoSuchMessage { index: 3, count: 3 });
}

/// Without MSH-10 the Bundle has no identifier to be referred to by: the
/// conversion's Provenance, which targets the Bundle, targets the
/// MessageHeader instead (as the guide's MSH Provenance does), with a
/// note, rather than being written without its required target.
#[test]
fn a_message_without_a_control_id_keeps_a_valid_provenance() {
    for msh10 in ["", "\"\""] {
        let msg = format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20261003080000+0200||ADT^A01^ADT_A01|{msh10}|P|2.5.1\rEVN|A01|20261003080000+0200\rPID|1||X1^^^RGH^MR||Rossi^Anna\rPV1|1|I\r");
        for bundle_type in [BundleType::Message, BundleType::Collection, BundleType::Transaction] {
            let what = format!("MSH-10 {msh10:?}, {bundle_type:?}");
            let r = convert(&msg, &ConvertOptions { bundle_type, ..opts() }).unwrap();
            let errors: Vec<_> = validate_bundle(&r.bundle_json).into_iter().filter(|i| i.severity == "error").collect();
            assert!(errors.is_empty(), "{what}: {errors:?}");
            let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
            assert!(unresolved_references(&b).is_empty(), "{what}");
            assert!(b.get("identifier").is_none(), "{what}");
            let provenance = resources(&b, "Provenance");
            assert!(provenance.iter().all(|p| p["target"].as_array().is_some_and(|t| !t.is_empty())), "{what}: {provenance:?}");
            let conversion = provenance.iter().find(|p| p["activity"]["coding"][0]["code"] == "v2-fhir-transformation").unwrap_or_else(|| panic!("{what}: no conversion Provenance"));
            let targets: Vec<&str> = conversion["target"].as_array().unwrap().iter().map(|t| by_url(&b, t["reference"].as_str().unwrap())["resourceType"].as_str().unwrap()).collect();
            assert_eq!(targets, ["MessageHeader"], "{what}");
            // The source Provenance keeps its MessageHeader target, once.
            assert!(provenance.iter().all(|p| p["target"].as_array().unwrap().len() == 1), "{what}: {provenance:?}");
            assert!(r.notes.iter().any(|n| n.code == "bundle_unnamed" && n.location.as_ref().is_some_and(|l| l.label() == "MSH-10")), "{what}: {:?}", r.notes);
        }
    }
    // With MSH-10, the Bundle is referred to by its identifier, no note.
    let r = convert("MSH|^~\\&|HIS|RGH|LIS|LAB|20261003080000+0200||ADT^A01^ADT_A01|C1|P|2.5.1\rEVN|A01\rPID|1||X1\rPV1|1|I\r", &opts()).unwrap();
    assert!(r.bundle_json.contains("\"type\": \"Bundle\""));
    assert!(!r.notes.iter().any(|n| n.code == "bundle_unnamed"));
}

fn r4_errors(json: &str) -> Vec<String> {
    validate_bundle(json).into_iter().filter(|i| i.severity == "error").map(|i| format!("{}: {}", i.path, i.message)).collect()
}

/// `messages` gives each message as `convert` reads it for its index: the
/// same Bundle alone as in its text, the original message included, with
/// CR, LF or CR LF line endings.
#[test]
fn each_message_converts_alone_as_in_its_text() {
    let a = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||ADT^A01^ADT_A01|R1|P|2.5.1\rEVN|A01|20260915090000+0200\rPID|1||MRN1||Bianchi^Laura\rPV1|1|I\r";
    let b = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||ADT^A08^ADT_A01|R2|P|2.5.1\rEVN|A08\rPID|1||MRN2||Rossi^Mario\rPV1|1|O\r";
    let o = ConvertOptions { embed_source: true, ..opts() };
    for ending in ["\r", "\n", "\r\n"] {
        let text = format!("FHS|^~\\&\r{a}{b}FTS|1\r").replace('\r', ending);
        let texts = messages(&text);
        assert_eq!(texts.len(), 2, "{ending:?}");
        assert!(texts[0].starts_with("MSH") && texts[0].ends_with(ending), "{:?}", texts[0]);
        for (i, own) in texts.iter().enumerate() {
            let whole = convert(&text, &ConvertOptions { message_index: i, ..o.clone() }).unwrap();
            let alone = convert(own, &o).unwrap();
            assert_eq!(whole.bundle_json, alone.bundle_json, "message {i}, {ending:?}");
        }
    }
    assert!(messages("not a message").is_empty());
}

/// Each event is listed once, under the map that converts it: ADT^A11 has
/// a map of its own, whatever table 0354 groups it with.
#[test]
fn every_event_is_listed_once_under_the_map_that_converts_it() {
    let list = supported();
    let mut seen = std::collections::HashMap::new();
    for s in &list {
        for e in &s.events {
            assert!(seen.insert(e.clone(), s.structure.clone()).is_none(), "{e} listed twice");
        }
    }
    assert_eq!(seen["ADT^A11"], "ADT_A11");
    assert_eq!(seen["ADT^A03"], "ADT_A01");
    for (event, structure) in &seen {
        let msg = format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||{event}|R1|P|2.5.1\rEVN|{}\rPID|1||MRN1||Bianchi^Laura\rPV1|1|I\r", event.split('^').nth(1).unwrap());
        assert_eq!(&convert(&msg, &opts()).unwrap().map, structure, "{event}");
    }
}

/// The ADT events in scope convert through the map table 0354 (or the
/// fallback) gives them, with MSH-9.3 or without, to a valid Bundle; a
/// merge (A40) is refused.
#[test]
fn in_scope_events_find_their_map_and_merges_are_refused() {
    let cases = [
        ("A01", "ADT_A01"),
        ("A04", "ADT_A01"),
        ("A08", "ADT_A01"),
        ("A13", "ADT_A01"),
        ("A03", "ADT_A01"),
        ("A02", "ADT_A02"),
        ("A05", "ADT_A05"),
        ("A14", "ADT_A05"),
        ("A28", "ADT_A05"),
        ("A31", "ADT_A05"),
        ("A06", "ADT_A06"),
        ("A07", "ADT_A06"),
        ("A09", "ADT_A09"),
        ("A10", "ADT_A09"),
        ("A11", "ADT_A11"),
        ("A17", "ADT_A17"),
    ];
    for (event, map) in cases {
        for with_structure in [false, true] {
            let ty = if with_structure { format!("ADT^{event}^{map}") } else { format!("ADT^{event}") };
            let msg = format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||{ty}|R1|P|2.5.1\rEVN|{event}|20260915090000+0200\rPID|1||MRN1^^^RGH^MR||Bianchi^Laura||19740322|F\rPV1|1|I|CARD^204^B^RGH\r");
            let r = convert(&msg, &opts()).unwrap_or_else(|e| panic!("{ty}: {e}"));
            assert_eq!(r.map, map, "{ty}");
            assert_eq!(r4_errors(&r.bundle_json), Vec::<String>::new(), "{ty}");
        }
    }
    for ty in ["ADT^A40", "ADT^A40^ADT_A39", "ADT^A12"] {
        let msg = format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||{ty}|R1|P|2.5.1\rEVN|A40\rPID|1||MRN1\rMRG|MRN0\r");
        assert!(matches!(convert(&msg, &opts()), Err(ConvertError::Unsupported { .. })), "{ty}");
    }
}

/// The test message generator's seeded ADT and ORU messages convert
/// without a panic, to Bundles with no R4 error and every reference
/// resolved.
#[cfg(feature = "desktop")]
#[test]
fn generated_messages_convert_to_valid_bundles() {
    for kind in ["ADT^A01", "ADT^A08", "ORU^R01"] {
        let messages = crate::commands::generator::generate_test_messages(kind.into(), 200, Some(42)).unwrap();
        assert_eq!(messages.len(), 200);
        for (i, m) in messages.iter().enumerate() {
            let r = convert(&m.content, &opts()).unwrap_or_else(|e| panic!("{kind} #{i}: {e}"));
            assert_eq!(r4_errors(&r.bundle_json), Vec::<String>::new(), "{kind} #{i}");
            let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
            assert_eq!(unresolved_references(&b), Vec::<String>::new(), "{kind} #{i}");
        }
    }
}

/// An OBX value no row maps says which type it is, and OBX-2 itself, the
/// type of OBX-5, is no value of its own to report.
#[test]
fn an_obx_value_of_a_type_the_guide_does_not_map_says_its_type() {
    let (_, r) = oru("OBX|1|ID|1||POS||||||F\rOBX|2||2||105||||||F\rOBX|3|NM|3||||||||F\r");
    let obx5: Vec<(&str, &str)> = r.not_converted.iter().filter(|n| n.location.label().starts_with("OBX-5")).map(|n| (n.value.as_str(), n.detail.as_deref().unwrap_or(""))).collect();
    assert_eq!(
        obx5,
        [("POS", "the guide maps no OBX-5 of value type ID"), ("105", "OBX-2 gives no value type, and the guide maps OBX-5 by its type")]
    );
    assert!(!r.not_converted.iter().any(|n| n.location.label() == "OBX-2"), "{:?}", r.not_converted);
    // A TS (time stamp, before v2.5) is read as the date and time it holds.
    let (b, _) = oru("OBX|1|TS|1||20260916071500+0100||||||F\r");
    assert_eq!(resources(&b, "Observation")[0]["valueDateTime"], "2026-09-16T07:15:00+01:00");
}

/// ED.5 is written once, as base64, whatever ED.4 says it is in; its
/// content type comes from ED.2 and ED.3 (or RP.3 and RP.4) as a media
/// type, and data FHIR cannot read is refused with why.
#[test]
fn encapsulated_data_becomes_base64_with_its_media_type() {
    let (b, r) = oru(
        "OBX|1|ED|1||LIS^AP^PDF^Base64^JVBERi0x||||||F\rOBX|2|ED|2||^IM^JPEG^Hex^FFD8FF||||||F\rOBX|3|ED|3||^TX^^A^Hi \\T\\ bye||||||F\rOBX|4|RP|4||https://example.org/x^LIS^AP^PDF||||||F\rOBX|5|ED|5||^AP^PDF^Base64^JVB!||||||F\rOBX|6|ED|6||^AP^PDF^Base64^SGk||||||F\r",
    );
    assert_eq!(r4_errors(&serde_json::to_string(&b).unwrap()), Vec::<String>::new());
    let attachment = |i: usize| resources(&b, "Observation")[i]["extension"][0]["valueAttachment"].clone();
    assert_eq!(attachment(0), serde_json::json!({"contentType": "application/pdf", "data": "JVBERi0x"}));
    assert_eq!(attachment(1), serde_json::json!({"contentType": "image/jpeg", "data": "/9j/"}));
    assert_eq!(attachment(2), serde_json::json!({"contentType": "text/plain", "data": "SGkgJiBieWU="}));
    assert_eq!(attachment(3), serde_json::json!({"contentType": "application/pdf", "url": "https://example.org/x"}));
    // Missing padding is added; a character outside base64 refuses the data.
    assert_eq!(attachment(5)["data"], "SGk=");
    let bad = r.not_converted.iter().find(|n| n.location.label() == "OBX-5.5" && n.value == "JVB!").unwrap();
    assert_eq!(bad.reason, Reason::InvalidValue);
}

/// A Base64 payload that holds one of the message's delimiters carries it
/// escaped: with '+' as the component separator, \S\/8= is +/8=.
#[test]
fn an_escaped_delimiter_in_base64_data_is_resolved() {
    let msg = "MSH|+~\\&|LIS|LAB|EMR|HOSP|20260916093000||ORU+R01+ORU_R01|E1|P|2.5.1\rPID|1||MRN1+++HOSP+MR||Rossi+Mario\rOBR|1|O1|F1|18748-4+Imaging+LN|||20260916070000\rOBX|1|ED|18748-4+Imaging+LN||LIS+AP+PDF+Base64+\\S\\/8=||||||F\r";
    let r = convert(msg, &opts()).unwrap();
    assert_eq!(r4_errors(&r.bundle_json), Vec::<String>::new());
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    assert_eq!(resources(&b, "Observation")[0]["extension"][0]["valueAttachment"]["data"], "+/8=");
}

/// Text sent as an attachment (ED.4 = A) keeps its spaces and its line
/// breaks, escaped or not: decoding Attachment.data gives the whole text.
#[test]
fn a_text_attachment_keeps_its_spaces_and_line_breaks() {
    use base64::Engine as _;
    let (b, _) = oru("OBX|1|ED|1||^TX^^A^  report \\X0D0A\\line 2 \\X0A\\||||||F\r");
    assert_eq!(r4_errors(&serde_json::to_string(&b).unwrap()), Vec::<String>::new());
    let data = resources(&b, "Observation")[0]["extension"][0]["valueAttachment"]["data"].as_str().unwrap().to_string();
    let text = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(data).unwrap()).unwrap();
    assert_eq!(text, "  report \r\nline 2 \n");
}

/// The two payloads of a large ORU (500 KB and 260 KB of base64) are
/// written once each, unchanged.
#[test]
fn large_base64_payloads_are_written_once() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/hl7/large_oru_with_base64.hl7");
    let text = read_fixture(&path);
    let r = convert(&text, &opts()).unwrap();
    assert_eq!(r4_errors(&r.bundle_json), Vec::<String>::new());
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    let data: Vec<usize> = resources(&b, "Observation")
        .iter()
        .filter_map(|o| o["extension"][0]["valueAttachment"]["data"].as_str().map(str::len))
        .collect();
    assert_eq!(data, [500000, 266668]);
    let first = text.split(['\r', '\n']).find(|s| s.contains("|ED|")).unwrap().split('|').nth(5).unwrap().split('^').nth(4).unwrap();
    assert!(first.len() > 100_000, "{}", first.len());
    assert_eq!(r.bundle_json.matches(first).count(), 1, "one copy");
}

/// A character set the converter cannot read escapes in is said, and so
/// is a message without a version.
#[test]
fn an_unknown_character_set_and_a_missing_version_are_said() {
    let msg = |cs: &str, v: &str| format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||ADT^A01^ADT_A01|R1|P|{v}||||||{cs}\rEVN|A01|20260915090000+0200\rPID|1||MRN1||Rossi\\XE9\\^Mario\rPV1|1|I\r");
    let code = |cs: &str, v: &str| convert(&msg(cs, v), &opts()).unwrap().notes.iter().map(|n| (n.code, n.message.clone())).collect::<Vec<_>>();
    for cs in ["ISO IR87", "BOGUS"] {
        assert!(code(cs, "2.5.1").iter().any(|(c, m)| *c == "charset_unknown" && m.contains(cs)), "{cs}");
    }
    for cs in ["8859/1", "UNICODE UTF-8", ""] {
        assert!(!code(cs, "2.5.1").iter().any(|(c, _)| *c == "charset_unknown"), "{cs}");
    }
    let version = code("", "");
    let (_, text) = version.iter().find(|(c, _)| *c == "version_outside_range").unwrap();
    assert!(text.contains("declares no version (MSH-12)"), "{text}");
}

/// A cellular phone is a phone (ContactPoint.system has no mobile), and a
/// mobile one unless XTN.2 gives the use.
#[test]
fn a_cellular_phone_is_a_mobile_phone() {
    let msg = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||ADT^A01^ADT_A01|R1|P|2.5.1\rEVN|A01\rPID|1||MRN1||Bianchi^Laura||||||||^PRN^CP^^39^333^1234567~^^CP^^39^333^7654321\rPV1|1|I\r";
    let r = convert(msg, &opts()).unwrap();
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    let telecom = &resources(&b, "Patient")[0]["telecom"];
    assert_eq!((telecom[0]["system"].as_str(), telecom[0]["use"].as_str()), (Some("phone"), Some("home")));
    assert_eq!((telecom[1]["system"].as_str(), telecom[1]["use"].as_str()), (Some("phone"), Some("mobile")));
}

/// ADT^A11 cancels the admission: the Encounter's status comes from the
/// event, not from PV1-2.
#[test]
fn a_cancelled_admission_is_a_cancelled_encounter() {
    for pv1_2 in ["I", ""] {
        let msg = format!("MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||ADT^A11^ADT_A09|R11|P|2.5.1\rEVN|A11|20260915090000+0200\rPID|1||MRN1^^^RGH^MR||Bianchi^Laura\rPV1|1|{pv1_2}|CARD^204^B^RGH\r");
        let r = convert(&msg, &opts()).unwrap();
        let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
        assert_eq!(resources(&b, "Encounter")[0]["status"], "cancelled", "PV1-2 {pv1_2:?}");
        assert!(!r.notes.iter().any(|n| n.code == "required_fallback" && n.message.contains("Encounter.status")));
    }
}

/// With the episode-of-care context, the diagnoses of one message are one
/// episode's, ranked in one list, with no note about a missing link.
#[test]
fn the_diagnoses_of_a_message_are_one_episode_of_care() {
    let msg = "MSH|^~\\&|HIS|RGH|EHR|RGH|20261002101500+0200||ADT^A01^ADT_A01|R1|P|2.5.1\rEVN|A01|20261002101500+0200\rPID|1||MRN1^^^RGH^MR||Conti^Paolo\rPV1|1|I|ONC^312^A^RGH\rDG1|1||C34.1^Lung^I10||20260820|W|||||||||1\rDG1|2||J44.9^COPD^I10||20190311|F|||||||||2\r";
    for context in [Dg1Context::EpisodeOfCare, Dg1Context::Encounter] {
        let r = convert(msg, &ConvertOptions { dg1_context: context, ..opts() }).unwrap();
        let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
        assert!(!r.notes.iter().any(|n| n.code == "reference_target_missing"), "{context:?}: {:?}", r.notes);
        let holder = if context == Dg1Context::EpisodeOfCare { "EpisodeOfCare" } else { "Encounter" };
        let holders = resources(&b, holder);
        assert_eq!(holders.len(), 1, "{context:?}");
        let ranks: Vec<i64> = holders[0]["diagnosis"].as_array().unwrap().iter().filter_map(|d| d["rank"].as_i64()).collect();
        assert_eq!(ranks, [1, 2], "{context:?}");
    }
}

/// A segment sent before the segment that makes what it adds to is
/// converted at its place, into that resource: an NK1 before PID is the
/// contact of the one Patient. One that cannot start its group where it is
/// (PD1 or PV1 before an ORU's PID) is reported, and makes nothing.
#[test]
fn segments_sent_early_add_to_what_the_others_make() {
    let adt = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||ADT^A01^ADT_A01|R1|P|2.5.1\rEVN|A01|20260915090000+0200\rNK1|1|Bianchi^Marco|SPO^Spouse^HL70063\rPID|1||MRN1^^^RGH^MR||Bianchi^Laura||19740322|F\rPV1|1|I|CARD^204^B^RGH\r";
    let r = convert(adt, &opts()).unwrap();
    let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
    let patients = resources(&b, "Patient");
    assert_eq!(patients.len(), 1);
    assert_eq!(patients[0]["contact"][0]["name"]["family"], "Bianchi");
    assert_eq!(patients[0]["name"][0]["given"][0], "Laura");
    assert!(r.notes.iter().any(|n| n.code == "segment_out_of_order" && n.message.starts_with("NK1")));
    let oru = |early: &str| {
        let msg = format!(
            "MSH|^~\\&|LIS|LAB|HIS|RGH|20260915083012+0200||ORU^R01^ORU_R01|O9|P|2.5\r{early}\rPID|1||PZ445566^^^LAB^PI||Esposito^Gennaro\rOBR|1|O1|F1|2345-7^Glucose^LN|||20260916070000|||||||||||||||20260916080000|||F\rOBX|1|NM|2345-7^Glucose^LN||88|mg/dL|||||F\r"
        );
        let r = convert(&msg, &opts()).unwrap();
        let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
        assert_eq!(r4_errors(&r.bundle_json), Vec::<String>::new());
        (b, r)
    };
    for early in ["PD1|||Ospedale Molinette^^12345|D001^Rossi^Anna", "PV1|1|I|MED^12^1^LAB||||12345^Bianchi^Luca"] {
        let (b, r) = oru(early);
        assert_eq!(resources(&b, "Patient").len(), 1, "{early}");
        assert!(resources(&b, "Patient")[0].get("generalPractitioner").is_none(), "{early}");
        assert!(resources(&b, "Encounter").is_empty(), "{early}");
        assert!(!r.notes.iter().any(|n| n.code == "segment_out_of_order"), "{early}: {:?}", r.notes);
        let seg = &early[..3];
        let detail = r.not_converted.iter().find(|n| n.location.label().starts_with(seg)).and_then(|n| n.detail.clone()).unwrap();
        assert_eq!(detail, format!("{seg} is out of the segment order of the guide's ORU_R01 structure, and none of its places there is clearly its own"));
    }
}

/// An order that sends OBR before ORC keeps its results, whether or not
/// another order follows it.
#[test]
fn an_order_with_obr_before_orc_keeps_its_results() {
    let head = "MSH|^~\\&|LIS|LAB|HIS|RGH|20260916090000+0200||ORU^R01^ORU_R01|L1|P|2.5.1\rPID|1||MRN1^^^RGH^MR||Rossi^Mario\rPV1|1|O|AMB^^^RGH\r";
    let first = "OBR|1|ORD1|FIL1|58410-2^CBC^LN|||20260916070000|||||||||||||||20260916080000|||F\rORC|RE|ORD1|FIL1\rOBX|1|NM|718-7^Hb^LN||13.2|g/dL|||||F\rOBX|2|NM|777-3^PLT^LN||245|10*3/uL|||||F\r";
    let second = "ORC|RE|ORD2|FIL2\rOBR|2|ORD2|FIL2|2345-7^Glucose^LN|||20260916070000|||||||||||||||20260916080000|||F\rOBX|1|NM|2345-7^Glucose^LN||98|mg/dL|||||F\r";
    for (body, results) in [(first.to_string(), ["13.2", "245"].as_slice()), (format!("{first}{second}"), ["13.2", "245", "98"].as_slice())] {
        let r = convert(&format!("{head}{body}"), &opts()).unwrap();
        let b: serde_json::Value = serde_json::from_str(&r.bundle_json).unwrap();
        let values: Vec<String> = resources(&b, "Observation").iter().map(|o| o["valueQuantity"]["value"].to_string()).collect();
        assert_eq!(values, results, "{body}");
        assert!(!r.not_converted.iter().any(|n| n.location.label().starts_with("OBX-5")), "{:?}", r.not_converted);
    }
}

/// An ED value the guide's rows do not take says the condition that did
/// not hold, not that the guide maps no ED; ED.4 is read in the spellings
/// senders use.
#[test]
fn an_ed_value_says_why_it_is_not_converted() {
    let (b, r) = oru("OBX|1|ED|1||^AP^PDF^BASE64^SGVsbG8=||||||F\rOBX|2|ED|2||^AP^PDF^XYZ^SGVsbG8=||||||F\r");
    let attachment = &resources(&b, "Observation")[0]["extension"][0];
    assert_eq!(attachment["url"], "http://hl7.org/fhir/5.0/StructureDefinition/extension-Observation.valueAttachment");
    assert_eq!(attachment["valueAttachment"], serde_json::json!({"contentType": "application/pdf", "data": "SGVsbG8="}));
    let obx5: Vec<(Reason, String)> = r.not_converted.iter().filter(|n| n.location.label().starts_with("OBX-5")).map(|n| (n.reason, n.detail.clone().unwrap_or_default())).collect();
    assert_eq!(obx5.len(), 1, "{obx5:?}");
    assert_eq!(obx5[0].0, Reason::ConditionFalse);
    assert!(obx5[0].1.contains("OBX-5.4 IN (\"Base64\""), "{}", obx5[0].1);
}

/// Without Provenance, the fields the Provenance maps read say so; a field
/// no map reads is reported as it is with Provenance.
#[test]
fn without_provenance_only_the_fields_it_reads_say_so() {
    let msg = "MSH|^~\\&|HIS|RGH|LIS|LAB|20260915090000+0200||ADT^A01^ADT_A01|R1|P|2.5.1\rEVN|A01|20260915090000+0200|||OP1^Op\rPID|1||MRN1^^^RGH^MR||Bianchi^Laura||19740322|F\rPV1|1|I\r";
    let evn = |provenance: bool| -> Vec<(String, Reason)> {
        let r = convert(msg, &ConvertOptions { include_provenance: provenance, ..opts() }).unwrap();
        r.not_converted.iter().filter(|n| n.location.label().starts_with("EVN")).map(|n| (n.location.label(), n.reason)).collect()
    };
    let on = evn(true);
    let off = evn(false);
    assert!(on.contains(&("EVN-1".into(), Reason::FieldNotMappedByIg)), "{on:?}");
    assert!(off.contains(&("EVN-1".into(), Reason::FieldNotMappedByIg)), "{off:?}");
    assert!(off.contains(&("EVN-2".into(), Reason::NarrativePolicyOff)), "{off:?}");
}

/// AL1-3 NKA and NKDA say the patient has no known allergies: the
/// AllergyIntolerance carries the SNOMED CT statement beside the sender's
/// code. An allergen, or NKA in another coding system, does not.
#[test]
fn no_known_allergies_are_coded_as_such() {
    let codings = |al1_3: &str| -> Vec<(String, String)> {
        let b = adt(&format!("PID|1||MRN1^^^RGH^MR||Bianchi^Laura\rPV1|1|I\rAL1|1|DA|{al1_3}\r"));
        let allergy = &resources(&b, "AllergyIntolerance")[0];
        allergy["code"]["coding"].as_array().unwrap().iter().map(|c| (c["system"].as_str().unwrap_or("").to_string(), c["code"].as_str().unwrap_or("").to_string())).collect()
    };
    let sct = |code: &str| ("http://snomed.info/sct".to_string(), code.to_string());
    assert!(codings("NKA^Nessuna allergia nota").contains(&sct("716186003")));
    assert!(codings("NKA").contains(&sct("716186003")));
    assert!(codings("NKDA^No known drug allergies^L").contains(&sct("409137002")));
    assert!(!codings("PEN^Penicillin").iter().any(|(s, _)| s == "http://snomed.info/sct"));
    assert!(!codings("NKA^Something else^99XYZ").iter().any(|(s, _)| s == "http://snomed.info/sct"));
}
