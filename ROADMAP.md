# BridgeLab Roadmap

Public product roadmap for BridgeLab, the HL7 v2 / FHIR desktop workbench
by TECHEMV SRL. Dates are indicative and reordered as user feedback comes
in — the best way to influence priorities is a GitHub issue or discussion.
Pricing and plans live on the website, not here.

---

## Where BridgeLab stands today

Shipped and available:

- Modern desktop UI (Svelte 5 + Monaco) on Windows, macOS (Intel/ARM) and Linux
- Native HL7 v2 and FHIR (JSON/XML) parsing, tree view and field inspector
- 10 MB+ message handling, long fields (base64 payloads included) folded in the editor while the text stays whole
- Message list for files of several messages (interface engine logs,
  FHS/BHS batches): search, conditions on fields, columns, export; large
  logs read one message at a time
- HL7 v2 schema catalogue for ten versions, v2.1 through v2.7.1 —
  2,320 selectable message structures behind the tree, the Field
  Inspector and the XSD export
- The 394 HL7 value tables, mapped per version to every coded field
  and component: what a code means shown inline in the tree, on hover
  and in auto-completion; the Field Inspector tells HL7-defined tables
  from user-defined ones
- Validation against the HL7 standard, plugin packs for custom rules
- FHIR validation: structural checks, custom rules, and conformance against
  installed StructureDefinitions (cardinality, types, choice elements, fixed
  values, unknown elements)
- FHIRPath 2.0 evaluator — the full language, verified against the official
  HL7 test suite
- Anonymization engine (89 built-in PHI fields, extensible via plugins)
- MLLP client/listener, HTTP client, SOAP 1.1/1.2 client (Enterprise)
- FHIR Bundle visualizer
- HL7 v2 to FHIR R4 conversion with the mappings of the official HL7
  Version 2 to FHIR implementation guide (ADT and ORU^R01)
- XSD schema export for HL7 v2 message types
- Test-message generator, batch validation and batch anonymization
- Test case library, message templates, side-by-side compare
- `bridgelab-cli` — the app's own HL7 v2 and FHIR validators and HL7 v2
  to FHIR converter, headless, for CI
- 5-language UI (EN, IT, FR, ES, DE)
- Offline Ed25519 license verification, online activation codes

---

## Development roadmap

### Core polish (ongoing)

- [x] Full HL7 v2.5 message catalogue (248 messages, 149 segments, 78 composites)
- [x] Additional HL7 versions via the same importer — v2.1, v2.2, v2.3,
      v2.3.1, v2.4, v2.5.1, v2.6, v2.7 and v2.7.1 (2,320 selectable message
      structures, 1,965 distinct definitions; v2.7.1 is a technical
      correction of v2.7 and shares its definitions)
- [ ] HL7 v2.8 and later — needs a second data source; hl7-dictionary, the
      MIT-licensed source behind the versions above, stops at v2.7
- [x] Keyboard shortcut customization (rebind any command, persisted, reset
      to defaults)
- [x] Full HL7 value tables — the 394 tables of the standard, imported
      from the same MIT-licensed source as the catalogue, with each
      version's fields and components pointing at the table they draw
      from. The tree shows what a code means next to the value
      (`M — Male`), the editor explains it on hover and completes it, the
      Field Inspector lists the table and distinguishes an HL7-defined
      table (`ID`, a value outside it is non-standard) from a
      user-defined one (`IS`, suggestions). Field metadata, hover and the
      built-in validation now read the full catalogue of the declared
      version rather than a hand-written list of fifteen segments
