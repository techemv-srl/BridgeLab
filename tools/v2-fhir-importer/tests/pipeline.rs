//! The whole import, on the guide's real CSVs.
//!
//! The CSVs are not in the repository: `scripts/fetch-v2-to-fhir.sh` puts
//! them in `.v2-to-fhir/` (or point `V2_TO_FHIR_SOURCE` elsewhere). Without
//! them these tests say so and pass, like the FHIR package tests do without
//! their download.

use std::path::{Path, PathBuf};

use v2_fhir_importer::model::{MapKind, Node, Part};
use v2_fhir_importer::{run, Options, JSON_FILE, PINNED_COMMIT, SHIPPED_MESSAGES};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn source() -> Option<PathBuf> {
    let dir = std::env::var_os("V2_TO_FHIR_SOURCE").map(PathBuf::from).unwrap_or_else(|| repo().join(".v2-to-fhir"));
    if dir.join("mappings").is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: no guide CSVs at {} (run scripts/fetch-v2-to-fhir.sh)", dir.display());
        None
    }
}

fn options(source: PathBuf) -> Options {
    Options {
        source,
        commit: PINNED_COMMIT.into(),
        overrides: repo().join("tools/v2-fhir-importer/overrides"),
        r4_core: repo().join("src-tauri/resources/fhir/hl7.fhir.r4.core-4.0.1.json.gz"),
        v2_catalogue: repo().join("src-tauri/resources/hl7"),
        messages: SHIPPED_MESSAGES.iter().map(|s| s.to_string()).collect(),
    }
}

/// Every override applies (an override that no longer matches fails the
/// run), the output is the same twice, and it is what the repository holds.
#[test]
fn the_import_is_reproducible_and_the_shipped_files_are_current() {
    let Some(src) = source() else { return };
    let first = run(&options(src.clone())).expect("the import runs and every override applies");
    let second = run(&options(src)).unwrap();
    assert_eq!(first.json, second.json, "the JSON differs between two runs");
    assert_eq!(first.report, second.report, "REPORT.md differs between two runs");

    let resources = repo().join("src-tauri/resources/v2-to-fhir");
    for (path, text) in [
        (resources.join(JSON_FILE), &first.json),
        (resources.join("NOTICE"), &first.notice),
        (repo().join("tools/v2-fhir-importer/REPORT.md"), &first.report),
    ] {
        let shipped = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(&shipped == text, "{} is out of date: run scripts/refresh-v2-to-fhir-maps.sh", path.display());
    }
}

#[test]
fn every_reference_in_the_output_resolves() {
    let Some(src) = source() else { return };
    let set = run(&options(src)).unwrap().set;
    for (kind, name, origin) in set.references() {
        let found = match kind {
            MapKind::Segment => set.segments.contains_key(name),
            MapKind::Datatype => set.datatypes.contains_key(name),
            MapKind::Vocab => set.vocab.contains_key(name),
            MapKind::Message => set.messages.contains_key(name),
        };
        assert!(found, "{origin}: no {} map {name}", kind.label());
    }
    // Every structure node is a segment with rows or a group with items.
    fn walk(nodes: &[Node]) -> usize {
        nodes
            .iter()
            .map(|n| match n {
                Node::Segment(s) => s.rows.len(),
                Node::Group(g) => walk(&g.items),
            })
            .sum()
    }
    for (name, m) in &set.messages {
        assert!(walk(&m.structure) > 5, "{name} has almost no rows");
    }
}

