//! Compile the HL7 v2-to-FHIR implementation guide's mapping spreadsheets
//! into the data BridgeLab's converter embeds.
//!
//! The pipeline: read every CSV by column name ([`sheet`]), apply
//! BridgeLab's corrections ([`overrides`]), compile every condition, path
//! and assignment and check every path against the R4 core the app embeds
//! ([`compile`], [`cond`], [`fpath`], [`assign`], [`r4`]), keep what the
//! shipped messages reach ([`build`]), and write the JSON ([`jsonfmt`]),
//! its NOTICE and REPORT.md ([`report`]).

/// The data model, shared with the app: the same source file, so the two
/// cannot disagree on the format.
#[path = "../../../src-tauri/src/convert/v2fhir/model.rs"]
pub mod model;

/// The data checks the app's tests run on the shipped data; the importer
/// refuses to write data that fails them.
#[path = "../../../src-tauri/src/convert/v2fhir/lint.rs"]
pub mod lint;

pub mod assign;
pub mod build;
pub mod compile;
pub mod cond;
pub mod fpath;
pub mod jsonfmt;
pub mod overrides;
pub mod r4;
pub mod report;
pub mod sheet;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::{bail, Context, Result};

use model::{MapKind, MappingSet, Source};

/// The guide's release the data is built from: tag 1.0.0 of
/// https://github.com/HL7/v2-to-fhir.
pub const PINNED_COMMIT: &str = "873b331b3890c8bc5d62ef9b4dabb41801aac70d";
pub const PACKAGE: &str = "hl7.fhir.uv.v2mappings";
pub const VERSION: &str = "1.0.0";
pub const REPOSITORY: &str = "https://github.com/HL7/v2-to-fhir";

/// The message structures that ship: ADT and ORU_R01. The importer
/// compiles all thirteen maps of the guide; these are the ones whose data
/// has been reviewed and corrected.
pub const SHIPPED_MESSAGES: &[&str] =
    &["ADT_A01", "ADT_A02", "ADT_A05", "ADT_A06", "ADT_A09", "ADT_A11", "ADT_A17", "ORU_R01"];

/// The shipped file's name, under `src-tauri/resources/v2-to-fhir/`.
pub const JSON_FILE: &str = "hl7.fhir.uv.v2mappings-1.0.0.json";

pub struct Options {
    /// The guide's repository, as fetched (it holds `mappings/`).
    pub source: PathBuf,
    /// The commit `source` was fetched at.
    pub commit: String,
    pub overrides: PathBuf,
    /// The distilled R4 core (`hl7.fhir.r4.core-4.0.1.json.gz`).
    pub r4_core: PathBuf,
    /// The app's v2 catalogue (`src-tauri/resources/hl7`, one `v2_*.json`
    /// per version): component names of the coded types.
    pub v2_catalogue: PathBuf,
    pub messages: Vec<String>,
}

pub struct Output {
    pub set: MappingSet,
    pub json: String,
    pub notice: String,
    pub report: String,
}

/// Every map in the guide's `mappings/` directory, in a stable order.
pub fn read_sheets(source: &Path) -> Result<Vec<sheet::Sheet>> {
    let mut sheets = Vec::new();
    for (dir, kind) in [
        ("messages", MapKind::Message),
        ("segments", MapKind::Segment),
        ("datatypes", MapKind::Datatype),
        ("codesystems", MapKind::Vocab),
    ] {
        let path = source.join("mappings").join(dir);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&path)
            .with_context(|| format!("reading {}", path.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "csv"))
            .collect();
        files.sort();
        for f in files {
            sheets.push(sheet::read_sheet(kind, &f)?);
        }
    }
    if sheets.is_empty() {
        bail!("no mapping CSV under {}", source.join("mappings").display());
    }
    Ok(sheets)
}

