//! `convert`, run as a user runs it: the Bundles are the converter's own
//! (byte for byte the expected files of its tests, with the same options),
//! one per message, written where asked, with the exit codes, the report
//! and its privacy the README describes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use bridgelab_lib::convert::v2fhir::{self, BundleType, ConvertOptions, Dg1Context, TimeZone};
use serde_json::Value;

const CLI: &str = env!("CARGO_BIN_EXE_bridgelab-cli");

/// The options the converter's expected files are written with.
const FIXED: [&str; 6] = ["--timezone", "+01:00", "--now", "2026-12-17T10:00:00+01:00", "--converter-version", "2.2.0"];
/// `FIXED` without the time zone.
const CLOCK: [&str; 4] = ["--now", "2026-12-17T10:00:00+01:00", "--converter-version", "2.2.0"];

const ADT: &str = "MSH|^~\\&|HIS|RGH|LIS|LAB|20261001090000+0200||ADT^A01^ADT_A01|B1M1|P|2.5.1\rEVN|A01|20261001090000+0200\rPID|1||X1^^^RGH^MR||Rossi^Anna||19740322|F\rPV1|1|I|CARD^204^B^RGH\r";
const ORU: &str = "MSH|^~\\&|LIS|LAB|HIS|RGH|20261001091500+0200||ORU^R01^ORU_R01|B1M2|P|2.5.1\rPID|1||X1^^^RGH^MR||Rossi^Anna\rOBR|1|O1|F1|24331-1^Lipid panel^LN|||20261001070000|||||||||||||||20261001080000|||F\rOBX|1|NM|2345-7^Glucose^LN||98|mg/dL|||||F\r";
const DFT: &str = "MSH|^~\\&|A|B|C|D|20260101||DFT^P03|1|P|2.5\rEVN|P03\r";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/tests/fixtures/v2fhir")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bl-cli-convert-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `convert` with `args`, with no plugin pack of the user's own (the
/// config folder is `dir`).
fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(CLI).arg("convert").args(args).current_dir(dir).env("XDG_CONFIG_HOME", dir).output().expect("the CLI runs")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

fn fixture(name: &str) -> String {
    fixtures().join(format!("{name}.hl7")).to_string_lossy().into_owned()
}

fn expected(name: &str) -> String {
    std::fs::read_to_string(fixtures().join(format!("{name}.fhir.json"))).unwrap()
}

/// The converter's options for `FIXED`.
fn fixed_options() -> ConvertOptions {
    ConvertOptions {
        timezone: TimeZone::Offset(60),
        now: Some("2026-12-17T10:00:00+01:00".into()),
        converter_version: Some("2.2.0".into()),
        ..Default::default()
    }
}

/// What the converter makes of message `index` of `text`.
fn engine(text: &str, index: usize, options: ConvertOptions) -> String {
    v2fhir::convert(text, &ConvertOptions { message_index: index, ..options }).unwrap().bundle_json
}

/// The same JSON on one line: the whitespace between tokens removed, the
/// rest as it is (a `Value` would sort the keys).
fn one_line(json: &str) -> String {
    let (mut out, mut in_string, mut escaped) = (String::new(), false, false);
    for c in json.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
        } else if c.is_whitespace() {
            continue;
        }
        out.push(c);
    }
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), serde_json::from_str::<Value>(json).unwrap());
    out
}

#[test]
fn an_adt_and_an_oru_give_the_converter_s_expected_bundles_byte_for_byte() {
    let d = tmp("golden");
    for name in ["guide_adt_a01_v2.5.1", "guide_oru_r01_v2.5.1"] {
        let input = fixture(name);
        let mut args = vec![input.as_str()];
        args.extend(FIXED);
        let out = run(&d, &args);
        assert_eq!(code(&out), 0, "{name}: {}", stderr(&out));
        assert_eq!(stdout(&out), expected(name), "{name} on standard output");
        let line = stderr(&out);
        let kind = if name.contains("adt") { "ADT^A01 (ADT_A01)" } else { "ORU^R01 (ORU_R01)" };
        assert!(line.contains(&format!("Converted {kind}: ")) && line.contains(" fields not converted, 0 errors"), "{line}");

        // The same bytes in a file.
        let file = d.join(format!("{name}.json"));
        args.extend(["--output", file.to_str().unwrap()]);
        let out = run(&d, &args);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(out.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), expected(name));
        assert!(stderr(&out).contains("Bundle written to: "), "{}", stderr(&out));
    }
    std::fs::remove_dir_all(&d).ok();
}

