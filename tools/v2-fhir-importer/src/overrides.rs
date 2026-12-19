//! BridgeLab's corrections to the guide, and its own tables.
//!
//! The guide's data is not edited: every correction lives in a TOML file
//! under `overrides/`, says which row it changes and why, and is applied to
//! the rows as read, before anything is compiled. A correction must match
//! exactly the rows it was written for (one, unless it says otherwise);
//! when the guide changes under it (fixed upstream, or the row moved), the
//! import fails instead of correcting something else or nothing.
//!
//! - `[[patch]]` changes cells of a row;
//! - `[[drop]]` removes a row from what ships;
//! - `[[add_row]]` adds a row the guide lacks (to a segment, data type or
//!   message map), after a given line; it is
//!   compiled and checked like any row of the guide;
//! - `[[vocab_add]]` adds translations a concept map lacks;
//! - `[[host]]` sets the FHIR type a map is written for, where its name
//!   says otherwise;
//! - `[coding_systems]` and `[[event]]` are BridgeLab's own tables (HL7
//!   table 0396 names to FHIR URIs; events the guide has no map for).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::model::{EventMap, MapKind};
use crate::sheet::{col, RawRow, Sheet};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct OverrideFile {
    #[serde(default)]
    patch: Vec<Patch>,
    #[serde(default)]
    drop: Vec<DropRow>,
    #[serde(default)]
    vocab_add: Vec<VocabAdd>,
    #[serde(default)]
    host: Vec<HostOverride>,
    #[serde(default)]
    add_row: Vec<AddRow>,
    #[serde(default)]
    coding_systems: BTreeMap<String, String>,
    #[serde(default)]
    event: Vec<Event>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    /// `segment:OBX[Observation]`.
    pub map: String,
    /// The CSV line the row starts on, to tell apart rows whose cells are
    /// otherwise the same.
    pub line: Option<u64>,
    /// Cells the row must have, by logical column name.
    #[serde(rename = "match")]
    pub matches: BTreeMap<String, String>,
    /// Cells to change; an empty string clears the cell.
    pub set: BTreeMap<String, String>,
    /// How many rows the match must find.
    #[serde(default = "one")]
    pub expect: usize,
    pub reason: String,
    /// Where it was or should be reported upstream.
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropRow {
    pub map: String,
    pub line: Option<u64>,
    #[serde(rename = "match")]
    pub matches: BTreeMap<String, String>,
    #[serde(default = "one")]
    pub expect: usize,
    pub reason: String,
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VocabAdd {
    /// Concept map name.
    pub map: String,
    pub reason: String,
    pub codes: Vec<VocabCode>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VocabCode {
    /// v2 coding system (`HL70085`) and code.
    pub system: String,
    pub v2: String,
    /// FHIR code, system and display.
    pub code: String,
    pub fhir_system: String,
    pub display: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddRow {
    /// A segment or data type map: `datatype:XTN[ContactPoint]`.
    pub map: String,
    /// The line of the guide's row the new one follows.
    pub after_line: u64,
    /// The new row's cells, by logical column; it needs an `attribute`.
    pub cells: BTreeMap<String, String>,
    pub reason: String,
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostOverride {
    /// `datatype:EI[Device-udiCarrier]`.
    pub map: String,
    /// A type or backbone element: `Device.udiCarrier`.
    pub host: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    /// `ADT^A03`.
    event: String,
    map: String,
    note: String,
    /// Top-level nodes of the map placed where the event's own structure
    /// has them.
    #[serde(default, rename = "move")]
    moves: Vec<crate::model::NodeMove>,
}

fn one() -> usize {
    1
}

/// Everything under `overrides/`.
#[derive(Debug, Default, Clone)]
pub struct Overrides {
    pub patches: Vec<(String, Patch)>,
    pub drops: Vec<(String, DropRow)>,
    pub vocab_adds: Vec<(String, VocabAdd)>,
    pub hosts: Vec<(String, HostOverride)>,
    pub add_rows: Vec<(String, AddRow)>,
    pub coding_systems: BTreeMap<String, String>,
    pub events: BTreeMap<String, EventMap>,
}

/// One correction as applied, for the report.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    pub file: String,
    pub action: &'static str,
    pub map: String,
    pub lines: Vec<u64>,
    pub change: String,
    pub reason: String,
    pub upstream: Option<String>,
}

/// Rows removed by `[[drop]]`: (kind, map, line) → reason.
pub type Dropped = BTreeMap<(MapKind, String, u64), String>;

impl Overrides {
    pub fn load(dir: &Path) -> Result<Overrides> {
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .with_context(|| format!("reading {}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();
        let mut out = Overrides::default();
        for path in files {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            out.add(&name, &text)?;
        }
        Ok(out)
    }

    pub fn add(&mut self, file: &str, text: &str) -> Result<()> {
        let parsed: OverrideFile = toml::from_str(text).with_context(|| format!("{file}: invalid override file"))?;
        for p in parsed.patch {
            if p.reason.trim().is_empty() {
                bail!("{file}: a patch on {} has no reason", p.map);
            }
            if p.set.is_empty() {
                bail!("{file}: a patch on {} changes nothing", p.map);
            }
            self.patches.push((file.to_string(), p));
        }
        for d in parsed.drop {
            if d.reason.trim().is_empty() {
                bail!("{file}: a drop on {} has no reason", d.map);
            }
            self.drops.push((file.to_string(), d));
        }
        for v in parsed.vocab_add {
            if v.reason.trim().is_empty() {
                bail!("{file}: an addition to {} has no reason", v.map);
            }
            self.vocab_adds.push((file.to_string(), v));
        }
        for h in parsed.host {
            if h.reason.trim().is_empty() {
                bail!("{file}: the host of {} has no reason", h.map);
            }
            let (kind, _) = split_map(&h.map).with_context(|| format!("{file}: {}", h.map))?;
            if !matches!(kind, MapKind::Segment | MapKind::Datatype) {
                bail!("{file}: only segment and data type maps have a host ({})", h.map);
            }
            self.hosts.push((file.to_string(), h));
        }
        for a in parsed.add_row {
            if a.reason.trim().is_empty() {
                bail!("{file}: a row added to {} has no reason", a.map);
            }
            let (kind, _) = split_map(&a.map).with_context(|| format!("{file}: {}", a.map))?;
            if kind == MapKind::Vocab {
                bail!("{file}: rows cannot be added to a concept map ({}); use vocab_add", a.map);
            }
            let columns = columns_of(kind);
            if let Some(c) = a.cells.keys().find(|c| !columns.contains(&c.as_str())) {
                bail!("{file}: {} has no column {c:?}", a.map);
            }
            // What a row needs to mean anything: where it writes (a segment
            // or data type map), or the segment, its place and what it makes
            // (a message map).
            let needed: &[&str] = match kind {
                MapKind::Message => &[col::IDENTIFIER, col::SYNTAX, col::TARGET, col::SEGMENT_MAP],
                _ => &[col::ATTRIBUTE],
            };
            if let Some(c) = needed.iter().find(|c| a.cells.get(**c).is_none_or(|v| v.trim().is_empty())) {
                bail!("{file}: a row added to {} needs a {c}", a.map);
            }
            self.add_rows.push((file.to_string(), a));
        }
        for (k, v) in parsed.coding_systems {
            if !v.contains(':') {
                bail!("{file}: coding system {k} maps to {v:?}, not a URI");
            }
            if self.coding_systems.insert(k.clone(), v).is_some() {
                bail!("{file}: coding system {k} listed twice");
            }
        }
        for e in parsed.event {
            if self.events.insert(e.event.clone(), EventMap { map: e.map, note: e.note, moves: e.moves }).is_some() {
                bail!("{file}: event {} listed twice", e.event);
            }
        }
        Ok(())
    }

    /// Apply the patches and drops to the rows as read. Fails when one does
    /// not match the rows it expects, or would change nothing.
    pub fn apply(&self, sheets: &mut [Sheet]) -> Result<(Vec<Applied>, Dropped)> {
        let mut applied = Vec::new();
        let mut dropped = Dropped::new();
        for (file, p) in &self.patches {
            let (kind, name) = split_map(&p.map).with_context(|| format!("{file}: {}", p.map))?;
            let sheet = find_sheet(sheets, kind, name).with_context(|| format!("{file}: no map {}", p.map))?;
            let columns = columns_of(kind);
            for c in p.matches.keys().chain(p.set.keys()) {
                if !columns.contains(&c.as_str()) {
                    bail!("{file}: {} has no column {c:?} (columns: {})", p.map, columns.join(", "));
                }
            }
            let hits = matching(sheet, p.line, &p.matches);
            if hits.len() != p.expect {
                bail!(
                    "{file}: the patch on {} ({}) matches {} row(s), not {}: the guide changed, review the override",
                    p.map,
                    describe(p.line, &p.matches),
                    hits.len(),
                    p.expect
                );
            }
            let mut changes = Vec::new();
            let mut lines = Vec::new();
            for i in hits {
                let row = &mut sheet.rows[i];
                lines.push(row.line);
                for (c, v) in &p.set {
                    let logical = columns.iter().copied().find(|x| x == c).unwrap();
                    let before = row.get(logical).unwrap_or("").to_string();
                    if before == v.trim() {
                        bail!("{file}: the patch on {} line {} sets {c} to what it already is", p.map, row.line);
                    }
                    if v.trim().is_empty() {
                        row.cells.remove(logical);
                    } else {
                        row.cells.insert(logical, v.trim().to_string());
                    }
                    let change = format!("{c}: {} → {}", shown(&before), shown(v.trim()));
                    if !changes.contains(&change) {
                        changes.push(change);
                    }
                }
            }
            applied.push(Applied {
                file: file.clone(),
                action: "patch",
                map: p.map.clone(),
                lines,
                change: changes.join("; "),
                reason: p.reason.trim().to_string(),
                upstream: p.upstream.clone(),
            });
        }
        for (file, d) in &self.drops {
            let (kind, name) = split_map(&d.map).with_context(|| format!("{file}: {}", d.map))?;
            let sheet = find_sheet(sheets, kind, name).with_context(|| format!("{file}: no map {}", d.map))?;
            let columns = columns_of(kind);
            for c in d.matches.keys() {
                if !columns.contains(&c.as_str()) {
                    bail!("{file}: {} has no column {c:?}", d.map);
                }
            }
            let hits = matching(sheet, d.line, &d.matches);
            if hits.len() != d.expect {
                bail!(
                    "{file}: the drop on {} ({}) matches {} row(s), not {}: the guide changed, review the override",
                    d.map,
                    describe(d.line, &d.matches),
                    hits.len(),
                    d.expect
                );
            }
            let lines: Vec<u64> = hits.iter().map(|&i| sheet.rows[i].line).collect();
            for &line in &lines {
                dropped.insert((kind, sheet.name.clone(), line), d.reason.trim().to_string());
            }
            applied.push(Applied {
                file: file.clone(),
                action: "drop",
                map: d.map.clone(),
                lines,
                change: "row not shipped".into(),
                reason: d.reason.trim().to_string(),
                upstream: d.upstream.clone(),
            });
        }
        for (file, a) in &self.add_rows {
            let (kind, name) = split_map(&a.map)?;
            let sheet = find_sheet(sheets, kind, name).with_context(|| format!("{file}: no map {}", a.map))?;
            let Some(at) = sheet.rows.iter().position(|r| r.added == 0 && r.line == a.after_line) else {
                bail!("{file}: {} has no row at line {} to add a row after: the guide changed, review the override", a.map, a.after_line);
            };
            // After the row, and after the rows already added after it.
            let mut index = at + 1;
            while index < sheet.rows.len() && sheet.rows[index].line == a.after_line && sheet.rows[index].added > 0 {
                index += 1;
            }
            let columns = columns_of(kind);
            let mut row = RawRow { line: a.after_line, added: (index - at) as u32, ..Default::default() };
            for (c, v) in &a.cells {
                let logical = columns.iter().copied().find(|x| x == c).unwrap();
                if !v.trim().is_empty() {
                    row.cells.insert(logical, v.trim().to_string());
                }
            }
            let change = a.cells.iter().map(|(c, v)| format!("{c}: {}", shown(v.trim()))).collect::<Vec<_>>().join("; ");
            applied.push(Applied {
                file: file.clone(),
                action: "add_row",
                map: a.map.clone(),
                lines: vec![a.after_line],
                change,
                reason: a.reason.trim().to_string(),
                upstream: a.upstream.clone(),
            });
            sheet.rows.insert(index, row);
        }
        Ok((applied, dropped))
    }
}

fn shown(v: &str) -> String {
    if v.is_empty() {
        "(empty)".into()
    } else {
        format!("`{}`", v.replace('\n', " ⏎ "))
    }
}

fn describe(line: Option<u64>, matches: &BTreeMap<String, String>) -> String {
    let mut parts: Vec<String> = matches.iter().map(|(k, v)| format!("{k} = {v:?}")).collect();
    if let Some(l) = line {
        parts.insert(0, format!("line {l}"));
    }
    parts.join(", ")
}

fn matching(sheet: &Sheet, line: Option<u64>, matches: &BTreeMap<String, String>) -> Vec<usize> {
    sheet
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| line.is_none_or(|l| r.line == l))
        .filter(|(_, r)| matches.iter().all(|(k, v)| r.get(k).unwrap_or("") == v.trim()))
        .map(|(i, _)| i)
        .collect()
}

fn find_sheet<'a>(sheets: &'a mut [Sheet], kind: MapKind, name: &str) -> Option<&'a mut Sheet> {
    sheets.iter_mut().find(|s| s.kind == kind && s.name == name)
}

/// `segment:PID[Patient]` → (Segment, `PID[Patient]`).
pub fn split_map(text: &str) -> Result<(MapKind, &str)> {
    let (kind, name) = text.split_once(':').context("a map is written kind:name")?;
    let kind = match kind {
        "message" => MapKind::Message,
        "segment" => MapKind::Segment,
        "datatype" => MapKind::Datatype,
        "vocab" => MapKind::Vocab,
        other => bail!("unknown map kind {other:?}"),
    };
    Ok((kind, name))
}

pub fn columns_of(kind: MapKind) -> &'static [&'static str] {
    match kind {
        MapKind::Message => &[
            col::SORT,
            col::IDENTIFIER,
            col::SYNTAX,
            col::NAME,
            col::MIN,
            col::MAX,
            col::ANTLR,
            col::FHIRPATH,
            col::NARRATIVE,
            col::TARGET,
            col::SEGMENT_MAP,
            col::REFERENCES,
            col::COMMENTS,
        ],
        MapKind::Segment | MapKind::Datatype => &[
            col::SORT,
            col::IDENTIFIER,
            col::NAME,
            col::V2_TYPE,
            col::MIN,
            col::MAX,
            col::ANTLR,
            col::FHIRPATH,
            col::NARRATIVE,
            col::ATTRIBUTE,
            col::EXTENSION,
            col::FHIR_TYPE,
            col::FHIR_MIN,
            col::FHIR_MAX,
            col::DT_MAP,
            col::VOCAB,
            col::ASSIGNMENT,
            col::COMMENTS,
        ],
        MapKind::Vocab => &[
            col::CODE,
            col::TEXT,
            col::SYSTEM,
            col::ANTLR,
            col::FHIRPATH,
            col::NARRATIVE,
            col::FHIR_CODE,
            col::UNNAMED,
            col::DISPLAY,
            col::FHIR_SYSTEM,
            col::COMMENTS,
        ],
    }
}

/// The file of overrides that give independent rows distinct `[n]`
/// instances. The import is compiled once without it, so the report can
/// list the collisions they resolve.
pub const SLOTS_FILE: &str = "slots.toml";

/// The file of overrides that keep two types of one choice element apart;
/// compiled without too, for the report.
pub const CHOICES_FILE: &str = "choices.toml";

/// The file of overrides that satisfy R4 invariants between elements of one
/// type (cpt-2, qty-3); compiled without too, for the report.
pub const INVARIANTS_FILE: &str = "invariants.toml";

/// The file of overrides that complete or drop rows creating an element
/// without a child R4 requires in it; compiled without too, for the report.
pub const REQUIRED_FILE: &str = "required.toml";

/// The file of overrides that read a system or version from the coded
/// type's component naming it; compiled without too, for the report.
pub const COMPONENTS_FILE: &str = "components.toml";

/// The file of overrides that give a system read from its own code's
/// source a namespace; compiled without too, for the report.
pub const SYSTEMS_FILE: &str = "systems.toml";

/// The file of overrides that keep two rows from writing one single-valued
/// element; compiled without too, for the report.
pub const SINGLE_VALUES_FILE: &str = "single-values.toml";

/// The file of overrides that give OBX-5 the data type map of its OBX-2;
/// compiled without too, for the report.
pub const VALUE_TYPES_FILE: &str = "value-types.toml";

/// The file of overrides that correct constants (extension URLs, systems,
/// codes); compiled without too, for the report.
pub const VALUES_FILE: &str = "values.toml";

/// The file of overrides for rows translating codes into an element their
/// concept map's codes do not fit; compiled without too, for the report.
pub const VOCAB_TARGETS_FILE: &str = "vocab-targets.toml";

/// The file of overrides that keep each resource of a multi-resource data
/// type map (PL's Location levels) to its own component; compiled without
/// too, for the report.
pub const INSTANCES_FILE: &str = "instances.toml";

/// The file of overrides that give a resource a message row makes the
/// link R4 requires in it (Coverage.beneficiary); compiled without too, for
/// the report.
pub const LINKS_FILE: &str = "links.toml";

/// The file of overrides that keep translations into a required code
/// inside its value set (XTN.3 CP); compiled without too, for the report.
pub const VOCAB_SYSTEMS_FILE: &str = "vocab-systems.toml";

/// The file of overrides that say which values of a coded field a constant
/// code is for (DG1-21); compiled without too, for the report.
pub const CONSTANT_CODES_FILE: &str = "constant-codes.toml";

impl Overrides {
    /// These overrides without the patches and drops of one file.
    pub fn without(&self, file: &str) -> Overrides {
        let mut o = self.clone();
        o.patches.retain(|(f, _)| f != file);
        o.drops.retain(|(f, _)| f != file);
        o.add_rows.retain(|(f, _)| f != file);
        o
    }

    /// Hosts by map name, for the compiler.
    pub fn host_map(&self) -> BTreeMap<String, String> {
        self.hosts.iter().map(|(_, h)| (split_map(&h.map).unwrap().1.to_string(), h.host.clone())).collect()
    }

    /// The host overrides as applied, for the report; fails for a map
    /// that does not exist.
    pub fn applied_hosts(&self, sheets: &[Sheet]) -> Result<Vec<Applied>> {
        let mut out = Vec::new();
        for (file, h) in &self.hosts {
            let (kind, name) = split_map(&h.map)?;
            if !sheets.iter().any(|s| s.kind == kind && s.name == name) {
                bail!("{file}: no map {}", h.map);
            }
            out.push(Applied {
                file: file.clone(),
                action: "host",
                map: h.map.clone(),
                lines: Vec::new(),
                change: format!("written for {}", h.host),
                reason: h.reason.trim().to_string(),
                upstream: None,
            });
        }
        Ok(out)
    }
}

/// Maps the overrides name, for the check that each still exists.
pub fn named_maps(o: &Overrides) -> BTreeSet<String> {
    o.patches
        .iter()
        .map(|(_, p)| p.map.clone())
        .chain(o.drops.iter().map(|(_, d)| d.map.clone()))
        .chain(o.hosts.iter().map(|(_, h)| h.map.clone()))
        .chain(o.add_rows.iter().map(|(_, a)| a.map.clone()))
        .chain(o.vocab_adds.iter().map(|(_, v)| format!("vocab:{}", v.map)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::parse_sheet;

    fn obx() -> Vec<Sheet> {
        let text = "HL7 v2,,,,,,Condition (IF True),,,HL7 FHIR,,,,,,,,,Comments\n\
            Sort Order,Identifier,Name,Data Type,Cardinality - Min,Cardinality - Max,Computable ANTLR,\
            Computable FHIRPath,Narrative,FHIR Attribute,,Data Type,Cardinality - Min,Cardinality - Max,\
            Data Type Mapping,Vocabulary Mapping,Assignment,,\n\
            5,OBX-5,Observation Value,varies,0,-1,IF OBX-2 EQUALS \"NA\",,,valueSampedData,,SampledData,0,1,NA[SampledData],,,,\n\
            5,OBX-5,Observation Value,varies,0,-1,IF OBX-2 EQUALS \"NM\",,,valueQuantity,,Quantity,0,1,NM[Quantity],,,,\n";
        vec![parse_sheet(MapKind::Segment, "OBX[Observation]", "x.csv", text).unwrap()]
    }

    fn overrides(text: &str) -> Overrides {
        let mut o = Overrides::default();
        o.add("test.toml", text).unwrap();
        o
    }

    #[test]
    fn a_patch_changes_the_row_it_matches() {
        let mut sheets = obx();
        let o = overrides(
            r#"
            [[patch]]
            map = "segment:OBX[Observation]"
            match = { identifier = "OBX-5", attribute = "valueSampedData" }
            set = { attribute = "valueSampledData" }
            reason = "typo"
            "#,
        );
        let (applied, dropped) = o.apply(&mut sheets).unwrap();
        assert_eq!(sheets[0].rows[0].get(col::ATTRIBUTE), Some("valueSampledData"));
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].lines, vec![3]);
        assert!(dropped.is_empty());
    }

    #[test]
    fn an_override_that_no_longer_matches_fails_the_import() {
        // Fixed upstream: the typo is gone, so the patch finds no row.
        let mut sheets = obx();
        sheets[0].rows[0].cells.insert(col::ATTRIBUTE, "valueSampledData".into());
        let o = overrides(
            r#"
            [[patch]]
            map = "segment:OBX[Observation]"
            match = { identifier = "OBX-5", attribute = "valueSampedData" }
            set = { attribute = "valueSampledData" }
            reason = "typo"
            "#,
        );
        let err = o.apply(&mut sheets).unwrap_err().to_string();
        assert!(err.contains("matches 0 row(s), not 1"), "{err}");

        // Too broad: two rows match where one is expected.
        let mut sheets = obx();
        let o = overrides(
            r#"
            [[drop]]
            map = "segment:OBX[Observation]"
            match = { identifier = "OBX-5" }
            reason = "x"
            "#,
        );
        assert!(o.apply(&mut sheets).unwrap_err().to_string().contains("matches 2 row(s)"));

        // A patch that changes nothing.
        let mut sheets = obx();
        let o = overrides(
            r#"
            [[patch]]
            map = "segment:OBX[Observation]"
            match = { attribute = "valueQuantity" }
            set = { attribute = "valueQuantity" }
            reason = "x"
            "#,
        );
        assert!(o.apply(&mut sheets).unwrap_err().to_string().contains("already is"));

        // A map that does not exist, a column that does not exist.
        for text in [
            "[[drop]]\nmap = \"segment:OBX[Nothing]\"\nmatch = {}\nreason = \"x\"\n",
            "[[drop]]\nmap = \"segment:OBX[Observation]\"\nmatch = { attribut = \"x\" }\nreason = \"x\"\n",
        ] {
            let mut sheets = obx();
            assert!(overrides(text).apply(&mut sheets).is_err(), "{text}");
        }
    }

    #[test]
    fn every_override_needs_a_reason() {
        let mut o = Overrides::default();
        let err = o
            .add("t.toml", "[[drop]]\nmap = \"segment:OBX[Observation]\"\nmatch = {}\nreason = \" \"\n")
            .unwrap_err();
        assert!(err.to_string().contains("no reason"));
    }

    #[test]
    fn rows_are_added_after_their_line_in_order() {
        let mut sheets = obx();
        let o = overrides(
            r#"
            [[add_row]]
            map = "segment:OBX[Observation]"
            after_line = 3
            cells = { identifier = "OBX-5", attribute = "valueString", fhir_type = "string" }
            reason = "a"

            [[add_row]]
            map = "segment:OBX[Observation]"
            after_line = 3
            cells = { identifier = "OBX-5", attribute = "valueInteger" }
            reason = "b"
            "#,
        );
        let (applied, _) = o.apply(&mut sheets).unwrap();
        let rows: Vec<(u64, u32, Option<&str>)> = sheets[0].rows.iter().map(|r| (r.line, r.added, r.get(col::ATTRIBUTE))).collect();
        assert_eq!(
            rows,
            [(3, 0, Some("valueSampedData")), (3, 1, Some("valueString")), (3, 2, Some("valueInteger")), (4, 0, Some("valueQuantity"))]
        );
        assert_eq!(applied.iter().filter(|a| a.action == "add_row").count(), 2);
        // A line the guide no longer has, a missing reason or attribute, a
        // message row that does not say what it makes, a concept map:
        // refused.
        let mut sheets = obx();
        let o = overrides("[[add_row]]\nmap = \"segment:OBX[Observation]\"\nafter_line = 99\ncells = { attribute = \"status\" }\nreason = \"x\"\n");
        assert!(o.apply(&mut sheets).unwrap_err().to_string().contains("no row at line 99"));
        for text in [
            "[[add_row]]\nmap = \"segment:OBX[Observation]\"\nafter_line = 3\ncells = { attribute = \"status\" }\nreason = \" \"\n",
            "[[add_row]]\nmap = \"segment:OBX[Observation]\"\nafter_line = 3\ncells = { identifier = \"OBX-11\" }\nreason = \"x\"\n",
            "[[add_row]]\nmap = \"message:ORU_R01\"\nafter_line = 3\ncells = { target = \"Patient[1]\" }\nreason = \"x\"\n",
            "[[add_row]]\nmap = \"vocab:AdministrativeSex\"\nafter_line = 3\ncells = { code = \"X\" }\nreason = \"x\"\n",
        ] {
            assert!(Overrides::default().add("t.toml", text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_drop_is_recorded_by_line() {
        let mut sheets = obx();
        let o = overrides(
            r#"
            [[drop]]
            map = "segment:OBX[Observation]"
            line = 4
            match = { identifier = "OBX-5" }
            reason = "not wanted"
            "#,
        );
        let (_, dropped) = o.apply(&mut sheets).unwrap();
        assert_eq!(dropped.get(&(MapKind::Segment, "OBX[Observation]".into(), 4)).map(String::as_str), Some("not wanted"));
    }
}