/// Every segment id the guide uses: in message structures and as the
/// subject of a segment map.
fn segment_ids(sheets: &[sheet::Sheet]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for s in sheets {
        match s.kind {
            MapKind::Segment => {
                out.insert(s.name.split('[').next().unwrap_or("").to_string());
            }
            MapKind::Message => {
                for r in &s.rows {
                    if let Some(id) = r.get(sheet::col::IDENTIFIER) {
                        let last = id.rsplit('.').next().unwrap_or("");
                        if last.len() == 3 && last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
                            out.insert(last.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub fn source_info(commit: &str) -> Source {
    Source {
        package: PACKAGE.into(),
        version: VERSION.into(),
        repository: REPOSITORY.into(),
        commit: commit.into(),
        license: "CC0-1.0 (implementation guide content); Apache-2.0 (repository)".into(),
        modified_by: "TECHEMV SRL".into(),
        modifications: "Converted from the CSV mapping tables to JSON; names, headers, conditions, paths and \
                        assignments normalised and compiled; rows that cannot be executed removed; some rows \
                        corrected or added and some translations added; BridgeLab's own tables of coding \
                        systems and of event fallbacks added. Every change is listed in \
                        tools/v2-fhir-importer/REPORT.md and tools/v2-fhir-importer/overrides/ in the BridgeLab \
                        source, https://github.com/techemv-srl/BridgeLab."
            .into(),
    }
}

/// The NOTICE: written beside the JSON, and printed by `bridgelab-cli
/// convert --list` from the copy built into the binary, so it names no
/// place relative to itself.
pub fn notice(source: &Source) -> String {
    format!(
        "HL7 v2 to FHIR R4 mappings\n\
         ==========================\n\
         \n\
         The HL7 v2 to FHIR R4 mappings built into BridgeLab and bridgelab-cli\n\
         ({file}) are derived from the HL7 Version 2 to\n\
         FHIR implementation guide ({package} {version}),\n\
         IG © 2020+ HL7 International / Orders and Observations:\n\
         \n\
         \x20 {repository}\n\
         \x20 commit {commit}\n\
         \n\
         The implementation guide's content is dedicated to the public domain\n\
         under CC0-1.0 (https://creativecommons.org/publicdomain/zero/1.0/).\n\
         The repository it comes from is licensed under the Apache License,\n\
         Version 2.0 (https://www.apache.org/licenses/LICENSE-2.0). A copy of\n\
         the licence is in LICENSES/Apache-2.0.txt, installed with the app and\n\
         in the CLI's container image; `bridgelab-cli licenses` prints it.\n\
         \n\
         Modified by {modified_by}: {modifications}\n\
         \n\
         HL7® and FHIR® are the registered trademarks of Health Level Seven\n\
         International and their use does not constitute endorsement by HL7.\n",
        file = JSON_FILE,
        package = source.package,
        version = source.version,
        repository = source.repository,
        commit = source.commit,
        modified_by = source.modified_by,
        modifications = wrap(&source.modifications, 72),
    )
}

/// Word-wrap for the NOTICE, continuing lines flush left.
fn wrap(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut line_len = "Modified by TECHEMV SRL: ".len();
    for word in text.split_whitespace() {
        if line_len + 1 + word.len() > width && line_len > 0 {
            out.push('\n');
            line_len = 0;
        } else if !out.is_empty() {
            out.push(' ');
            line_len += 1;
        }
        out.push_str(word);
        line_len += word.len();
    }
    out
}

/// The names [`lint::coded_components`] reads from the v2 catalogue: each
/// version's file in turn, oldest first, so that a type keeps the names of
/// the newest version defining it (CE, withdrawn in v2.7, those of v2.6).
pub fn v2_names(dir: &Path) -> Result<lint::V2Names> {
    #[derive(serde::Deserialize)]
    struct Part {
        position: u32,
        name: String,
        #[serde(default)]
        data_type: String,
        #[serde(default)]
        required: bool,
    }
    #[derive(serde::Deserialize)]
    struct Composite {
        code: String,
        components: Vec<Part>,
    }
    #[derive(serde::Deserialize)]
    struct Segment {
        code: String,
        fields: Vec<Part>,
    }
    #[derive(serde::Deserialize)]
    struct Version {
        segments: Vec<Segment>,
        composites: Vec<Composite>,
    }
    let mut files: Vec<(Vec<u32>, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let Some(stem) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("v")?.strip_suffix(".json")) else {
            continue;
        };
        let Ok(number) = stem.split('_').map(str::parse).collect::<Result<Vec<u32>, _>>() else { continue };
        files.push((number, path));
    }
    if files.is_empty() {
        bail!("no v2 catalogue in {}", dir.display());
    }
    files.sort();
    let mut names = lint::V2Names::default();
    for (_, path) in files {
        let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let version: Version = serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))?;
        for c in version.composites.iter().filter(|c| lint::CODED_TYPES.contains(&c.code.as_str())) {
            for p in &c.components {
                names.components.insert((c.code.clone(), p.position), p.name.clone());
            }
        }
        for s in &version.segments {
            for f in &s.fields {
                names.fields.insert((s.code.clone(), f.position), f.data_type.clone());
                // The newest version's word on it.
                if f.required {
                    names.required_fields.insert((s.code.clone(), f.position));
                } else {
                    names.required_fields.remove(&(s.code.clone(), f.position));
                }
            }
        }
    }
    Ok(names)
}

pub fn run(opts: &Options) -> Result<Output> {
    let r4 = r4::R4::load(&opts.r4_core)?;
    let v2 = v2_names(&opts.v2_catalogue)?;
    let sheets = read_sheets(&opts.source)?;
    let ov = overrides::Overrides::load(&opts.overrides)?;
    let (set, compiled, scope, applied) = build_set(opts, &r4, sheets.clone(), &ov)?;

    // An element the converter creates gets what R4 requires in it; first,
    // as rows dropped for want of it need no other correction. Corrections
    // live in required.toml.
    let missing = lint::missing_required(&set, &v2);
    if !missing.is_empty() {
        let list: Vec<String> =
            missing.iter().map(|m| format!("  {}: {} ({}) without {}", m.row, m.element, m.ty, m.child)).collect();
        bail!(
            "rows of the shipped maps create an element without a child R4 requires in it; write it or drop the rows in overrides/{}:\n{}",
            overrides::REQUIRED_FILE,
            list.join("\n")
        );
    }
    let required_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::REQUIRED_FILE)) {
        Ok((before, ..)) => lint::missing_required(&before, &v2),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::REQUIRED_FILE),
    };

    // Two rows filling one [n] instance with different things would
    // overwrite each other: never shipped. The overrides in slots.toml give
    // independent rows their own instance; compiled without them, the
    // report lists what they resolve.
    let collisions = lint::slot_collisions(&set);
    if !collisions.is_empty() {
        let list: Vec<String> = collisions
            .iter()
            .map(|c| format!("  {}: {} ({}: {}, {}: {})", c.map, c.element, c.rows[0], c.values[0], c.rows[1], c.values[1]))
            .collect();
        bail!(
            "rows of the shipped maps fill the same instance with different values; give them distinct [n] in overrides/{}:\n{}",
            overrides::SLOTS_FILE,
            list.join("\n")
        );
    }
    // Constants: extension URLs, URIs, codes, system spellings (checks a
    // to d). Corrections live in values.toml, compiled without the same way.
    let findings = lint::value_findings(&set);
    if !findings.is_empty() {
        let list: Vec<String> =
            findings.iter().map(|f| format!("  ({}) {}: {}", check_letter(f.check), f.origin, f.detail)).collect();
        bail!(
            "constants of the shipped maps fail the data checks; correct them in overrides/{}:\n{}",
            overrides::VALUES_FILE,
            list.join("\n")
        );
    }
    // Two types of one choice element on one instance (valueSampledData
    // and valueQuantity): never shipped. Corrections live in choices.toml.
    let conflicts = lint::choice_conflicts(&set);
    if !conflicts.is_empty() {
        let list: Vec<String> = conflicts
            .iter()
            .map(|c| format!("  {}: {} ({}: {}, {}: {})", c.map, c.element, c.rows[0], c.types[0], c.rows[1], c.types[1]))
            .collect();
        bail!(
            "rows of the shipped maps write two types of one choice element; separate them in overrides/{}:\n{}",
            overrides::CHOICES_FILE,
            list.join("\n")
        );
    }
    // R4 invariants between elements of one type (cpt-2, qty-3), which the
    // validator does not evaluate. Corrections live in invariants.toml.
    let missing = lint::missing_companions(&set);
    if !missing.is_empty() {
        let list: Vec<String> =
            missing.iter().map(|m| format!("  {}: {} without {} ({})", m.row, m.element, m.requires, m.invariant)).collect();
        bail!(
            "rows of the shipped maps can write an element without the one R4 requires with it; add it in overrides/{}:\n{}",
            overrides::INVARIANTS_FILE,
            list.join("\n")
        );
    }
    let invariants_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::INVARIANTS_FILE)) {
        Ok((before, ..)) => lint::missing_companions(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::INVARIANTS_FILE),
    };
    // A system or version read from a coded type's component reads the one
    // the catalogue names so. Corrections live in components.toml.
    let coded = lint::coded_components(&set, &v2);
    if !coded.is_empty() {
        let list: Vec<String> =
            coded.iter().map(|c| format!("  {}: {} from {} ({})", c.row, c.element, c.component, c.name)).collect();
        bail!(
            "rows of the shipped maps read a system or version from a component that names something else; correct them in overrides/{}:\n{}",
            overrides::COMPONENTS_FILE,
            list.join("\n")
        );
    }
    let components_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::COMPONENTS_FILE)) {
        Ok((before, ..)) => lint::coded_components(&before, &v2),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::COMPONENTS_FILE),
    };
    // A system is a namespace, not a copy of the code or value beside it.
    // Corrections live in systems.toml.
    let copies = lint::system_copies(&set);
    if !copies.is_empty() {
        let list: Vec<String> =
            copies.iter().map(|c| format!("  {}: {} from {}, which {} writes to the {}", c.row, c.element, c.source, c.sibling, c.sibling_element)).collect();
        bail!(
            "rows of the shipped maps write a system from the source of its code or value; give the system in overrides/{}:\n{}",
            overrides::SYSTEMS_FILE,
            list.join("\n")
        );
    }
    let systems_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::SYSTEMS_FILE)) {
        Ok((before, ..)) => lint::system_copies(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::SYSTEMS_FILE),
    };
    // One value per single-valued element. Corrections live in
    // single-values.toml.
    let singles = lint::single_value_collisions(&set);
    if !singles.is_empty() {
        let list: Vec<String> = singles
            .iter()
            .map(|c| format!("  {}: {} ({}: {}, {}: {})", c.map, c.element, c.rows[0], c.values[0], c.rows[1], c.values[1]))
            .collect();
        bail!(
            "rows of the shipped maps write different values into one single-valued element; separate them in overrides/{}:\n{}",
            overrides::SINGLE_VALUES_FILE,
            list.join("\n")
        );
    }
    let singles_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::SINGLE_VALUES_FILE)) {
        Ok((before, ..)) => lint::single_value_collisions(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::SINGLE_VALUES_FILE),
    };
    // An OBX-5 row fixing OBX-2 applies that type's data type map.
    // Corrections live in value-types.toml.
    let mismatches = lint::obx_value_types(&set);
    if !mismatches.is_empty() {
        let list: Vec<String> =
            mismatches.iter().map(|m| format!("  {}: OBX-2 {} with {}", m.row, m.obx2.join("|"), m.map)).collect();
        bail!(
            "OBX-5 rows apply another type's data type map than OBX-2 says; correct them in overrides/{}:\n{}",
            overrides::VALUE_TYPES_FILE,
            list.join("\n")
        );
    }
    let types_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::VALUE_TYPES_FILE)) {
        Ok((before, ..)) => lint::obx_value_types(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::VALUE_TYPES_FILE),
    };
    let choices_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::CHOICES_FILE)) {
        Ok((before, ..)) => lint::choice_conflicts(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::CHOICES_FILE),
    };
    let resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::SLOTS_FILE)) {
        Ok((before, ..)) => lint::slot_collisions(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::SLOTS_FILE),
    };
    let values_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::VALUES_FILE)) {
        Ok((before, ..)) => lint::value_findings(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::VALUES_FILE),
    };

    // A yes/no concept map writes booleans. Corrections live in
    // vocab-targets.toml.
    let misfits = lint::boolean_vocab_targets(&set);
    if !misfits.is_empty() {
        let list: Vec<String> = misfits.iter().map(|m| format!("  {}: {} (true/false) into a {}", m.row, m.vocab, m.ty)).collect();
        bail!("rows translate yes/no codes into an element that is no boolean; correct them in overrides/{}:\n{}", overrides::VOCAB_TARGETS_FILE, list.join("\n"));
    }
    let vocab_targets_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::VOCAB_TARGETS_FILE)) {
        Ok((before, ..)) => lint::boolean_vocab_targets(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::VOCAB_TARGETS_FILE),
    };
    // Each resource of a data type map making several (PL's Location
    // levels) is made by one component. Corrections live in
    // instances.toml.
    let is_resource = |t: &str| r4.is_resource(t);
    let shared = lint::shared_instances(&set, &is_resource);
    if !shared.is_empty() {
        let list: Vec<String> = shared.iter().map(|s| format!("  {}: [{}] written unconditionally from components {:?}", s.map, s.instance, s.components)).collect();
        bail!(
            "data type maps make one resource from several components; condition the rows in overrides/{}:\n{}",
            overrides::INSTANCES_FILE,
            list.join("\n")
        );
    }
    let instances_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::INSTANCES_FILE)) {
        Ok((before, ..)) => lint::shared_instances(&before, &is_resource),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::INSTANCES_FILE),
    };
    // A row's References write its own instance (the compiler reads an
    // unnumbered resource of the row's type so), and a resource a message
    // row makes gets the link R4 requires in it. Corrections live in
    // links.toml.
    let foreign = lint::foreign_instances(&set);
    if !foreign.is_empty() {
        let list: Vec<String> = foreign.iter().map(|f| format!("  {}: makes {} and writes {}", f.row, f.own, f.written)).collect();
        bail!("message rows write another instance of their own resource type in their References:\n{}", list.join("\n"));
    }
    let unlinked = lint::unlinked_resources(&set);
    if !unlinked.is_empty() {
        let list: Vec<String> = unlinked.iter().map(|u| format!("  {}: {} never gets its {}", u.row, u.resource, u.element)).collect();
        bail!(
            "message rows make a resource without the link R4 requires in it; add the reference in overrides/{}:\n{}",
            overrides::LINKS_FILE,
            list.join("\n")
        );
    }
    let links_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::LINKS_FILE)) {
        Ok((before, ..)) => lint::unlinked_resources(&before),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::LINKS_FILE),
    };
    // A translation into a code R4 binds as required is one of that value
    // set's codes. Corrections live in vocab-systems.toml.
    let binding_of = |host: &str, path: &model::Path| r4.binding_of(host, path);
    let foreign_codes = lint::vocab_systems(&set, &binding_of);
    if !foreign_codes.is_empty() {
        let list: Vec<String> = foreign_codes
            .iter()
            .map(|v| format!("  {}: {} {} → {} ({}), the element takes codes of {}", v.row, v.vocab, v.key, v.code, v.system, v.expected))
            .collect();
        bail!(
            "rows translate codes into a required code outside its value set; correct the concept map in overrides/{}:\n{}",
            overrides::VOCAB_SYSTEMS_FILE,
            list.join("\n")
        );
    }
    let vocab_systems_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::VOCAB_SYSTEMS_FILE)) {
        Ok((before, ..)) => lint::vocab_systems(&before, &binding_of),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::VOCAB_SYSTEMS_FILE),
    };
    // A constant code written because a coded field is there says which of
    // its values it is for. Corrections live in constant-codes.toml.
    let unread = lint::unread_codes(&set, &v2);
    if !unread.is_empty() {
        let list: Vec<String> = unread.iter().map(|u| format!("  {}: {} whatever {} ({}) holds", u.row, u.code, u.field, u.v2_type)).collect();
        bail!(
            "rows write a constant code whatever the coded field they read holds; condition them in overrides/{}:\n{}",
            overrides::CONSTANT_CODES_FILE,
            list.join("\n")
        );
    }
    let constant_codes_resolved = match build_set(opts, &r4, sheets.clone(), &ov.without(overrides::CONSTANT_CODES_FILE)) {
        Ok((before, ..)) => lint::unread_codes(&before, &v2),
        Err(e) => bail!("compiled without {}: {e:#}", overrides::CONSTANT_CODES_FILE),
    };

    let json = jsonfmt::to_string(&set).context("serialising the mapping set")?;
    let report = report::render(&report::Input {
        compiled: &compiled,
        scope: &scope,
        set: &set,
        applied: &applied,
        json_bytes: json.len(),
        json_path: &format!("src-tauri/resources/v2-to-fhir/{JSON_FILE}"),
        r4_package: &r4.package,
        slots_resolved: &resolved,
        choices_resolved: &choices_resolved,
        types_resolved: &types_resolved,
        singles_resolved: &singles_resolved,
        invariants_resolved: &invariants_resolved,
        orphan_systems: &lint::orphan_systems(&set),
        systems_resolved: &systems_resolved,
        required_resolved: &required_resolved,
        components_resolved: &components_resolved,
        values_resolved: &values_resolved,
        links_resolved: &links_resolved,
        instances_resolved: &instances_resolved,
        vocab_targets_resolved: &vocab_targets_resolved,
        vocab_systems_resolved: &vocab_systems_resolved,
        constant_codes_resolved: &constant_codes_resolved,
        datatype_with_constant: &lint::datatype_with_constant(&set),
        shared_slots: &lint::shared_slots(&set),
    });
    let notice = notice(&set.source);
    Ok(Output { set, json, notice, report })
}