/// Every policy and Bundle type the command line offers gives the Bundle
/// the converter's tests expect with that option on.
#[test]
fn options_and_bundle_types_give_the_converter_s_bundles() {
    let d = tmp("options");
    let cases: [(&str, &[&str]); 6] = [
        ("oru_r01_service_request_v2.5.1", &["--option", "service-request=on"]),
        ("adt_a01_dg1_encounter_v2.5.1", &["--option", "dg1-context=encounter"]),
        ("adt_a01_dg1_episode_of_care_v2.5.1", &["--option", "provenance=on,dg1-context=episode-of-care"]),
        ("adt_a01_embed_source_v2.5.1", &["--option", "embed-source=on"]),
        ("oru_r01_collection_v2.4", &["--bundle-type", "collection"]),
        ("oru_r01_transaction_v2.3", &["--bundle-type", "TRANSACTION"]),
    ];
    for (name, extra) in cases {
        let input = fixture(name);
        let mut args = vec![input.as_str()];
        args.extend(FIXED);
        args.extend(extra);
        let out = run(&d, &args);
        assert_eq!(code(&out), 0, "{name}: {}", stderr(&out));
        assert_eq!(stdout(&out), expected(name), "{name} with {extra:?}");
    }
    // provenance=off, sft-is-source: as the converter makes them.
    let input = fixture("guide_adt_a01_v2.5.1");
    let text = std::fs::read_to_string(&input).unwrap();
    let mut args = vec![input.as_str()];
    args.extend(FIXED);
    args.extend(["--option", "provenance=off", "--option", "sft-is-source=on", "--compact"]);
    let out = run(&d, &args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let mine = stdout(&out);
    let theirs = engine(&text, 0, ConvertOptions { include_provenance: false, sft_is_source: true, ..fixed_options() });
    assert_eq!(mine, one_line(&theirs) + "\n");
    assert!(!mine.contains("\"Provenance\""));
    // An unknown policy, value or Bundle type is a usage error.
    for bad in [&["--option", "provenance=maybe"][..], &["--option", "colour=red"], &["--bundle-type", "batch"]] {
        let mut args = vec![input.as_str()];
        args.extend(bad);
        let out = run(&d, &args);
        assert_eq!(code(&out), 2, "{bad:?}: {}", stderr(&out));
        assert!(out.stdout.is_empty());
    }
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn the_time_zone_is_the_one_asked_for_and_ids_are_derived_unless_random() {
    let d = tmp("zone");
    // No offset in MSH-7 or anywhere else.
    let msg = d.join("m.hl7");
    std::fs::write(&msg, "MSH|^~\\&|A|B|C|D|20260301101500||ADT^A01|Z1|P|2.5\rEVN|A01|20260301101500\rPID|1||7^^^H^MR||Neri^Ada||19800101|F\rPV1|1|I\r").unwrap();
    let m = msg.to_str().unwrap();
    let text = std::fs::read_to_string(&msg).unwrap();
    for (zone, offset, minutes) in [("+05:30", "+05:30", 330), ("-0500", "-05:00", -300), ("-05:00", "-05:00", -300), ("Z", "+00:00", 0)] {
        let mut args = vec![m, "--timezone", zone];
        args.extend(CLOCK);
        let out = run(&d, &args);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let bundle = stdout(&out);
        assert!(bundle.contains(&format!("\"2026-03-01T10:15:00{offset}\"")), "{zone}: {bundle}");
        assert!(!stderr(&out).contains("local time zone"), "{}", stderr(&out));
        assert_eq!(bundle, engine(&text, 0, ConvertOptions { timezone: TimeZone::Offset(minutes), ..fixed_options() }), "{zone}");
    }
    // Without --timezone: the computer's own, and a note that says so.
    let out = run(&d, &[m]);
    assert_eq!(code(&out), 0);
    assert!(stderr(&out).contains("local time zone: pass --timezone"), "{}", stderr(&out));
    let out = run(&d, &[m, "--timezone", "Europe/Rome"]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));

    // The same message, the same ids; random ones differ each time.
    let fixed: Vec<&str> = [m].into_iter().chain(FIXED).collect();
    assert_eq!(run(&d, &fixed).stdout, run(&d, &fixed).stdout);
    let random: Vec<&str> = fixed.iter().copied().chain(["--random-ids"]).collect();
    let (a, b) = (run(&d, &random), run(&d, &random));
    assert_eq!((code(&a), code(&b)), (0, 0));
    assert_ne!(a.stdout, b.stdout);
    let v: Value = serde_json::from_slice(&a.stdout).unwrap();
    let id = v["entry"][0]["resource"]["id"].as_str().unwrap();
    assert_eq!(id.as_bytes()[14], b'4', "a version 4 UUID: {id}");
    std::fs::remove_dir_all(&d).ok();
}

/// A file of several messages: one Bundle each, message n being the n-th
/// of the app's message list (batch envelopes and log text are no part of
/// any), as the converter makes it from the whole file.
#[test]
fn several_messages_go_to_ndjson_or_to_a_folder() {
    let d = tmp("several");
    let text = format!("FHS|^~\\&|HIS\rBHS|^~\\&|HIS\r2026-10-01 09:00:00 INFO received:\r{ADT}{ORU}BTS|2\rFTS|1\r");
    std::fs::write(d.join("batch.hl7"), &text).unwrap();
    std::fs::write(d.join("single.hl7"), ADT).unwrap();
    let theirs: Vec<String> = (0..2).map(|i| engine(&text, i, fixed_options())).collect();

    // The same file twice is read once: one Bundle.
    let out = run(&d, &["single.hl7", "single.hl7", "-o", "b.json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    std::fs::remove_file(d.join("b.json")).unwrap();
    // Several Bundles are not one JSON document.
    for args in [&["batch.hl7"][..], &["batch.hl7", "--output", "b.json"], &["single.hl7", "*.hl7", "-o", "b.json"]] {
        let mut args = args.to_vec();
        args.extend(FIXED);
        let out = run(&d, &args);
        assert_eq!(code(&out), 2, "{args:?}: {}", stderr(&out));
        assert!(stderr(&out).contains("--ndjson") && stderr(&out).contains("--output-dir"), "{}", stderr(&out));
        assert!(out.stdout.is_empty() && !d.join("b.json").exists(), "{args:?}: nothing written");
    }

    // NDJSON on standard output and in a file.
    let mut args = vec!["batch.hl7", "--ndjson"];
    args.extend(FIXED);
    let out = run(&d, &args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let lines: Vec<String> = stdout(&out).lines().map(str::to_string).collect();
    assert_eq!(lines, theirs.iter().map(|b| one_line(b)).collect::<Vec<_>>());
    let err = stderr(&out);
    assert!(err.contains("batch.hl7 #1: Converted ADT^A01 (ADT_A01): ") && err.contains("batch.hl7 #2: Converted ORU^R01 (ORU_R01): "), "{err}");
    args.extend(["--output", "all.ndjson"]);
    let out = run(&d, &args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(d.join("all.ndjson")).unwrap(), lines.join("\n") + "\n");
    assert!(stderr(&out).contains("2 Bundles written to: all.ndjson"), "{}", stderr(&out));

    // A folder: <name>.fhir.json, <name>-<n>.fhir.json for a file of several.
    let mut args = vec!["batch.hl7", "single.hl7", "--output-dir", "out"];
    args.extend(FIXED);
    let out = run(&d, &args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(d.join("out/batch-1.fhir.json")).unwrap(), theirs[0]);
    assert_eq!(std::fs::read_to_string(d.join("out/batch-2.fhir.json")).unwrap(), theirs[1]);
    assert_eq!(std::fs::read_to_string(d.join("out/single.fhir.json")).unwrap(), engine(ADT, 0, fixed_options()));
    assert!(stderr(&out).contains("3 Bundles written to: out"), "{}", stderr(&out));
    // The same message alone or in a batch: the same Bundle.
    assert_eq!(theirs[0], engine(ADT, 0, fixed_options()));

    // Two inputs that would write the same file: nothing is written.
    std::fs::create_dir_all(d.join("other")).unwrap();
    std::fs::write(d.join("other/single.hl7"), ORU).unwrap();
    let out = run(&d, &["single.hl7", "other/single.hl7", "-d", "clash"]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(stderr(&out).contains("would both write"), "{}", stderr(&out));
    assert!(!d.join("clash").exists());
    std::fs::remove_dir_all(&d).ok();
}

/// A message whose header the parser refuses is still message n of the
/// file: it fails alone (exit 1), and the others are converted and keep
/// their numbers.
#[test]
fn a_message_that_cannot_be_read_fails_alone() {
    let d = tmp("bad-header");
    let text = format!("{ADT}MSH|^^\\&|A|B\rPID|2\r{ORU}");
    std::fs::write(d.join("mixed.hl7"), &text).unwrap();
    let mut args = vec!["mixed.hl7", "-d", "out"];
    args.extend(FIXED);
    let out = run(&d, &args);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("Error: mixed.hl7 #2: not converted: not an HL7 v2 message: "), "{err}");
    assert!(err.contains("mixed.hl7 #3: Converted ORU^R01"), "{err}");
    let names: Vec<String> = std::fs::read_dir(d.join("out")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert_eq!(std::fs::read_to_string(d.join("out/mixed-3.fhir.json")).unwrap(), engine(&text, 2, fixed_options()));
    std::fs::remove_dir_all(&d).ok();
}

/// `MSH` alone on its line is a header that cannot be read too: the
/// segments after it, another patient's, are that message's, which fails
/// alone. They were taken for segments of the message before, converted
/// into its Bundle, and the run exited 0.
#[test]
fn a_bare_msh_line_is_a_message_that_cannot_be_read() {
    let d = tmp("bare-msh");
    std::fs::write(d.join("bare.hl7"), format!("{ADT}MSH\rPID|1||2^^^H^MR||Bianchi\r")).unwrap();
    let mut args = vec!["bare.hl7", "--ndjson"];
    args.extend(FIXED);
    let out = run(&d, &args);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("bare.hl7 #1: Converted ADT^A01"), "{err}");
    assert!(err.contains("Error: bare.hl7 #2: not converted: "), "{err}");
    assert_eq!(stdout(&out).lines().count(), 1);
    assert!(!stdout(&out).contains("Bianchi"));
    assert_eq!(stdout(&out).trim_end(), one_line(&engine(ADT, 0, fixed_options())));
    std::fs::remove_dir_all(&d).ok();
}

/// An engine log whose lines start with a time stamp in brackets (or in
/// braces, or a syslog "<134>") holds HL7 v2 messages, each converted: it
/// was refused as "a FHIR resource".
#[test]
fn a_log_whose_lines_start_with_a_bracket_converts_its_messages() {
    let d = tmp("bracket-log");
    for (name, prefix) in [("iguana.log", "[2026/10/01 09:00:00] [Lab In] Message 0-1 (inbound):"), ("brace.log", "{2026-10-01 09:00:00} Received:"), ("syslog.log", "<134>Oct  1 09:00:00 engine: received")] {
        let text = format!("{prefix}\n{}\n{}\n{prefix}\n{}\n", ADT.replace('\r', "\n"), "-".repeat(68), ORU.replace('\r', "\n"));
        std::fs::write(d.join(name), text).unwrap();
        let mut args = vec![name, "--ndjson"];
        args.extend(FIXED);
        let out = run(&d, &args);
        assert_eq!(code(&out), 0, "{name}: {}", stderr(&out));
        assert_eq!(stdout(&out).lines().count(), 2, "{name}");
        assert!(stderr(&out).contains(&format!("{name} #2: Converted ORU^R01")), "{name}: {}", stderr(&out));
    }
    std::fs::remove_dir_all(&d).ok();
}

/// A resource that holds a message pasted by hand into a string, its
/// backslash or its line breaks not escaped, is JSON that does not parse,
/// not a log: it is refused as a FHIR resource. Its message was converted,
/// the segments after MSH run into MSH-17 and the patient's surname came
/// out as an Organization's country, and the run exited 0.
#[test]
fn a_message_pasted_into_a_json_string_is_not_converted() {
    let d = tmp("json-string");
    let message = "MSH|^~\\&|A|B|C|D|20260302||ADT^A01|1|P|2.5";
    for (name, text) in [
        ("param.json", format!("{{\n  \"resourceType\": \"Parameters\",\n  \"parameter\": [{{\n    \"name\": \"message\",\n    \"valueString\": \"{message}\\rPID|1||123^^^H^MR||DOE^JOHN\"\n  }}]\n}}\n")),
        ("comm.json", format!("{{\n  \"resourceType\": \"Communication\",\n  \"payload\": [{{\n    \"contentString\": \"{message}\nPID|1||123^^^H^MR||ROSSI^MARIO\"\n  }}]\n}}\n")),
        ("array.json", format!("[\n  {{\"resourceType\": \"Parameters\", \"parameter\": [{{\"name\": \"m\", \"valueString\": \"{message}\\rPID|1||123^^^H^MR||DOE^JOHN\"}}]}}\n]\n")),
    ] {
        std::fs::write(d.join(name), text).unwrap();
        let mut args = vec![name, "--ndjson"];
        args.extend(FIXED);
        let out = run(&d, &args);
        assert_eq!(code(&out), 1, "{name}: {}", stderr(&out));
        assert!(stderr(&out).contains(&format!("{name}: a FHIR resource, not an HL7 v2 message")), "{name}: {}", stderr(&out));
        assert_eq!(stdout(&out), "", "{name}");
    }
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn standard_input_is_read_once() {
    let d = tmp("stdin");
    let input = fixture("guide_oru_r01_v2.5.1");
    let mut args = vec!["convert", "-"];
    args.extend(FIXED);
    let mut child = Command::new(CLI)
        .args(&args)
        .env("XDG_CONFIG_HOME", &d)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        child.stdin.take().unwrap().write_all(&std::fs::read(&input).unwrap()).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out), expected("guide_oru_r01_v2.5.1"));
    assert!(stderr(&out).starts_with("-: Converted ORU^R01"), "{}", stderr(&out));
    let out = run(&d, &["-", "-"]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    std::fs::remove_dir_all(&d).ok();
}

/// Exit 1 for what cannot be converted, each with its reason; 2 for
/// usage errors, which write nothing.
#[test]
fn exit_codes() {
    let d = tmp("codes");
    std::fs::write(d.join("dft.hl7"), DFT).unwrap();
    std::fs::write(d.join("p.json"), r#"{"resourceType": "Patient", "id": "p"}"#).unwrap();
    std::fs::write(d.join("pkg.json"), r#"{"name": "x", "version": "1.0.0"}"#).unwrap();
    std::fs::write(d.join("text.txt"), "no message here\n").unwrap();
    std::fs::write(d.join("cda.xml"), "<ClinicalDocument xmlns=\"urn:hl7-org:v3\"/>").unwrap();
    std::fs::write(d.join("adt.hl7"), ADT).unwrap();
    let dft_sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/samples/dft_p03_v2.5.hl7");
    let failures: [(&str, &str); 7] = [
        ("dft.hl7", "no map for DFT^P03 (`bridgelab-cli convert --list` names the messages they cover)"),
        (dft_sample.to_str().unwrap(), "no map for DFT^P03"),
        ("p.json", "p.json: a FHIR resource, not an HL7 v2 message: convert works on HL7 v2 (ER7) messages only"),
        ("pkg.json", "pkg.json: JSON that is not a FHIR resource, not an HL7 v2 message: convert works on HL7 v2 (ER7) messages only"),
        ("text.txt", "the text holds no MSH segment"),
        ("cda.xml", "an XML document that is not a FHIR resource"),
        ("missing.hl7", "missing.hl7: no file matches this path or pattern"),
    ];
    for (input, why) in failures {
        let out = run(&d, &[input, "--output", "out.json"]);
        assert_eq!(code(&out), 1, "{input}: {}", stderr(&out));
        assert!(stderr(&out).contains(why), "{input}: {}", stderr(&out));
        assert!(!d.join("out.json").exists(), "{input}: no Bundle, no file");
    }
    // A file that does convert next to one that does not: the Bundle is
    // written, the run fails.
    let out = run(&d, &["adt.hl7", "dft.hl7", "--ndjson"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert_eq!(stdout(&out).lines().count(), 1);

    let usage: [&[&str]; 7] = [
        &["adt.hl7", "--output", "a.json", "--output-dir", "dir"],
        &["adt.hl7", "--output", "a.json", "--report", "a.json"],
        &["adt.hl7", "--ndjson", "--output-dir", "dir"],
        &["adt.hl7", "--report-values"],
        &["adt.hl7", "--no-such-option"],
        &["--list", "adt.hl7"],
        &[],
    ];
    for args in usage {
        let out = run(&d, args);
        assert_eq!(code(&out), 2, "{args:?}: {}", stderr(&out));
        assert!(out.stdout.is_empty() && !d.join("a.json").exists() && !d.join("dir").exists(), "{args:?}");
    }
    std::fs::remove_dir_all(&d).ok();
}

/// Two of the files a run writes that are one file, however the paths are
/// spelled, are a usage error: nothing is written, and no earlier file is
/// replaced. Without the check the report took the place of the Bundle
/// just written to the same path, and the run still exited 0.
#[test]
fn outputs_that_are_one_file_are_refused_before_anything_is_written() {
    let d = tmp("same-file");
    std::fs::write(d.join("p.hl7"), ADT).unwrap();
    let abs = d.join("out/p.fhir.json");
    let abs = abs.to_str().unwrap();
    let refused = |args: &[&str], what: &str| {
        let out = run(&d, args);
        let err = stderr(&out);
        assert_eq!(code(&out), 2, "{what}: {args:?}: {err}");
        assert!(out.stdout.is_empty(), "{what}: {args:?}");
        assert!(err.contains("name the same file") || err.contains("would be written over the input"), "{what}: {err}");
        assert!(!err.contains("Converted") && !err.contains("written to"), "{what}: {err}");
        err
    };
    let cases: [(&[&str], &str); 7] = [
        (&["p.hl7", "--output-dir", "out", "--report", "out/p.fhir.json"], "the report on the Bundle"),
        (&["p.hl7", "--output-dir", "out/", "--report", "out/p.fhir.json"], "a separator after the folder"),
        (&["p.hl7", "--output-dir", "out", "--report", abs], "an absolute and a relative path"),
        (&["p.hl7", "-d", "out", "--report", "./out/../out/p.fhir.json"], "dots in the path"),
        (&["p.hl7", "-d", "./out/../out", "--report", "out/p.fhir.json"], "dots in the folder"),
        (&["p.hl7", "-o", "p.json", "--report", "./p.json"], "--output and --report spelled apart"),
        (&["p.hl7", "-d", "out", "--report", "out"], "the report on the folder"),
    ];
    for (args, what) in cases {
        let err = refused(args, what);
        assert!(!d.join("out").exists() && !d.join("p.json").exists(), "{what}: nothing written");
        if what == "the report on the Bundle" {
            assert!(err.contains("--report and the Bundle of p.hl7"), "{err}");
        }
    }

    // A folder that already holds the Bundle of an earlier run keeps it.
    let ok = run(&d, &["p.hl7", "-d", "out"]);
    assert_eq!(code(&ok), 0, "{}", stderr(&ok));
    let before = std::fs::read(d.join("out/p.fhir.json")).unwrap();
    std::fs::write(d.join("out/report.json"), "earlier report").unwrap();
    for (args, what) in cases {
        refused(args, what);
        assert_eq!(std::fs::read(d.join("out/p.fhir.json")).unwrap(), before, "{what}: the Bundle is unchanged");
        assert!(!d.join("p.json").exists(), "{what}");
    }
    // The input that a Bundle would replace: refused too, nothing read back.
    let err = refused(&["p.hl7", "out/p.fhir.json", "-d", "out", "--report", "out/report.json"], "an input");
    assert!(err.contains("the input out/p.fhir.json"), "{err}");
    assert_eq!(std::fs::read(d.join("out/p.fhir.json")).unwrap(), before);
    assert_eq!(std::fs::read_to_string(d.join("out/report.json")).unwrap(), "earlier report");

    // Through a symbolic link to the folder, or a hard link to the Bundle.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("out", d.join("link")).unwrap();
        refused(&["p.hl7", "-d", "link", "--report", "out/p.fhir.json"], "a link to the folder");
        refused(&["p.hl7", "-d", "out", "--report", "link/p.fhir.json"], "a path through the link");
        refused(&["p.hl7", "-d", "out", "--report", "link/../out/p.fhir.json"], "dots after the link");
        std::fs::hard_link(d.join("out/p.fhir.json"), d.join("hard.json")).unwrap();
        refused(&["p.hl7", "-d", "out", "--report", "hard.json"], "a hard link to the Bundle");
        std::os::unix::fs::symlink("out/p.fhir.json", d.join("soft.json")).unwrap();
        refused(&["p.hl7", "-d", "out", "--report", "soft.json"], "a link to the Bundle");
        // A link to a file not there yet: the write would create that file.
        std::os::unix::fs::symlink("p.json", d.join("ahead.json")).unwrap();
        refused(&["p.hl7", "-o", "p.json", "--report", "ahead.json"], "a link to the --output file to come");
        assert_eq!(std::fs::read(d.join("out/p.fhir.json")).unwrap(), before);
        assert_eq!(std::fs::read_to_string(d.join("out/report.json")).unwrap(), "earlier report");
        assert!(!d.join("p.json").exists());
        // A link elsewhere is another file: the run goes ahead.
        let ok = run(&d, &["p.hl7", "-d", "link", "--report", "link/report.json"]);
        assert_eq!(code(&ok), 0, "{}", stderr(&ok));
        assert_ne!(std::fs::read_to_string(d.join("out/report.json")).unwrap(), "earlier report");
    }

    // Names that differ only in case are one file where the file system
    // ignores case.
    #[cfg(any(windows, target_os = "macos"))]
    refused(&["p.hl7", "-d", "out", "--report", "OUT/P.FHIR.JSON"], "another case");

    std::fs::remove_dir_all(&d).ok();
}

/// The report holds the notes, every value not converted by its position,
/// the findings and the version of the mappings; the values themselves,
/// personal data, only with --report-values.
#[test]
fn the_report_holds_positions_and_values_only_when_asked() {
    let d = tmp("report");
    // A name in a Z segment and a birth date that does not exist: both stay
    // out of the Bundle, and the converter's detail quotes the date.
    std::fs::write(
        d.join("p.hl7"),
        "MSH|^~\\&|A|B|C|D|20260101120000+0100||ADT^A01|1|P|2.5\rEVN|A01|20260101120000+0100\rPID|1||12345^^^H^MR||Doe^Jo||19800230|M\rPV1|1|I\rZPI|1|Quentin Zabriskie\r",
    )
    .unwrap();
    let out = run(&d, &["p.hl7", "-o", "p.fhir.json", "--report", "r.json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stderr(&out).contains("Report written to: r.json"), "{}", stderr(&out));
    let text = std::fs::read_to_string(d.join("r.json")).unwrap();
    for personal in ["Zabriskie", "19800230"] {
        assert!(!text.contains(personal), "{personal} in the report: {text}");
    }
    let r: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(r["values"], false);
    assert_eq!(r["mappings"]["package"], "hl7.fhir.uv.v2mappings");
    assert_eq!(r["mappings"]["version"], "1.0.0");
    assert_eq!(r["summary"]["exit_code"], 0);
    assert_eq!(r["summary"]["converted"], 1);
    let m = &r["inputs"][0]["messages"][0];
    assert_eq!((m["index"].as_u64(), m["message_type"].as_str(), m["map"].as_str()), (Some(1), Some("ADT^A01"), Some("ADT_A01")));
    assert_eq!(m["output"], "p.fhir.json");
    assert_eq!(m["validation"]["error_count"], 0);
    let nc = m["not_converted"].as_array().unwrap();
    let zpi = nc.iter().find(|n| n["at"] == "ZPI-2").expect("ZPI-2 listed");
    assert_eq!(zpi["reason"], "segment_not_in_map");
    assert!(zpi.get("value").is_none() && zpi.get("detail").is_none(), "{zpi}");
    let dob = nc.iter().find(|n| n["at"] == "PID-7").expect("PID-7 listed");
    assert_eq!(dob["reason"], "invalid_value");
    // Delimiters are listed, marked as technical, and not counted.
    assert!(nc.iter().any(|n| n["at"] == "MSH-1" && n["technical"] == true));
    assert_eq!(r["summary"]["not_converted"].as_u64().unwrap() as usize, nc.iter().filter(|n| n["technical"] == false).count());

    let out = run(&d, &["p.hl7", "-o", "p.fhir.json", "--report", "r.json", "--report-values"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = std::fs::read_to_string(d.join("r.json")).unwrap();
    let r: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(r["values"], true);
    let nc = r["inputs"][0]["messages"][0]["not_converted"].as_array().unwrap().clone();
    assert_eq!(nc.iter().find(|n| n["at"] == "ZPI-2").unwrap()["value"], "Quentin Zabriskie");
    let dob = nc.iter().find(|n| n["at"] == "PID-7").unwrap();
    assert_eq!(dob["value"], "19800230");
    assert!(dob["detail"].as_str().unwrap().contains("19800230"), "{dob}");

    // The report and the output, written among the inputs, are not read
    // back by the next run.
    let inside = d.join("inside");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::copy(d.join("p.hl7"), inside.join("p.hl7")).unwrap();
    for round in 1..=2 {
        let out = run(&inside, &["*", "--ndjson", "-o", "all.ndjson", "--report", "r.json"]);
        assert_eq!(code(&out), 0, "round {round}: {}", stderr(&out));
        let r: Value = serde_json::from_str(&std::fs::read_to_string(inside.join("r.json")).unwrap()).unwrap();
        assert_eq!(r["summary"]["inputs"], 1, "round {round}");
        if round == 2 {
            assert!(stderr(&out).contains("is the --output file") && stderr(&out).contains("is the --report file"), "{}", stderr(&out));
        }
    }
    std::fs::remove_dir_all(&d).ok();
}

/// A Bundle with an R4 error: here a conversion time that is no instant
/// (Provenance.recorded must have a time of day).
#[test]
fn validation_errors_fail_the_run_unless_told_otherwise() {
    let d = tmp("strict");
    std::fs::write(d.join("adt.hl7"), ADT).unwrap();
    let base = ["adt.hl7", "--now", "2026-12-17", "--report", "r.json"];
    let with = |extra: &[&str]| -> Output {
        let mut args = base.to_vec();
        args.extend(extra);
        run(&d, &args)
    };
    for (extra, exit, summary) in [
        (&[][..], 1, "1 error"),
        (&["--strict"], 1, "1 error"),
        (&["--no-strict"], 0, "1 error"),
        (&["--strict=false"], 0, "1 error"),
        (&["--no-validate"], 0, "not validated"),
    ] {
        let out = with(extra);
        assert_eq!(code(&out), exit, "{extra:?}: {}", stderr(&out));
        assert!(stderr(&out).contains(&format!("fields not converted, {summary}")), "{extra:?}: {}", stderr(&out));
        assert!(!out.stdout.is_empty(), "{extra:?}: the Bundle is written all the same");
        let r: Value = serde_json::from_str(&std::fs::read_to_string(d.join("r.json")).unwrap()).unwrap();
        let validation = &r["inputs"][0]["messages"][0]["validation"];
        if extra == ["--no-validate"] {
            assert!(validation.is_null());
        } else {
            let issue = validation["issues"].as_array().unwrap().iter().find(|i| i["severity"] == "error").unwrap().clone();
            assert!(issue["location"].as_str().unwrap().ends_with("].resource.recorded"), "{issue}");
            // The message quotes the value: left out without --report-values.
            assert!(issue.get("message").is_none(), "{issue}");
        }
        assert_eq!(r["summary"]["exit_code"], exit);
    }
    let out = with(&["--report-values"]);
    let r: Value = serde_json::from_str(&std::fs::read_to_string(d.join("r.json")).unwrap()).unwrap();
    assert_eq!(code(&out), 1);
    let issues = r["inputs"][0]["messages"][0]["validation"]["issues"].as_array().unwrap().clone();
    assert!(issues.iter().any(|i| i["message"].as_str().is_some_and(|m| m.contains("'2026-12-17' is not a valid instant"))), "{issues:?}");
    std::fs::remove_dir_all(&d).ok();
}

/// A plugin pack's FHIR rule applies to the Bundles, as `validate`
/// applies it to a FHIR file.
#[cfg(target_os = "linux")]
#[test]
fn plugin_fhir_rules_check_the_bundles() {
    let d = tmp("plugins");
    let dir = d.join("BridgeLab/plugins/fhir");
    std::fs::create_dir_all(&dir).unwrap();
    let pack = serde_json::json!({"id": "site", "name": "Site rules",
        "fhir_rules": [{"rule_id": "SITE-1", "severity": "error", "resource": "Patient", "expression": "birthDate.exists().not()", "message": "no birth dates here"}]});
    std::fs::write(dir.join("site.json"), pack.to_string()).unwrap();
    std::fs::write(d.join("adt.hl7"), ADT).unwrap();
    let out = run(&d, &["adt.hl7", "--timezone", "Z"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("1 error"), "{}", stderr(&out));
    let out = run(&d, &["adt.hl7", "--timezone", "Z", "--no-plugins"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn fail_on_unmapped_counts_values_not_converted() {
    let d = tmp("unmapped");
    std::fs::write(d.join("adt.hl7"), ADT).unwrap();
    std::fs::write(d.join("z.hl7"), format!("{ADT}ZPI|1|extra\r")).unwrap();
    let r = v2fhir::convert(ADT, &fixed_options()).unwrap();
    let left = r.not_converted.iter().filter(|n| !n.technical).count();
    let out = run(&d, &["adt.hl7", "--timezone", "Z", "--fail-on-unmapped"]);
    assert_eq!(code(&out), if left == 0 { 0 } else { 1 }, "{}", stderr(&out));
    assert!(stderr(&out).contains(&format!(", {left} field")), "{}", stderr(&out));
    // A Z segment is never converted: without the option it is only counted.
    let out = run(&d, &["z.hl7", "--timezone", "Z"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let out = run(&d, &["z.hl7", "--timezone", "Z", "--fail-on-unmapped"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains(&format!(", {} fields not converted", left + 2)), "{}", stderr(&out));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn list_names_the_messages_the_version_and_the_notice() {
    let d = tmp("list");
    let out = run(&d, &["--list"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    for needle in ["hl7.fhir.uv.v2mappings 1.0.0", "ADT_A01", "ADT^A04", "ORU_R01", "ADT^A03: ", "Apache License", "CC0-1.0", "TECHEMV SRL", "registered trademarks"] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
    // ADT^A11 has a map of its own: it is not listed under ADT_A09 too.
    let a09 = text.lines().find(|l| l.trim_start().starts_with("ADT_A09")).unwrap();
    assert!(!a09.contains("ADT^A11"), "{a09}");
    let help = Command::new(CLI).args(["convert", "--help"]).output().unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("hl7.fhir.uv.v2mappings 1.0.0") && help.contains("https://github.com/HL7/v2-to-fhir") && help.contains("TECHEMV SRL"), "{help}");
    let top = Command::new(CLI).arg("--help").output().unwrap();
    let top = String::from_utf8(top.stdout).unwrap();
    assert!(top.lines().any(|l| l.trim_start().starts_with("convert") && l.contains("(free)")), "{top}");
    std::fs::remove_dir_all(&d).ok();
}

/// The CLI's message n is the converter's message n of the whole file,
/// whatever surrounds it, and in every option that keeps the message
/// itself.
#[test]
fn each_message_converts_as_the_converter_converts_its_index() {
    let d = tmp("index");
    let text = format!("\u{b}{ADT}\u{1c}\r\n2026-10-01 log line\n{}BTS|2\n", ORU.replace('\r', "\n"));
    std::fs::write(d.join("log.hl7"), &text).unwrap();
    let mut args = vec!["log.hl7", "--ndjson", "--option", "embed-source=on"];
    args.extend(FIXED);
    let out = run(&d, &args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let lines: Vec<String> = stdout(&out).lines().map(str::to_string).collect();
    let options = ConvertOptions { embed_source: true, bundle_type: BundleType::Message, dg1_context: Dg1Context::Patient, ..fixed_options() };
    let theirs: Vec<String> = (0..2).map(|i| one_line(&engine(&text, i, options.clone()))).collect();
    assert_eq!(lines, theirs);
    std::fs::remove_dir_all(&d).ok();
}