- [x] Message interpretation panel — the open message read as
      sentences in the interface language ("Patient SMITH, JOHN, Male,
      born 1980-01-01, identifiers 123456 (Medical record number)."), one
      block per segment, every value a link that selects its field in the
      editor. MSH, EVN, PID, NK1, PV1, ORC, OBR, OBX, AL1, DG1 and NTE
      have their own wording; any other segment is read field by field
      from the catalogue, codes explained from the value tables
- [x] Sample message library — thirteen complete, version-tagged examples
      (ADT A01/A04/A08/A03/A40, ORU R01 ×2, ORM O01, SIU S12, MDM T02,
      DFT P03, VXU V04, ACK) in v2.3, v2.5 and v2.5.1, reachable from the
      Welcome screen and the File menu; each one validates clean, and a
      test keeps it that way
- [x] Segment grid — every occurrence of a segment type as a read-only
      table (the forty OBX of an ORU, one row each, the populated fields as
      named columns, coded values explained), in a bottom panel with a row
      filter; a cell selects its field in the editor
- [x] Message list — a file of several messages (an interface engine's
      log, an FHS/BHS batch, an MLLP capture) gets one row per message:
      date, type, control ID, sender, patient, the log line. Search,
      conditions on any field (`PID-8 = F`, `MSH-7 <= 2026-03-02`),
      columns for any field, sorting; a message opens on its own, and the
      messages or the rows shown export to a file or to CSV. A large log
      is read one message at a time, the one the caret is in
- [ ] Theme editor — custom colour schemes beyond the built-in dark/light
- [ ] Open-source the HL7 parser core as a separate crate on crates.io
- [ ] Documentation site and short video tutorials

### FHIR

- [x] Interactive FHIR Bundle visualizer (reference navigation, graph view, inline inspector)
- [x] FHIRPath evaluator panel
- [x] FHIR resource templates (Patient, Observation, Bundle examples)
- [x] Full FHIRPath 2.0 language — complete operator set and precedence,
      three-valued logic, partial-precision dates, quantities with unit
      conversion, ~70 functions, and `resolve()` against contained and
      bundled resources. Verified against the official HL7 FHIRPath test
      suite (1,327 of 1,521 runnable cases)
- [x] `lowBoundary()` / `highBoundary()` on decimals, quantities, dates,
      dateTimes and times, computed exactly from the precision written in
      the literal or in the resource, JSON or XML (`12.500` counts three
      digits, `9.5e2` is known to the tens), and `precision()` on decimals
- [ ] Close the remaining FHIRPath gap: telling FHIR types from System
      types (`Patient.active is boolean`, but `'abc' is string` is false),
      with case-sensitive type names; the semantic checks of `is`/`as`
      against a declared context type; the cases that need the element
      definitions at evaluation time (the declared type of ordinary
      primitives such as `Patient.gender.is(id)`, rejecting unknown
      element names such as `name.given1` or `Encounter.name.given`,
      strict-mode errors such as `children().skip(1)`, and `conformsTo()`);
      quantities (a plain number added to or compared with one, as in
      `1 'mg' + 1`, the result in the more granular unit, calendar
      durations, compound UCUM units); function arguments evaluated against
      `$this`; `toDate()` on a DateTime; operands to reject, such as
      `1 & 'a'`; an empty argument, as in `skip({})` or `substring(3, {})`;
      a time literal with a timezone; expressions written to break engines
      (`repeat()` that never ends, `power()` and `lowBoundary()` with a huge
      argument); and single cases: the 32-bit range of `convertsToInteger()`,
      `\u` in `unescape('json')`, `join()` on an empty collection, and the
      types of `5.5 div 2` and `1.toDecimal()`
- [x] Custom FHIR validation rules builder — declarative packs with
      FHIRPath invariants or selector-plus-check rules, an in-app editor
      that tests a rule against the open resource before saving it, and no
      code execution
- [x] FHIR profile validation — the FHIR R4 core is built into the binary
      (offline, every tier, nothing to download) and FHIR NPM packages
      install on top of it; resources are validated against the
      StructureDefinitions: cardinality, element types, choice elements,
      fixed values and patterns, unknown elements, primitive lexical
      forms. Profiles declared in `meta.profile` are applied automatically,
      version pins honoured, and every Bundle entry and contained resource
      is validated as the resource it is, with the Bundle's own rules
      (fullUrl, identity, references that must resolve). A Rust
      implementation rather than the official HL7 validator, which is a
      Java tool and would not fit an offline desktop app
- [x] HL7 v2 → FHIR R4 conversion with the mappings of the official HL7
      Version 2 to FHIR implementation guide (1.0.0): ADT (A01, A02, A05,
      A06, A09, A11, A17 and the events that use them, A03 with the A01
      map) and ORU^R01. In the app (Pro) the Bundle opens validated, with
      a Conversion panel listing every value not converted and why;
      `bridgelab-cli convert` does the same from the command line, free
- [ ] Package dependencies — say at install time which `dependencies` of a
      package are not installed, and during validation which types no
      installed package defines; then an explicit, off-by-default fetch
      from packages.fhir.org for machines that may use the network.
      Nothing is ever downloaded silently
- [ ] Terminology validation — `required` bindings need the ValueSet
      expanded, which means shipping the terminology packages or calling
      a server; both need a decision before it is worth building
- [ ] Slicing beyond the basics, and profile-aware element documentation
      in the Field Inspector

### Integration & testing

- [x] `bridgelab-cli` — the app's own validators headless: HL7 v2 and
      FHIR (built-in R4 core plus installed packages), plugin packs, PHI
      anonymisation; JSON and JUnit output; a binary per platform with
      every release. Free, no licence read; the XSD export offers the
      Community set
- [x] Test case library (reusable HL7/FHIR scenarios)
- [x] SOAP 1.1/1.2 client with WS-Security UsernameToken and WS-Addressing (Enterprise)
- [ ] WSDL import for the SOAP client
- [x] Message generator with realistic fake data (seeded; ADT/ORU/ORM)
- [x] Batch validation with CSV report
- [x] Batch anonymization
- [x] ACK filters with counts on the listener console and the send
      history (AA / AE / AR / no ACK / failed); MLLP sends record the
      ACK code they got back
- [x] Test case pack export/import — a `.bltests.json` file to share
      scenarios by e-mail, a shared folder or Git; an import preview with
      new / unchanged / conflicting cases, a PHI check before export and,
      with Pro, masking in the exported file
- [x] Run test case packs from the CLI (`bridgelab-cli test`, JUnit output
      for CI), plus `fhirpath`, `send` (MLLP) and `xsd` commands and
      standard input for every command
- [x] `bridgelab-cli convert` — HL7 v2 to FHIR R4 Bundles, one per
      message, validated as `validate` does, with a report of what was not
      converted; free, no licence read
- [ ] Git integration (save messages to a repo, diff across commits)

### Collaboration

- [ ] Team workspaces: shared test case libraries, field-level comments, review workflows
- [ ] Visual mapping editor and round-trip testing for the HL7 v2 → FHIR
      conversion (the conversion itself is under FHIR above)
- [ ] Audit trail logging
- [ ] Anonymization rules editor — extra PHI fields can already be added
      through a declarative plugin pack; this is the in-app editor for them

### Platform

- [x] Declarative plugin packs (validation rules, PHI fields) — no code execution
- [ ] Scripted plugins (sandboxed) and a community plugin marketplace
- [ ] Optional, end-to-end encrypted cloud sync for settings and templates
- [x] Docker image of the CLI for headless/CI use —
      `ghcr.io/techemv-srl/bridgelab-cli`, published with every release
- [ ] Mirth Connect message importer
- [ ] Web-based lite version for quick checks

### Enterprise

- [ ] SAML/SSO support
- [ ] Role-based access control
- [ ] Advanced audit logging
- [ ] Priority support SLA portal

### Longer term

- [ ] AI-assisted HL7 v2 → FHIR mapping suggestions
- [ ] Natural-language queries over message sets
- [ ] Anomaly detection on message streams
- [ ] Automated interface documentation

---

## What BridgeLab is not

Some requests come up often enough to answer here. BridgeLab is a
desktop workbench for the people who build and debug interfaces; it
runs on your machine, offline, and stays that way. It is not:

- **An integration engine.** It sends, receives and validates messages
  so you can test an interface; it does not route them in production.
  Queues, retries, transformations at scale, high availability and
  24/7 monitoring are what Mirth Connect, Rhapsody or Iguana do, and
  BridgeLab is meant to sit next to one of them, not replace it. The
  Mirth importer on the list above is about bringing messages *out* of
  an engine to look at them.
- **A web platform.** There is no server-side BridgeLab that stores
  millions of messages. For volume, the CLI validates whole folders in
  CI, also as a Docker image; the optional cloud
  sync above is for settings and templates, encrypted end to end, and
  nothing else.
- **A DICOM viewer.** DICOM is a different standard with a different
  set of tools. BridgeLab covers HL7 v2 and FHIR, the messages that
  carry orders and results between systems.
- **A clinical application.** BridgeLab is for the people who build and debug
  interfaces, not for clinicians or patients: it shows message structure, not
  patient records.

Have a need that is not listed? Open an issue on GitHub or write to
info@techemv.it.