/// The letter a check has in the report: (a) to (d).
pub fn check_letter(check: lint::ValueCheck) -> char {
    match check {
        lint::ValueCheck::ExtensionUrl => 'a',
        lint::ValueCheck::Uri => 'b',
        lint::ValueCheck::Code => 'c',
        lint::ValueCheck::SystemSpelling => 'd',
        lint::ValueCheck::SampledData => 'e',
    }
}

/// Correct, compile, and keep what the shipped messages reach.
fn build_set(
    opts: &Options,
    r4: &r4::R4,
    mut sheets: Vec<sheet::Sheet>,
    ov: &overrides::Overrides,
) -> Result<(MappingSet, compile::Compiled, build::Scope, Vec<overrides::Applied>)> {
    let (mut applied, dropped) = ov.apply(&mut sheets)?;
    applied.extend(ov.applied_hosts(&sheets)?);
    let catalogue = compile::Catalogue::new(&sheets)?;
    let hosts = ov.host_map();
    let mut compiler = compile::Compiler::new(r4, &catalogue, &dropped, &hosts, Rc::new(segment_ids(&sheets)));
    compiler.compile_all(&sheets);
    let mut compiled = compiler.out;
    applied.extend(build::add_vocab(&mut compiled, ov)?);
    let scope = build::closure(&compiled, &opts.messages)?;
    // An override corrects the reviewed scope: one for a map outside it
    // corrects nothing that ships, and is stale. Checked against the
    // shipped messages, not this run's selection, so that importing a part
    // of them (`--messages ORU_R01`) works.
    let reviewed = build::closure(&compiled, &SHIPPED_MESSAGES.iter().map(|s| s.to_string()).collect::<Vec<_>>())?;
    for name in overrides::named_maps(ov) {
        let (kind, map) = overrides::split_map(&name)?;
        if !reviewed.contains(kind, map) {
            bail!("an override names {name}, which does not ship");
        }
    }
    let set = build::assemble(&compiled, &scope, ov, r4, source_info(&opts.commit))?;
    Ok((set, compiled, scope, applied))
}