/// OBX-25 (the performing organisation's medical director) as corrected:
/// the role coded MDIR gets the practitioner, and nothing in the shipped
/// maps references a type R4 does not allow.
#[test]
fn obx25_names_the_medical_director_on_the_mdir_role() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let obx = &out.set.segments["OBX[Observation]"];
    let rows: Vec<_> = obx.rows.iter().filter(|r| r.src == Some(25)).collect();
    assert_eq!(rows.len(), 3, "the XCN row and the two MDIR code rows");
    for r in &rows {
        let first = &r.t.steps[0];
        let target = first.reference.as_ref().expect("performer[2] references the role");
        assert_eq!((first.e.as_str(), target.t.as_str(), target.n), ("performer", "PractitionerRole", Some(1)), "{}", r.o);
    }
    assert_eq!(rows[0].dt.as_deref(), Some("XCN[PractitionerRole]"));
    assert_eq!(rows[0].t.steps.len(), 1, "applied to the role, not to its practitioner");
    assert!(!obx.dropped.iter().any(|d| d.src == Some(25)));
    assert!(out.report.contains("0 row(s) and 0 reference assignment(s) of the shipped maps point at a resource type"));
}

/// The extensions of OBX each have their own instance, and PV1-42's
/// status is a constant on the status row.
#[test]
fn obx_extensions_have_their_own_slots_and_pv1_42_its_status() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let ext = |map: &str, field: u32| -> Vec<String> {
        out.set.segments[map]
            .rows
            .iter()
            .filter(|r| r.src == Some(field) && r.t.steps.first().is_some_and(|s| s.e == "extension"))
            .map(|r| r.t.steps[0].i.map(|i| i.to_string()).unwrap_or_default())
            .collect()
    };
    assert_eq!(ext("OBX[Observation]", 10), ["2", "2"]);
    assert_eq!(ext("OBX[Observation]", 19), ["3", "3"]);
    assert_eq!(ext("OBX[Observation]", 30), ["4", "4", "4"]);
    assert_eq!(ext("OBX[Observation-Component]", 19), ["1", "1"]);
    assert_eq!(ext("OBX[Observation-Component]", 10), ["2", "2"]);
    assert_eq!(ext("OBX[Observation-Component]", 30), ["3", "3", "3"]);
    let pv1_42: Vec<_> = out.set.segments["PV1[Encounter]"].rows.iter().filter(|r| r.src == Some(42)).collect();
    assert_eq!(pv1_42.len(), 2);
    assert_eq!((pv1_42[0].dt.as_deref(), pv1_42[0].set.is_none()), (Some("PL[Location]"), true));
    assert_eq!(pv1_42[1].t.steps.last().map(|s| s.e.as_str()), Some("status"));
    assert_eq!(pv1_42[1].set, Some(vec![Part::Lit("reserved".into())]));
    assert!(out.report.contains("Without `overrides/slots.toml`, the shipped maps have 14 collision(s)"));
}

/// OBR-17's extension has its URL, and PID-19 the SSN system NK1-37 uses.
#[test]
fn obr17_and_pid19_constants_are_corrected() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let obr17 = out.set.segments["OBR[ServiceRequest]"]
        .rows
        .iter()
        .find(|r| r.src == Some(17) && r.t.steps.last().is_some_and(|s| s.e == "url"))
        .unwrap();
    assert_eq!(
        obr17.set,
        Some(vec![Part::Lit("http://hl7.org/fhir/StructureDefinition/servicerequest-order-callback-phone-number".into())])
    );
    let pid19 = out.set.segments["PID[Patient]"]
        .rows
        .iter()
        .find(|r| r.src == Some(19) && r.t.steps.last().is_some_and(|s| s.e == "system") && r.t.steps.len() == 2)
        .unwrap();
    assert_eq!(pid19.set, Some(vec![Part::Lit("http://hl7.org/fhir/sid/us-ssn".into())]));
    assert!(out.report.contains("| (d) each code or identifier system is spelled the same everywhere | 1 |"));
}

/// Without the constant overrides, the checks stop the import.
#[test]
fn a_bad_constant_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "values.toml");
    assert!(err.contains("fail the data checks"), "{err}");
    assert!(err.contains("(b) PID[Patient]:35: \"http://hl7.org/fhir/sid/us-ssn.\": trailing punctuation"), "{err}");
    assert!(err.contains("(a) OBR[ServiceRequest]:30: requester.extension[1].url reads its value from the message"), "{err}");
}

