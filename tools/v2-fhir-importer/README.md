# v2-fhir-importer

Build-time tool that compiles the mapping tables of the HL7 *v2-to-FHIR*
implementation guide (`hl7.fhir.uv.v2mappings` 1.0.0) into the data
BridgeLab's HL7 v2 to FHIR R4 converter embeds:
`src-tauri/resources/v2-to-fhir/hl7.fhir.uv.v2mappings-1.0.0.json`, its
`NOTICE`, and [REPORT.md](REPORT.md), which lists everything the import
kept, normalised, corrected and left out.

## Why

The guide's maps are spreadsheets: conditions, FHIR paths and assignments
are free text, and the text does not always follow the guide's own rules
(column layouts vary from file to file, map names are spelled several ways,
conditions use words the documented syntax does not have, some paths are
not valid R4). Interpreting that text at run time would turn every one of
those problems into a failed conversion on a user's machine. The importer
reads it once, compiles each condition, path and assignment into a tree,
checks every path against the FHIR R4 core the app embeds, and writes down
what it could not use and why. The converter only walks the trees.

## Usage

```bash
./scripts/refresh-v2-to-fhir-maps.sh            # fetch the CSVs if needed, then import
./scripts/refresh-v2-to-fhir-maps.sh --check    # fail if the shipped files are out of date
```

or by hand:

```bash
./scripts/fetch-v2-to-fhir.sh                   # → .v2-to-fhir/ (gitignored)
cargo run --release --manifest-path tools/v2-fhir-importer/Cargo.toml -- --source .v2-to-fhir
```

The CSVs are not in the repository, like the FHIR core package: the fetch
script downloads them at the pinned commit (tag 1.0.0,
`873b331b3890c8bc5d62ef9b4dabb41801aac70d`) and checks their content
against a digest. The importer refuses a source at another commit.

`--messages ADT_A01,ORU_R01` ships another set of message structures; the
default is ADT (A01, A02, A05, A06, A09, A11, A17) and ORU_R01. Event
fallbacks ship only when the map they use ships. Every map
of the guide is compiled either way, so the report can count the whole
guide; only what the shipped messages reach is written.

## What it does

1. **Read** every CSV by column name, through aliases for the layouts the
   guide uses (`Display Sequence`, `Cardinality - Minimum`, `Computable -
   ANTLR`, a missing `Assignment` column, AL1's blank v2 header, the five
   concept map layouts). An unknown column name stops the import.
2. **Correct**: apply the overrides (below) to the rows as read.
3. **Compile**:
   - map names as written are matched to the files ignoring case, spaces
     and `/` (`CWE[Code]`, `Yes/NoIndicator`);
   - conditions: the documented syntax, plus the habits of the sheets whose
     meaning is not in doubt (`IS`, `=`, `IF PID-33 AND PID-34 VALUED`,
     `IF NOT VALUED`, unclosed parentheses, `VALUE` for `VALUED`…). Each
     liberty is recorded per condition in the report. Conditions that stay
     unreadable (`IF CX.4 IN http://…`) leave their row out;
   - paths: `[n]` instances, `[each]`, `[a-b]`, Reference targets
     (`assigner(Organization)`, `diagnosis.condition(Condition.code)`),
     the leading `[n]` of data type maps, `$value`, `$this`;
   - assignments: constants, concatenations (`"urn:oid:"+HD.2`), and the
     implementer instructions a converter can carry out (`/time of
     transformation/`, the policy URI, the original message in base64);
   - concept maps: v2 system and code to FHIR codings; rows with no v2 code
     (lists of target codes) and v2 codes with no target are left out.
4. **Check** every path against the R4 core in
   `src-tauri/resources/fhir/`: each element must exist, a choice must name
   a type R4 allows, a Reference must point at a resource type its
   `targetProfile` allows (`PractitionerRole.practitioner` takes a
   Practitioner; the References column is checked the same way), a
   repeated instance needs an element that repeats, and the value must fit
   (a text cannot go into a complex type without a data type map). Each
   step is stored with its R4 type and whether it repeats.
