//! `licenses`, run as a user runs it: the binary alone, with no file of the
//! repository beside it, prints its own licence and the notices and
//! licences of the data built into it.

use std::process::Command;

const CLI: &str = env!("CARGO_BIN_EXE_bridgelab-cli");

#[test]
fn licenses_prints_the_licence_the_notices_and_their_licence_texts() {
    let dir = std::env::temp_dir().join(format!("bl-cli-licenses-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(CLI).arg("licenses").current_dir(&dir).output().expect("the CLI runs");
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    for needle in [
        // BridgeLab's own licence.
        "==> LICENSE <==",
        "Copyright (c) 2026 TECHEMV SRL",
        // The notices: the v2-to-FHIR guide with TECHEMV SRL's changes, the
        // HL7 v2 catalogue's source with its MIT licence, the FHIR core.
        "==> THIRD-PARTY-NOTICES.md <==",
        "https://github.com/HL7/v2-to-fhir",
        "873b331b3890c8bc5d62ef9b4dabb41801aac70d",
        "Modified by TECHEMV SRL",
        "hl7-dictionary",
        "Copyright (c) 2015 Fernando Serrano",
        "hl7.fhir.r4.core",
        "registered trademarks of Health Level Seven",
        // The Apache License the notices refer to, in full.
        "==> LICENSES/Apache-2.0.txt <==",
        "Version 2.0, January 2004",
        "END OF TERMS AND CONDITIONS",
        // What only the desktop app carries is in the same notices: its
        // editor, the editor's icons and Mozilla's root certificates, each
        // with the licence text it asks for.
        "## Monaco Editor",
        "Copyright (c) 2016 - present Microsoft Corporation",
        "==> LICENSES/monaco-editor-ThirdPartyNotices.txt <==",
        "## Codicons",
        "==> LICENSES/CC-BY-4.0.txt <==",
        "Creative Commons Attribution 4.0 International Public License",
        "## Mozilla root certificates",
        "webpki-roots",
        "==> LICENSES/CDLA-Permissive-2.0.txt <==",
        "Community Data License Agreement - Permissive - Version 2.0",
    ] {
        assert!(text.contains(needle), "{needle} missing from `licenses`");
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in [
        "LICENSE",
        "THIRD-PARTY-NOTICES.md",
        "LICENSES/Apache-2.0.txt",
        "LICENSES/CC-BY-4.0.txt",
        "LICENSES/CDLA-Permissive-2.0.txt",
        "LICENSES/monaco-editor-ThirdPartyNotices.txt",
    ] {
        let on_disk = std::fs::read_to_string(root.join(file)).unwrap();
        assert!(text.contains(&on_disk), "{file} is not printed as it is");
    }
}

/// `convert --list` prints the mappings' NOTICE from the copy built into
/// the binary: it says where the licence is, not "in this directory".
#[test]
fn the_printed_notice_points_to_the_licence_the_binary_carries() {
    let out = Command::new(CLI).args(["convert", "--list"]).output().expect("the CLI runs");
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains("this directory"), "{text}");
    assert!(text.contains("`bridgelab-cli licenses` prints it"), "{text}");
    let top = Command::new(CLI).arg("--help").output().unwrap();
    let top = String::from_utf8(top.stdout).unwrap();
    assert!(top.lines().any(|l| l.trim_start().starts_with("licenses")), "{top}");
}