/// Run the import with one override file left out; the error it fails with.
fn without_override_file(src: PathBuf, file: &str) -> String {
    with_overrides(src, Some(file), None)
}

/// Run the import with the overrides, less `leave_out`, plus `extra` (file
/// name, text); the error it must fail with.
fn with_overrides(src: PathBuf, leave_out: Option<&str>, extra: Option<(&str, &str)>) -> String {
    let tag = leave_out.or(extra.map(|e| e.0)).unwrap_or("all");
    let dir = std::env::temp_dir().join(format!("v2-fhir-overrides-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(repo().join("tools/v2-fhir-importer/overrides")).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().is_some_and(|n| Some(n.to_string_lossy().as_ref()) != leave_out) {
            std::fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
        }
    }
    if let Some((name, text)) = extra {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let mut opts = options(src);
    opts.overrides = dir.clone();
    let result = run(&opts);
    std::fs::remove_dir_all(&dir).unwrap();
    match result {
        Ok(_) => panic!("the import shipped data it should have refused ({tag})"),
        Err(e) => e.to_string(),
    }
}

/// An added row is checked like a row of the guide: one reading a field
/// into an Extension's url fails the import.
#[test]
fn an_added_row_that_breaks_a_check_fails_the_import() {
    let Some(src) = source() else { return };
    let bad = r#"
[[add_row]]
map = "datatype:XTN[ContactPoint]"
after_line = 12
cells = { identifier = "XTN.6", attribute = "extension[5].url", fhir_type = "uri" }
reason = "test"
"#;
    let err = with_overrides(src, None, Some(("zz-test.toml", bad)));
    assert!(err.contains("(a) XTN[ContactPoint]:12+1: extension[5].url reads its value from the message"), "{err}");
}

/// NM's units go to valueQuantity, and an NA result (not converted) has
/// none; the narrative SN fallback is gone; an email without an equipment
/// type keeps its address.
#[test]
fn obx_value_types_and_xtn_email() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let obx = &out.set.segments["OBX[Observation]"].rows;
    let units: Vec<String> = obx
        .iter()
        .filter(|r| r.src == Some(6))
        .map(|r| r.t.steps.iter().map(|s| s.e.as_str()).collect::<Vec<_>>().join("."))
        .collect();
    assert_eq!(units[0], "valueQuantity");
    assert!(!units.iter().any(|u| u.starts_with("valueSampledData")), "{units:?}");
    assert!(!obx.iter().any(|r| r.src == Some(5) && r.when.is_none()), "the narrative SN fallback still ships");
    assert!(!out.set.segments["OBX[Observation-Component]"].rows.iter().any(|r| r.src == Some(5) && r.when.is_none()));
    let xtn4 = out.set.datatypes["XTN[ContactPoint]"].rows.iter().find(|r| r.src == Some(4)).unwrap();
    assert!(matches!(xtn4.when, Some(v2_fhir_importer::model::Cond::Or(_))));
    assert!(out.report.contains("Without `overrides/choices.toml`: 38 pair(s)"));
    assert!(out.report.contains("### Systems set without their value (shipped maps)\n\n") );
}

/// RP results through RP[Attachment]; NA results are not converted, so no
/// SampledData ships.
#[test]
fn rp_attachment_and_no_sampled_data() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let rp = out.set.segments["OBX[Observation]"].rows.iter().find(|r| r.o == "OBX[Observation]:31").unwrap();
    assert_eq!(rp.dt.as_deref(), Some("RP[Attachment]"));
    assert!(!out.set.datatypes.contains_key("NA[SampledData]"));
    assert!(!out.set.fhir.order.contains_key("SampledData"));
    assert!(out.report.contains("Without `overrides/value-types.toml`: 1."));
    assert!(out.report.contains("| (e) SampledData.data is built from values joined by single spaces | 0 |"));
}

