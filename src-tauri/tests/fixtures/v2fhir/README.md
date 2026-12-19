# HL7 v2 to FHIR golden files

Each `<name>.hl7` here is converted by `src-tauri/src/convert/v2fhir/golden.rs`
and must give exactly `<name>.fhir.json` (the Bundle) and `<name>.report.json`
(notes and values not converted). Every Bundle must also validate with no
error against the FHIR R4 core the app embeds, with every reference resolved,
and convert to the same bytes twice. After a change to the converter or its
data, rewrite the expected files and review the diff field by field:

    BL_BLESS=1 cargo test --lib convert::v2fhir::golden

The tests convert with a fixed clock (`2026-12-17T10:00:00+01:00`), time zone
(`+01:00` for times without one) and converter version; a name containing
`service_request`, `dg1_encounter`, `dg1_episode_of_care`, `collection`,
`transaction` or `embed_source` turns the matching option on.

## Sources

- `guide_adt_a01_v2.5.1.hl7` and `guide_oru_r01_v2.5.1.hl7` are the ADT_A01
  and ORU_R01 test messages of the HL7 v2-to-FHIR implementation guide
  (`input/pagecontent/test_conversions.md` of
  https://github.com/HL7/v2-to-fhir at the pinned commit 873b331, content
  CC0-1.0), copied unchanged but for segment separators. The guide gives no
  expected Bundle for them; the ones here are BridgeLab's output.
- `sample_*.hl7` are BridgeLab's own sample messages
  (`src-tauri/resources/samples/`).
- `adt_a01_latin1_v2.5.hl7` is `tests/fixtures/hl7/adt_a01_latin1.hl7`
  (ISO-8859-1, declared in MSH-18).
- `oru_r01_with_base64_v2.5.hl7` is `tests/fixtures/hl7/oru_r01_with_base64.hl7`.
  Its ED payload is not valid base64 (529 characters of data): the expected
  report says so. `oru_r01_ed_rp_v2.5.1.hl7` carries valid ED data in each
  encoding (Base64, Hex, A) and an RP reference.
- The others are written for these tests: every ADT structure the converter
  ships (A01, A02, A05, A06, A09, A11, A17, and A03, A04, A08 through table
  0354 and the fallback), ORU_R01 in v2.3, v2.4, v2.5, v2.5.1 and v2.7, with
  repeating order, observation and note groups, Z segments and a segment out
  of order, escapes (`\T\ \S\ \F\ \X..\ \.br\` and one that cannot be
  resolved), HL7 nulls, repetitions (OBX-5 with several NM, CWE and SN
  values: one component each, the same value three times included; the
  same identifier twice in PID-3; a CWE whose alternate triplet repeats its
  primary: one coding), several INSURANCE groups beside PV1-20 (one
  Coverage each), missing optional segments and missing required fields,
  segments out of the structure's order (EVN after PID, NK1 after PV1, AL1
  after DG1, PD1 last), ADT_A03 with its OBX after the procedures, ADT_A09
  with a diagnosis, ADT_A17 with a v2.7 PRT, DG1-21 action codes, and OBX
  value types the guide maps from v2.9 only (TS) or not at all (ID).
  The people and organisations in them are invented.