5. **Check** the data as a whole: rows of a map that name the same `[n]`
   instance must not give it different constants (two extension `url`s,
   two Coding `system`s) or an Extension two values, unless their
   conditions cannot both hold or they are alternatives under different
   narrative conditions. A collision in the shipped maps fails the import;
   `overrides/slots.toml` gives independent rows their own instance, and
   the import is compiled once without it so REPORT.md lists what it
   resolves. Every constant must pass four checks: (a) an Extension's
   `url` is a constant absolute URL (a slice name inside a complex
   extension) and an Extension given a value has one; (b) a `uri`, `url`
   or `canonical` is an absolute URI, not a page of the specification, and
   no `system` is a ValueSet; (c) a `code` has R4's lexical form; (d) a
   system is spelled one way everywhere. A finding fails the import;
   `overrides/values.toml` holds the corrections, and REPORT.md lists what
   they resolve the same way. Two rows writing two types of one choice
   element (`valueSampledData`, `valueQuantity`) on one instance must never
   both apply (a row without a condition applies when its source is
   valued); `overrides/choices.toml` keeps them apart, listed the same way.
   An OBX-5 row fixing OBX-2 to a v2 type must apply that type's data type
   map (`overrides/value-types.toml`). An element holding one value (a
   primitive that does not repeat, or a slot of one that does) must not
   get two different values from rows that can both apply; an instance
   number on an element that does not repeat names nothing
   (`overrides/single-values.toml`). R4 invariants between two elements of
   one type, which the validator does not evaluate, hold by construction:
   wherever a row writes `ContactPoint.value` (cpt-2) or `Quantity.code`
   (qty-3), a row writes the `system` under the same conditions, and
   wherever one writes `Attachment.data` (att-1), one writes its
   `contentType`
   (`overrides/invariants.toml`). A Coding, Identifier or Quantity
   `system` is a namespace, never read from the field or component its
   instance's `code` or `value` is read from (`overrides/systems.toml`).
   An element a row creates (a SampledData, a backbone element, an
   Extension) gets every child R4 requires in it whenever it is created
   (a field v2 requires, such as OBX-3, counts as sent), or the rows are
   dropped with a reason and condition the converter shows
   (`overrides/required.toml`; the required children of every type the
   paths reach ship in `fhir.required`). A `system` read from a CWE, CE,
   CNE or CF reads a component the v2 catalogue in
   `src-tauri/resources/hl7` names a coding system, and a `version` one
   it names a coding system version (`overrides/components.toml`).
   A fifth constant check (e) wants
   `SampledData.data` built from values joined by single spaces.
   A resource a message row makes gets every link R4 requires in it
   (`subject`, `patient`, `beneficiary`, `target`) from the row's map or
   References (`overrides/links.toml`), and a row's References write its own
   instance: a resource of the row's own type named without a number
   (`Provenance.target…` on the row making Provenance[4]) is read as the
   row's own, not as the first. A data type map making several resources
   from one value (PL's six Location levels) makes each from one component;
   another component writes there only under a condition
   (`overrides/instances.toml`). A concept map giving `true` and `false`
   translates into a boolean (`overrides/vocab-targets.toml`). A concept
   map translating into a `code` R4 binds as required gives codes of that
   value set's code system only (`overrides/vocab-systems.toml`), and a
   segment map row writing a constant code because a coded field is valued
   names the values it is for, by comparing the field's value or testing
   that it is valued (`overrides/constant-codes.toml`).
   Rows that apply a data type map and also carry a constant are listed
   too, and so are systems set because a field is valued while no row
   writes that field to the value under the same condition. A row that copies the message's value,
   through no concept map, into a `code` R4 binds as required carries that
   value set (`bind`): the converter checks the value when it converts. The checks live in `src-tauri/src/convert/v2fhir/lint.rs`,
   which the app's data tests run on the shipped file.
6. **Keep** what the shipped messages reach, with the element order and the
   required top-level elements of every type those paths touch, and write
   the JSON (one row per line), the NOTICE and the report.

Comments, the FHIRPath column (it calls a non-standard `element()` on a v2
model) and rows that cannot be executed are not shipped; dropped rows keep
their origin and reason, so the converter can say why a field was not
converted. Narrative-only conditions ship with their text and need an
explicit converter policy to apply.

## Overrides

`overrides/*.toml` hold BridgeLab's corrections; the guide's data is never
edited. Every entry gives its reason, and every entry must match exactly
the rows it was written for (an added row, the line it follows) (one unless `expect` says otherwise): if the
guide changes under it, the import fails instead of correcting something
else or nothing.

```toml
[[patch]]                      # change cells of a row
map = "segment:OBX[Observation]"
match = { identifier = "OBX-5", attribute = "valueSampedData" }
set = { attribute = "valueSampledData" }
reason = "Typo: R4 has no valueSampedData."

[[drop]]                       # leave a row out
map = "datatype:XAD[Address]"
match = { identifier = "XAD.7", attribute = "extension[2].valueCodeableConcept.coding.system" }
reason = "…"

[[host]]                       # the FHIR type a map is written for
map = "datatype:EI[Device-udiCarrier]"
host = "Device.udiCarrier"
reason = "…"

[[add_row]]                    # a row the guide lacks (segment, data type and message maps)
map = "datatype:XTN[ContactPoint]"
after_line = 19                # placed after this row; its origin is XTN[ContactPoint]:19+1
cells = { identifier = "XTN.7", condition = "IF …", attribute = "value", fhir_type = "string" }
reason = "…"

[[vocab_add]]                  # translations a concept map lacks
map = "ObservationResultStatusCodesInterpretation"
reason = "…"
codes = [ { system = "HL70085", v2 = "R", code = "preliminary", fhir_system = "http://hl7.org/fhir/observation-status" } ]
```

Maps are named `message:`, `segment:`, `datatype:` or `vocab:` and the
file's map name. Cells are named by logical column:

| Map | Columns |
|---|---|
| message | `sort`, `identifier`, `syntax`, `name`, `min`, `max`, `condition`, `fhirpath`, `narrative`, `target`, `segment_map`, `references`, `comments` |
| segment, datatype | `sort`, `identifier`, `name`, `v2_type`, `min`, `max`, `condition`, `fhirpath`, `narrative`, `attribute`, `extension`, `fhir_type`, `fhir_min`, `fhir_max`, `datatype_map`, `vocabulary`, `assignment`, `comments` |
| vocab | `code`, `text`, `system`, `condition`, `fhirpath`, `narrative`, `fhir_code`, `unnamed`, `display`, `fhir_system`, `comments` |

A row added to a message map needs its `identifier`, `syntax`, `target`
and `segment_map` (ADT_A09's DG1 rows, which v2.3 to v2.6 send and the
guide's v2.9 structure dropped).

`coding-systems.toml` (HL7 table 0396 names to FHIR URIs) and
`event-maps.toml` (events the guide has no map for) are BridgeLab's own
tables and ship as they are. An event entry can place top-level nodes of
the map where the event's own structure has them (`move = [{ node =
"OBSERVATION", after = "PROCEDURE" }]` for ADT_A03); the import fails if a
node named is not at the map's top level exactly once.

## Output

The format is `src-tauri/src/convert/v2fhir/model.rs`, which the importer
compiles too (`#[path]`), so the two sides cannot disagree. The importer
does not depend on the app crate: it needs only that file and the R4 core
index, which it reads directly; building the app's headless core (SQLite,
TLS, Tokio) for a build tool would cost minutes for nothing.

## Tests

```bash
cargo test --manifest-path tools/v2-fhir-importer/Cargo.toml
```

Unit tests cover the header layouts, the condition, path and assignment
compilers on the guide's own examples (broken ones included) and the
overrides (one that no longer matches fails). `tests/pipeline.rs` runs the
whole import when `.v2-to-fhir/` (or `V2_TO_FHIR_SOURCE`) holds the CSVs:
twice, to check the output is the same, and against the shipped files. In
`src-tauri`, `cargo test --lib convert` checks the shipped data on its own:
it loads, every map reference resolves, and every path is valid against
the app's R4 core.

## Licence

The guide's content is CC0-1.0 and its repository Apache-2.0; the compiled
data says where it comes from and that TECHEMV SRL modified it (`source` in
the JSON, `NOTICE` beside it). See `THIRD-PARTY-NOTICES.md` at the
repository root. This tool and the overrides are MIT, like the repository.