/// Without the value-type overrides, the import stops.
#[test]
fn an_obx_value_type_mismatch_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "value-types.toml");
    assert!(err.contains("OBX[Observation]:31: OBX-2 RP with ED[Attachment]"), "{err}");
}

/// Without the choice overrides, the import stops.
#[test]
fn a_choice_type_conflict_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "choices.toml");
    assert!(err.contains("two types of one choice element"), "{err}");
    assert!(err.contains("OBX[Observation]: value[x] (OBX[Observation]:10: valueCodeableConcept, OBX[Observation]:25: valueString)"), "{err}");
}

/// The rows these overrides fix or add.
#[test]
fn sn_pl_xtn_and_pv1_8_rows() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let rows = |map: &str| -> Vec<&v2_fhir_importer::model::Row> {
        out.set.segments.get(map).or_else(|| out.set.datatypes.get(map)).unwrap().rows.iter().collect()
    };
    let by_origin = |map: &str, o: &str| rows(map).into_iter().find(|r| r.o == o).unwrap_or_else(|| panic!("no row {o}"));
    // SN.1 = is no comparator; other values are checked at run time.
    let sn = by_origin("SN[Quantity]", "SN[Quantity]:6");
    assert!(sn.when.is_some());
    assert_eq!(sn.bind.as_deref(), Some("http://hl7.org/fhir/ValueSet/quantity-comparator|4.0.1"));
    // PL.10 in the slot of the location it identifies.
    assert_eq!(by_origin("PL[Location]", "PL[Location]:45").t.at.map(|i| i.to_string()).as_deref(), Some("4"));
    assert_eq!(by_origin("PL[Location]", "PL[Location]:47").t.at.map(|i| i.to_string()).as_deref(), Some("5"));
    // XTN: four rows for a number without an area code, and the
    // data-absent-reason extension on system.
    assert_eq!(rows("XTN[ContactPoint]").iter().filter(|r| r.o.starts_with("XTN[ContactPoint]:19+")).count(), 4);
    assert_eq!(by_origin("XTN[ContactPoint]", "XTN[ContactPoint]:8").set, Some(vec![Part::Lit("unknown".into())]));
    assert_eq!(
        by_origin("XTN[ContactPoint]", "XTN[ContactPoint]:8+1").set,
        Some(vec![Part::Lit("http://hl7.org/fhir/StructureDefinition/data-absent-reason".into())])
    );
    // PV1-8's participant type has its system.
    assert_eq!(
        by_origin("PV1[Encounter]", "PV1[Encounter]:19+1").set,
        Some(vec![Part::Lit("http://terminology.hl7.org/CodeSystem/v3-ParticipationType".into())])
    );
    assert!(out.report.contains("### Rows added by overrides"));
    assert!(out.report.contains("### Codes checked at run time (6)"));
}

/// Without the slot overrides, the guide's own collisions stop the import.
#[test]
fn a_slot_collision_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "slots.toml");
    assert!(err.contains("fill the same instance"), "{err}");
    assert!(err.contains("OBX[Observation]: extension[2].url"), "{err}");
}

/// A part of the scope imports on its own: the overrides for the rest are
/// not stale, and an event converted with a map that does not ship stays
/// out.
#[test]
fn an_oru_only_import_ships_oru_and_no_adt_alias() {
    let Some(src) = source() else { return };
    let mut opts = options(src);
    opts.messages = vec!["ORU_R01".into()];
    let set = run(&opts).expect("an ORU_R01-only import").set;
    assert_eq!(set.messages.keys().collect::<Vec<_>>(), ["ORU_R01"]);
    assert!(set.events.is_empty(), "{:?}", set.events);
    for (kind, name, origin) in set.references() {
        let found = match kind {
            MapKind::Segment => set.segments.contains_key(name),
            MapKind::Datatype => set.datatypes.contains_key(name),
            MapKind::Vocab => set.vocab.contains_key(name),
            MapKind::Message => set.messages.contains_key(name),
        };
        assert!(found, "{origin}: no {} map {name}", kind.label());
    }
}

/// An event mapped to a message map the guide does not have is an error.
#[test]
fn an_event_alias_to_an_unknown_map_fails_the_import() {
    let Some(src) = source() else { return };
    let alias = "[[event]]\nevent = \"ADT^A99\"\nmap = \"ADT_A99\"\nnote = \"test\"\n";
    let err = with_overrides(src, None, Some(("zz-events.toml", alias)));
    assert!(err.contains("event ADT^A99 is mapped to ADT_A99, which is no message map of the guide"), "{err}");
}

/// A translation into a required code from another value set (XTN.3 CP to
/// the ContactPoint use `mobile`, written into ContactPoint.system), and a
/// constant code written whatever its coded source holds (DG1-21), fail
/// the import; with their corrections the report lists what they resolve.
#[test]
fn foreign_translations_and_unread_codes_fail_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src.clone(), "vocab-systems.toml");
    assert!(err.contains("XTN[ContactPoint]:6: TelecommunicationEquipmentType HL70202|CP → mobile (http://hl7.org/fhir/contact-point-use)"), "{err}");
    let err = without_override_file(src.clone(), "constant-codes.toml");
    assert!(err.contains("DG1[Condition]:26: entered-in-error whatever DG1-21 (ID) holds"), "{err}");
    let out = run(&options(src)).unwrap();
    assert!(out.report.contains("Without `overrides/vocab-systems.toml`: 1 finding(s)."));
    assert!(out.report.contains("Without `overrides/constant-codes.toml`: 4 finding(s)."));
}

/// ADT_A03 converts with ADT_A01's rows in its own order, and ADT_A09
/// gets the diagnoses v2.3 to v2.6 send in it; an event order naming a
/// node the map does not have fails the import.
#[test]
fn a03_has_its_own_order_and_a09_its_diagnoses() {
    let Some(src) = source() else { return };
    let out = run(&options(src.clone())).unwrap();
    let a03 = &out.set.events["ADT^A03"];
    assert_eq!(a03.map, "ADT_A01");
    assert_eq!(a03.moves, [v2_fhir_importer::model::NodeMove { node: "OBSERVATION".into(), after: "PROCEDURE".into() }]);
    let Some(Node::Segment(dg1)) = out.set.messages["ADT_A09"].structure.last() else { panic!("ADT_A09 ends with DG1") };
    assert_eq!((dg1.seg.as_str(), dg1.opt, dg1.rep), ("DG1", true, true));
    let maps: Vec<&str> = dg1.rows.iter().map(|r| r.map.as_str()).collect();
    assert_eq!(maps, ["DG1[Condition]", "DG1[Encounter]", "DG1[EpisodeOfCare]"]);
    assert!(out.report.contains("- `ADT^A03` with `ADT_A01`, in its own segment order (OBSERVATION after PROCEDURE)"));
    let bad = "[[event]]\nevent = \"ADT^A98\"\nmap = \"ADT_A01\"\nnote = \"test\"\nmove = [{ node = \"XYZ\", after = \"PV1\" }]\n";
    let err = with_overrides(src, None, Some(("zz-order.toml", bad)));
    assert!(err.contains("event ADT^A98: the moves of ADT_A01's structure do not apply: no top-level node XYZ"), "{err}");
}

/// HD's namespace and universal ID go to two Identifiers.
#[test]
fn hd_identifier_selectors_are_on_the_identifiers() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let hd: Vec<(Option<String>, String)> = out.set.datatypes["HD[Identifier]"]
        .rows
        .iter()
        .map(|r| (r.t.at.map(|i| i.to_string()), r.t.steps.iter().map(|s| format!("{}{}", s.e, s.i.map(|i| format!("[{i}]")).unwrap_or_default())).collect::<Vec<_>>().join(".")))
        .collect();
    assert_eq!(hd, [(Some("1".into()), "value".into()), (Some("2".into()), "value".into()), (Some("2".into()), "type".into())]);
    assert!(out.report.contains("Without `overrides/single-values.toml`: 11 pair(s)"));
}

/// Without the single-value overrides, the import stops.
#[test]
fn a_single_value_collision_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "single-values.toml");
    assert!(err.contains("one single-valued element"), "{err}");
    assert!(err.contains("HD[Identifier]: value (HD[Identifier]:4: source 1, HD[Identifier]:5: source 2)"), "{err}");
}

/// An XTN with a telephone number and no equipment type gets system phone;
/// data-absent-reason is left for an XTN with no value at all.
#[test]
fn a_telephone_number_without_equipment_type_has_system_phone() {
    use v2_fhir_importer::model::{Cond, Operand, Part, SrcRef};
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let xtn = &out.set.datatypes["XTN[ContactPoint]"].rows;
    let phone = xtn.iter().find(|r| r.o == "XTN[ContactPoint]:7+1").unwrap();
    assert_eq!(phone.t.steps[0].e, "system");
    assert!(matches!(phone.set.as_deref(), Some([Part::Lit(s)]) if s == "phone"));
    for o in ["XTN[ContactPoint]:8", "XTN[ContactPoint]:8+1"] {
        let absent = xtn.iter().find(|r| r.o == o).unwrap();
        let Some(Cond::And(tests)) = &absent.when else { panic!("{o}: {:?}", absent.when) };
        for c in [1, 3, 4, 7, 12] {
            let unvalued = Cond::Not(Box::new(Cond::Valued(Operand::Ref(SrcRef { dt: Some("XTN".into()), c: Some(c), ..Default::default() }))));
            assert!(tests.contains(&unvalued), "{o}: XTN.{c}");
        }
    }
    assert!(v2_fhir_importer::lint::missing_companions(&out.set).is_empty());
    assert!(out.report.contains("### R4 invariants enforced by construction"));
    assert!(out.report.contains("- `ContactPoint.value` needs `ContactPoint.system` (cpt-2"));
    // Ten telephone rows, and the two rows putting the original message in
    // an attachment without its content type (att-1).
    assert!(out.report.contains("Without `overrides/invariants.toml`: 12 finding(s)."));
    assert!(out.report.contains("- `Attachment.data` needs `Attachment.contentType` (att-1"));
    assert!(out.report.contains("- `MSH[Provenance-Source]:5`: Attachment.data without Attachment.contentType (att-1)"));
    let source = &out.set.segments["MSH[Provenance-Source]"];
    let content_type = source.rows.iter().find(|r| r.o == "MSH[Provenance-Source]:5+1").unwrap();
    assert_eq!(content_type.t.steps.last().unwrap().e, "contentType");
    assert!(matches!(content_type.set.as_deref(), Some([Part::Lit(s)]) if s == "x-application/hl7-v2+er7; charset=utf-8"));
}

/// Without the invariant overrides, the import stops.
#[test]
fn a_value_without_its_system_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "invariants.toml");
    assert!(err.contains("without the one R4 requires with it"), "{err}");
    assert!(err.contains("XTN[ContactPoint]:4: ContactPoint.value without ContactPoint.system (cpt-2"), "{err}");
    assert!(err.contains("XTN[ContactPoint]:19+4: ContactPoint.value"), "{err}");
}

/// OBX-29's category coding has table 0936's system, not OBX-29 again.
#[test]
fn obx29_category_has_the_observation_type_system() {
    use v2_fhir_importer::model::Part;
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    for (map, o) in [("OBX[Observation]", "OBX[Observation]:76"), ("OBX[Observation-Component]", "OBX[Observation-Component]:78")] {
        let row = out.set.segments[map].rows.iter().find(|r| r.o == o).unwrap();
        assert!(matches!(row.set.as_deref(), Some([Part::Lit(s)]) if s == "http://terminology.hl7.org/CodeSystem/v2-0936"), "{o}");
    }
    assert!(v2_fhir_importer::lint::system_copies(&out.set).is_empty());
    assert!(out.report.contains("Without `overrides/systems.toml`: 2 finding(s)."));
}

/// Without the system overrides, the import stops.
#[test]
fn a_system_copied_from_its_code_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "systems.toml");
    assert!(err.contains("write a system from the source of its code or value"), "{err}");
    assert!(err.contains("OBX[Observation]:76: category[1].coding.system from OBX-29, which OBX[Observation]:75 writes to the code"), "{err}");
    assert!(err.contains("OBX[Observation-Component]:78: category[1].coding.system from OBX-29"), "{err}");
}

/// An NA result is not converted, and the reason ships with the dropped
/// row, with the condition it was written for; the other elements the
/// shipped rows create get what R4 requires in them.
#[test]
fn na_results_are_not_converted_and_required_children_are_written() {
    use v2_fhir_importer::model::{Cond, DropReason, Operand, SrcRef};
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let obx = &out.set.segments["OBX[Observation]"];
    assert!(!obx.rows.iter().any(|r| r.o == "OBX[Observation]:26"));
    let na = obx.dropped.iter().find(|d| d.o == "OBX[Observation]:26").unwrap();
    assert_eq!((na.src, na.why), (Some(5), DropReason::Override));
    assert_eq!(na.detail.as_deref(), Some("NA: SampledData needs period and dimensions, which HL7 v2 NA does not carry"));
    let obx2 = Operand::Ref(SrcRef { seg: Some("OBX".into()), f: Some(2), ..Default::default() });
    assert_eq!(na.when, Some(Cond::Eq(obx2, Operand::Lit("NA".into()))));
    assert!(v2_fhir_importer::lint::missing_required(&out.set, &v2()).is_empty());
    assert_eq!(out.set.fhir.required["Observation.component"], ["code"]);
    assert_eq!(out.set.fhir.required["Extension"], ["url"]);
    // ORC-1's businessEvent: the url on the extension its value is in.
    let orc = &out.set.segments["ORC[ServiceRequest]"].rows;
    let url = orc.iter().find(|r| r.o == "ORC[ServiceRequest]:6").unwrap();
    assert_eq!(url.t.steps[0].i.map(|i| i.to_string()).as_deref(), Some("1"));
    assert!(out.report.contains("Without `overrides/required.toml`: 21 finding(s)."));
}

/// Without the required-element overrides, the import stops.
#[test]
fn an_element_without_a_required_child_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "required.toml");
    assert!(err.contains("create an element without a child R4 requires in it"), "{err}");
    assert!(err.contains("OBX[Observation]:26: valueSampledData (SampledData) without period"), "{err}");
    assert!(err.contains("PV1[Encounter]:8: location[1] (Encounter.location) without location"), "{err}");
}

/// The third Identifier of a CWE takes its system from CWE.12.
#[test]
fn cwe_second_alternate_system_is_its_name() {
    let Some(src) = source() else { return };
    let out = run(&options(src)).unwrap();
    let row = out.set.datatypes["CWE[Identifier]"].rows.iter().find(|r| r.o == "CWE[Identifier]:16").unwrap();
    assert_eq!(row.src, Some(12));
    assert!(v2_fhir_importer::lint::coded_components(&out.set, &v2()).is_empty());
    assert!(out.report.contains("Without `overrides/components.toml`: 1 finding(s)."));
}

/// Without the coded-component overrides, the import stops.
#[test]
fn a_system_read_from_a_version_component_fails_the_import() {
    let Some(src) = source() else { return };
    let err = without_override_file(src, "components.toml");
    assert!(err.contains("CWE[Identifier]:16: system from CWE.13 (Second Alternate Coding System Version ID)"), "{err}");
}

fn v2() -> v2_fhir_importer::lint::V2Names {
    v2_fhir_importer::v2_names(&repo().join("src-tauri/resources/hl7")).unwrap()
}
