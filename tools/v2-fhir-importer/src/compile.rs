//! From the rows read to the maps shipped.
//!
//! Every map of every kind is compiled, in or out of the shipped scope, so
//! the report can count the whole guide; [`crate::build`] then keeps what
//! the shipped messages reach. Nothing here fails the import for a bad row:
//! the row is set aside with its reason ([`DroppedRow`]) and noted. What
//! does fail it is a map that cannot be read at all, which only a new
//! layout upstream would cause.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::assign::{self, Assigned};
use crate::cond::{self, Ctx};
use crate::fpath;
use crate::model::*;
use crate::overrides::Dropped;
use crate::r4::{At, R4};
use crate::sheet::{col, RawRow, Sheet};

/// Something the report says about a row or a map.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub kind: MapKind,
    pub map: String,
    pub line: u64,
    pub cat: Cat,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cat {
    /// A header name read through an alias.
    HeaderVariant,
    /// A map named in another spelling than its file's.
    MapNameNormalised,
    /// A condition in the documented syntax.
    ConditionStrict,
    /// A condition read with liberties.
    ConditionTolerant,
    /// A FHIRPath condition, not used.
    FhirPathIgnored,
    /// A path read with liberties.
    PathFixed,
    /// An assignment read with liberties.
    AssignmentFixed,
    /// An instruction resolved to the converter's own value.
    AssignmentVariable,
    /// A constant written in the path (`status="finished"`) moved to the
    /// assignment.
    AssignmentInPath,
    /// The declared FHIR type differs from R4's type at the path.
    DeclaredType,
    /// A row whose only condition is narrative.
    Narrative,
    /// A row with a computable and a narrative condition.
    NarrativeAndComputable,
    /// A resource named without an instance number, read as the first.
    UnindexedResource,
    /// A resource named without an instance number in a row's References,
    /// of the row's own type: read as the row's own instance
    /// (`Provenance.target` on the row making Provenance[4]).
    UnindexedOwnResource,
    /// A reference assignment read with liberties.
    ReferenceFixed,
    /// A reference assignment not shipped.
    ReferenceDropped,
    /// A reference assignment not shipped because R4 does not let its
    /// Reference point at that resource type.
    ReferenceTargetDropped,
    /// Message structure issues.
    Structure,
    /// A row not shipped.
    Dropped(DropReason),
    /// Concept map rows with a FHIR code and no v2 code: a list of the
    /// target code system, not a mapping.
    VocabFhirOnly,
    /// v2 codes with no FHIR code.
    VocabNoTarget,
    /// A FHIR system that is not a URI, left out.
    VocabSystemNotUri,
    /// A display found in the unnamed column.
    VocabDisplayMoved,
    /// A v2 code without its v2 coding system.
    VocabNoV2System,
    /// A concept map row with a condition other than NOT MAPPED ERROR.
    VocabConditionIgnored,
    /// Translations added by an override.
    VocabAdded,
    /// A data type map that is resolved through the row's target.
    ReferenceFromDatatype,
    /// A data type map applied at the element it is written for, where the
    /// row's path went one element further (`[1].family` with FN[HumanName],
    /// whose own paths start with `family`).
    DatatypeAttached,
    /// A message row applying the map of another segment (EVN rows reading
    /// MSH through MSH[Provenance-Operator]).
    MapForOtherSegment,
    /// A data type map row whose identifier names another data type.
    IdentifierOtherType,
    /// A map's FHIR type set by an override.
    HostOverridden,
}

/// Everything compiled.
#[derive(Debug, Default)]
pub struct Compiled {
    pub messages: BTreeMap<String, MessageMap>,
    /// Messages that could not be compiled, and why.
    pub failed_messages: BTreeMap<String, String>,
    pub segments: BTreeMap<String, RowMap>,
    pub datatypes: BTreeMap<String, RowMap>,
    pub vocab: BTreeMap<String, ConceptMap>,
    pub notes: Vec<Note>,
    /// Per map: rows read, rows with a FHIR target (mapped).
    pub counts: BTreeMap<(MapKind, String), (usize, usize)>,
    /// Every computable condition in the guide's message, segment and data
    /// type maps, compiled for the statistics whatever becomes of its row:
    /// (map, line, text, the liberties taken or why it failed).
    pub conditions: Vec<CondStat>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CondStat {
    pub kind: MapKind,
    pub map: String,
    pub line: u64,
    pub text: String,
    pub result: Result<Vec<&'static str>, String>,
}

/// Map names, for references written in another spelling.
pub struct Catalogue {
    by_norm: BTreeMap<(MapKind, String), String>,
}

/// The guide refers to maps with varying case, spaces and slashes
/// (`CWE[Code]`, `Yes/NoIndicator`, `Contact Role`); the files are the
/// reference spelling.
pub fn normalise_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '/')
        .flat_map(char::to_lowercase)
        .collect()
}

impl Catalogue {
    pub fn new(sheets: &[Sheet]) -> anyhow::Result<Catalogue> {
        let mut by_norm = BTreeMap::new();
        for s in sheets {
            if let Some(other) = by_norm.insert((s.kind, normalise_name(&s.name)), s.name.clone()) {
                anyhow::bail!("{} and {} are the same name once normalised", other, s.name);
            }
        }
        Ok(Catalogue { by_norm })
    }

    /// The canonical name, and whether the written one differed.
    pub fn resolve(&self, kind: MapKind, written: &str) -> Option<(String, bool)> {
        let canonical = self.by_norm.get(&(kind, normalise_name(written)))?;
        Some((canonical.clone(), canonical != written))
    }
}

/// The FHIR type a map is written for: `PID[Patient]` → `Patient`,
/// `OBX[Observation-Component]` → `Observation`, `HD[MessageHeader.destination-endpoint]`
/// → `MessageHeader.destination`, `XPN[String]` → `string`.
pub fn host_name(map: &str, r4: &R4) -> Option<String> {
    let inner = map.split_once('[')?.1.strip_suffix(']')?;
    let base = inner.split('-').next()?;
    let (type_name, rest) = match base.split_once('.') {
        Some((t, r)) => (t, Some(r)),
        None => (base, None),
    };
    let type_name = r4.type_named(type_name)?;
    let host = match rest {
        Some(r) => format!("{type_name}.{r}"),
        None => type_name.to_string(),
    };
    r4.host(&host).map(|_| host)
}

/// The v2 name a map is for: `PID[Patient]` → `PID`.
fn v2_name(map: &str) -> &str {
    map.split('[').next().unwrap_or(map)
}

pub struct Compiler<'a> {
    pub r4: &'a R4,
    pub catalogue: &'a Catalogue,
    pub dropped: &'a Dropped,
    /// Map hosts set by an override, by map name.
    pub hosts: &'a BTreeMap<String, String>,
    pub segments: Rc<BTreeSet<String>>,
    pub out: Compiled,
    /// For each data type map, the first element of its rows' paths, and
    /// whether every row naming it gives an instance (`line[1]`).
    first_steps: BTreeMap<String, BTreeMap<String, bool>>,
    /// Data type maps with a concept map on some row: they do not pass the
    /// value they read through unchanged.
    translating: BTreeSet<String>,
}

impl<'a> Compiler<'a> {
    pub fn new(
        r4: &'a R4,
        catalogue: &'a Catalogue,
        dropped: &'a Dropped,
        hosts: &'a BTreeMap<String, String>,
        segments: Rc<BTreeSet<String>>,
    ) -> Compiler<'a> {
        Compiler {
            r4,
            catalogue,
            dropped,
            hosts,
            segments,
            out: Compiled::default(),
            first_steps: BTreeMap::new(),
            translating: BTreeSet::new(),
        }
    }

    /// The FHIR type a map is written for: an override's, else the one its
    /// name gives.
    fn host_of(&self, map: &str) -> Option<String> {
        match self.hosts.get(map) {
            Some(h) => self.r4.host(h).map(|_| h.clone()),
            None => host_name(map, self.r4),
        }
    }

    fn note(&mut self, kind: MapKind, map: &str, line: u64, cat: Cat, detail: impl Into<String>) {
        self.out.notes.push(Note { kind, map: map.to_string(), line, cat, detail: detail.into() });
    }

    pub fn compile_all(&mut self, sheets: &[Sheet]) {
        for s in sheets {
            for v in &s.header_variants {
                self.note(s.kind, &s.name, 2, Cat::HeaderVariant, v.clone());
            }
        }
        for s in sheets.iter().filter(|s| s.kind == MapKind::Datatype) {
            let mut firsts: BTreeMap<String, bool> = BTreeMap::new();
            for r in &s.rows {
                let Some(Ok(parsed)) = r.get(col::ATTRIBUTE).map(fpath::parse) else { continue };
                if let Some(first) = parsed.path.steps.first() {
                    let indexed = first.index.is_some();
                    let e = firsts.entry(first.name.clone()).or_insert(true);
                    *e &= indexed;
                }
            }
            self.first_steps.insert(s.name.clone(), firsts);
            if s.rows.iter().any(|r| r.get(col::VOCAB).is_some()) {
                self.translating.insert(s.name.clone());
            }
            if let Some(h) = self.hosts.get(&s.name) {
                self.note(s.kind, &s.name, 0, Cat::HostOverridden, h.clone());
            }
        }
        for s in sheets.iter().filter(|s| s.kind != MapKind::Vocab) {
            self.condition_stats(s);
        }
        for s in sheets.iter().filter(|s| s.kind == MapKind::Vocab) {
            let map = self.concept_map(s);
            self.out.vocab.insert(s.name.clone(), map);
        }
        for s in sheets.iter().filter(|s| matches!(s.kind, MapKind::Segment | MapKind::Datatype)) {
            let map = self.row_map(s);
            match s.kind {
                MapKind::Segment => self.out.segments.insert(s.name.clone(), map),
                _ => self.out.datatypes.insert(s.name.clone(), map),
            };
        }
        // Message maps last: their rows are checked against the segment
        // maps' hosts.
        for s in sheets.iter().filter(|s| s.kind == MapKind::Message) {
            match self.message_map(s) {
                Ok(m) => {
                    self.out.messages.insert(s.name.clone(), m);
                }
                Err(e) => {
                    self.out.failed_messages.insert(s.name.clone(), e);
                }
            }
        }
    }

    // -----------------------------------------------------------------
    // Segment and data type maps
    // -----------------------------------------------------------------

    fn row_map(&mut self, sheet: &Sheet) -> RowMap {
        let kind = sheet.kind;
        let host = self.host_of(&sheet.name);
        let mut rows = Vec::new();
        let mut dropped = Vec::new();
        let mut mapped = 0;
        for raw in &sheet.rows {
            if raw.get(col::ATTRIBUTE).is_none() && raw.get(col::EXTENSION).is_none() {
                continue;
            }
            mapped += 1;
            let o = origin(&sheet.name, raw);
            match self.row(sheet, raw, host.as_deref()) {
                Ok(row) => rows.push(row),
                Err((why, src, detail, when)) => {
                    self.note(kind, &sheet.name, raw.line, Cat::Dropped(why), detail.clone());
                    dropped.push(DroppedRow { o, src, why, detail: Some(detail), when: when.map(|c| *c) });
                }
            }
        }
        self.out.counts.insert((kind, sheet.name.clone()), (sheet.rows.len(), mapped));
        RowMap { host: host.unwrap_or_default(), rows, dropped }
    }

    /// A row compiled, or why it is not shipped: the reason, its source,
    /// the detail and, for a row an override drops, its condition.
    #[allow(clippy::type_complexity)]
    fn row(&mut self, sheet: &Sheet, raw: &RawRow, host: Option<&str>) -> Result<Row, (DropReason, Option<u32>, String, Option<Box<Cond>>)> {
        let kind = sheet.kind;
        let name = &sheet.name;
        let line = raw.line;
        let v2 = v2_name(name).to_string();
        let (src, other_type) = source_number(kind, &v2, raw).map_err(|e| (DropReason::Malformed, None, e, None))?;
        if let Some(ident) = other_type {
            self.note(kind, name, line, Cat::IdentifierOtherType, format!("{ident} read as {v2}.{}", src.unwrap_or(0)));
        }
        let fail = |why: DropReason, detail: String| (why, src, detail, None);
        let ctx = Ctx {
            segment: (kind == MapKind::Segment).then(|| v2.clone()),
            datatype: (kind == MapKind::Datatype).then(|| v2.clone()),
            src,
            v2_type: raw.get(col::V2_TYPE).map(str::to_string),
            segments: self.segments.clone(),
        };
        if raw.added == 0 {
            if let Some(reason) = self.dropped.get(&(kind, name.clone(), line)) {
                // The condition it was written for goes with the reason, so
                // that the converter says why only when it would have
                // applied.
                let when = raw.get(col::ANTLR).and_then(|text| cond::compile(text, &ctx).ok()).map(|c| Box::new(c.cond));
                return Err((DropReason::Override, src, reason.clone(), when));
            }
        }
        let Some(host) = host else {
            return Err(fail(DropReason::InvalidPath, format!("{name}: the map's FHIR type is not an R4 type")));
        };
        let Some(attribute) = raw.get(col::ATTRIBUTE) else {
            return Err(fail(DropReason::ExtensionUndefined, raw.get(col::EXTENSION).unwrap_or_default().to_string()));
        };
        if attribute.contains("??") || attribute.starts_with('#') {
            return Err(fail(DropReason::ExtensionUndefined, attribute.to_string()));
        }
        // `status="finished"`: a constant written into the path.
        let mut assignment = raw.get(col::ASSIGNMENT).map(str::to_string);
        let mut attribute = attribute.to_string();
        if let Some((path, value)) = split_assignment(&attribute) {
            // Written in both places (PV1-52's `participant[5].type.text=
            // "Participation"` with the same Assignment) is the same row.
            if assignment.as_deref().is_some_and(|a| a.trim() != value) {
                return Err(fail(DropReason::InvalidPath, format!("{attribute} (and another assignment)")));
            }
            self.note(kind, name, line, Cat::AssignmentInPath, attribute.clone());
            assignment = Some(value);
            attribute = path;
        }

        // Condition.
        let (when, error) = self.condition(kind, name, line, raw, &ctx).map_err(|e| fail(DropReason::ConditionNotComputable, e))?;
        let narr = raw.get(col::NARRATIVE).map(str::to_string);
        match (&when, &narr) {
            (None, Some(n)) => self.note(kind, name, line, Cat::Narrative, n.clone()),
            (Some(_), Some(n)) => self.note(kind, name, line, Cat::NarrativeAndComputable, n.clone()),
            _ => {}
        }

        // Path.
        let parsed = fpath::parse(&attribute).map_err(|e| fail(DropReason::InvalidPath, format!("{attribute}: {e}")))?;
        let at = self.r4.host(host).expect("host checked");
        let resolved =
            fpath::resolve(&parsed.path, &at, self.r4).map_err(|e| fail(DropReason::InvalidPath, format!("{attribute}: {e}")))?;
        let (mut path, leaf, path_fixes, targets, bindings) =
            (resolved.path, resolved.leaf, resolved.fixes, resolved.targets, resolved.bindings);
        let fixes: Vec<_> = parsed.fixes.iter().chain(path_fixes.iter()).copied().collect();
        if !fixes.is_empty() {
            self.note(kind, name, line, Cat::PathFixed, format!("{attribute}: {}", fixes.join(", ")));
        }

        // Maps named.
        let dt = match raw.get(col::DT_MAP) {
            Some(written) => Some(self.resolve_map(kind, name, line, MapKind::Datatype, written).map_err(|e| fail(DropReason::UnresolvedMap, e))?),
            None => None,
        };
        let vocab = match raw.get(col::VOCAB) {
            Some(written) => Some(self.resolve_map(kind, name, line, MapKind::Vocab, written).map_err(|e| fail(DropReason::UnresolvedMap, e))?),
            None => None,
        };

        // Assignment.
        let set = match &assignment {
            None => None,
            Some(text) => {
                let compiled = assign::compile(text, &ctx).map_err(|(why, d)| fail(why, d))?;
                if !compiled.fixes.is_empty() {
                    self.note(kind, name, line, Cat::AssignmentFixed, format!("{text}: {}", compiled.fixes.join(", ")));
                }
                match compiled.value {
                    Assigned::SourceValue => None,
                    Assigned::Parts(parts) => {
                        if parts.iter().any(|p| matches!(p, Part::Var(_))) {
                            self.note(kind, name, line, Cat::AssignmentVariable, text.clone());
                        }
                        Some(parts)
                    }
                }
            }
        };

        // Types: what is written must fit where it goes.
        let r4 = self.r4;
        match (&leaf, &dt) {
            (_, Some(dt_name)) => {
                let dt_host = self
                    .host_of(dt_name)
                    .ok_or_else(|| fail(DropReason::TypeMismatch, format!("{dt_name}: not an R4 type")))?;
                if path.this {
                    if !r4.is_resource(&dt_host) {
                        return Err(fail(DropReason::TypeMismatch, format!("$this with {dt_name}, which does not make a resource")));
                    }
                } else {
                    let leaf = leaf.clone().unwrap_or_default();
                    let last = path.steps.last_mut();
                    let target = last.as_ref().and_then(|s| s.reference.as_ref()).map(|r| r.t.clone());
                    let ok = match target {
                        Some(t) => t == dt_host,
                        None if leaf == "Reference" && r4.is_resource(&dt_host) => {
                            // `extension[1].valueReference` with PL[Location]:
                            // the data type map names the resource.
                            if let Some(step) = last {
                                step.reference = Some(RefTarget { t: dt_host.clone(), n: None });
                            }
                            self.note(kind, name, line, Cat::ReferenceFromDatatype, format!("{attribute} → {dt_host}"));
                            true
                        }
                        None => r4.compatible(&dt_host, &leaf),
                    };
                    let ok = ok || self.attach_at_host(kind, name, line, &attribute, &mut path, host, dt_name, &dt_host);
                    if !ok {
                        return Err(fail(DropReason::TypeMismatch, format!("{attribute} is {leaf}; {dt_name} maps to {dt_host}")));
                    }
                }
            }
            (Some(leaf), None) => {
                let target = path.steps.last().and_then(|s| s.reference.as_ref());
                // A target with an instance number links to a resource made
                // elsewhere (`[1].partOf(Location[2])`, `member(Patient[1])`);
                // without one, the row would create a resource and fill
                // nothing in it.
                // The converter's own Device is a reference it makes itself.
                let converter = set.as_deref() == Some(&[Part::Var(Var::ConverterDevice)][..]);
                if target.is_some_and(|t| t.n.is_none()) && !converter {
                    return Err(fail(DropReason::TypeMismatch, format!("{attribute}: a resource with nothing to fill it (no data type map)")));
                }
                // A concept map yields a coding.
                let coded = vocab.is_some() && matches!(leaf.as_str(), "Coding" | "CodeableConcept");
                if target.is_none() && r4.is_complex(leaf) && !coded {
                    let what = if set.is_some() { "a constant" } else { "a v2 value" };
                    return Err(fail(DropReason::TypeMismatch, format!("{attribute} is {leaf}: {what} cannot go there without a data type map")));
                }
            }
            (None, None) => {
                return Err(fail(DropReason::TypeMismatch, format!("{attribute} without a data type map")));
            }
        }
        if let (Some(declared), Some(leaf)) = (raw.get(col::FHIR_TYPE), &leaf) {
            if !declared_matches(declared, leaf, &path, r4) {
                self.note(kind, name, line, Cat::DeclaredType, format!("{attribute}: declared {declared}, R4 {leaf}"));
            }
        }
        if src.is_none() && set.is_none() && dt.is_none() {
            return Err(fail(DropReason::Malformed, format!("{attribute}: no source and no value")));
        }
        // Last, once a data type map may have named the target.
        fpath::check_targets(&path, &targets).map_err(|e| fail(DropReason::ReferenceTarget, format!("{attribute}: {e}")))?;
        let bind = self.runtime_binding(&path, &bindings, src, dt.as_deref(), vocab.as_deref(), set.as_deref());
        Ok(Row { o: origin(name, raw), src, when, narr, error, t: path, dt, vocab, set, bind })
    }

    /// The required value set a row's value must be checked against at
    /// run time: the row copies the message's value (itself, or through a
    /// data type map that passes it through) into a `code` R4 binds as
    /// required, and no concept map translates it.
    fn runtime_binding(
        &self,
        path: &Path,
        bindings: &[Option<String>],
        src: Option<u32>,
        dt: Option<&str>,
        vocab: Option<&str>,
        set: Option<&[Part]>,
    ) -> Option<String> {
        let last = path.steps.last()?;
        let binding = bindings.get(path.steps.len() - 1)?.clone()?;
        let copies_value = set.is_none_or(|parts| parts.iter().any(|p| matches!(p, Part::Ref(_))));
        let passes_through = dt.is_none_or(|d| {
            !self.translating.contains(d) && self.host_of(d).is_some_and(|h| self.r4.is_primitive(&h))
        });
        (last.ty == "code" && src.is_some() && vocab.is_none() && copies_value && passes_through).then_some(binding)
    }

    /// The guide often points a row one element past where its data type
    /// map applies: XPN.1 to `[1].family` with FN[HumanName], whose rows
    /// write `family` and `family.extension`; MSH-3 to `source[1].endpoint`
    /// with HD[MessageHeader.source-endpoint], whose rows write `name` and
    /// `endpoint`. When the element before the last is of the map's type and
    /// the map's own paths start with the last element, the map is applied
    /// there: the paths it writes are then exactly the ones meant. An
    /// instance number on the dropped element is kept only if the map gives
    /// its own (`line[1-3]` with SAD's `line[1]`, `line[2]`, `line[3]`).
    #[allow(clippy::too_many_arguments)]
    fn attach_at_host(
        &mut self,
        kind: MapKind,
        name: &str,
        line: u64,
        attribute: &str,
        path: &mut Path,
        map_host: &str,
        dt_name: &str,
        dt_host: &str,
    ) -> bool {
        let n = path.steps.len();
        if n == 0 || path.this || path.value {
            return false;
        }
        let parent = if n >= 2 {
            let s = &path.steps[n - 2];
            s.reference.as_ref().map(|r| r.t.clone()).unwrap_or_else(|| s.ty.clone())
        } else {
            map_host.to_string()
        };
        if parent != dt_host {
            return false;
        }
        let leaf = &path.steps[n - 1];
        if leaf.reference.is_some() {
            return false;
        }
        let Some(firsts) = self.first_steps.get(dt_name) else { return false };
        let Some(&all_indexed) = firsts.get(&leaf.e) else { return false };
        if leaf.i.is_some() && !all_indexed {
            return false;
        }
        let dropped = path.steps.pop().unwrap();
        let mut detail = format!("{attribute}: {dt_name} applied at {}", if n >= 2 { "the element before" } else { "the host" });
        if let Some(i) = dropped.i {
            detail.push_str(&format!(" (its own instances replace {:?})", i));
        }
        self.note(kind, name, line, Cat::DatatypeAttached, detail);
        true
    }

    /// Compile every condition of a map for the statistics, in the context
    /// its row gives it.
    fn condition_stats(&mut self, sheet: &Sheet) {
        let v2 = v2_name(&sheet.name).to_string();
        for raw in sheet.rows.iter().filter(|r| r.added == 0) {
            let Some(text) = raw.get(col::ANTLR) else { continue };
            let ctx = match sheet.kind {
                MapKind::Message => {
                    let seg = raw.get(col::IDENTIFIER).and_then(|i| i.rsplit('.').next()).map(str::to_string);
                    Ctx { segment: seg, segments: self.segments.clone(), ..Default::default() }
                }
                kind => Ctx {
                    segment: (kind == MapKind::Segment).then(|| v2.clone()),
                    datatype: (kind == MapKind::Datatype).then(|| v2.clone()),
                    src: source_number(kind, &v2, raw).ok().and_then(|(s, _)| s),
                    v2_type: raw.get(col::V2_TYPE).map(str::to_string),
                    segments: self.segments.clone(),
                },
            };
            let result = cond::compile(text, &ctx).map(|c| c.fixes);
            self.out.conditions.push(CondStat { kind: sheet.kind, map: sheet.name.clone(), line: raw.line, text: text.to_string(), result });
        }
    }

    /// The row's computable condition, noted strict or tolerant.
    fn condition(&mut self, kind: MapKind, map: &str, line: u64, raw: &RawRow, ctx: &Ctx) -> Result<(Option<Cond>, bool), String> {
        let fhirpath = raw.get(col::FHIRPATH);
        if let Some(fp) = fhirpath {
            self.note(kind, map, line, Cat::FhirPathIgnored, fp.to_string());
        }
        let Some(text) = raw.get(col::ANTLR) else {
            if let Some(fp) = fhirpath {
                return Err(format!("only a FHIRPath condition: {fp}"));
            }
            return Ok((None, false));
        };
        let compiled = cond::compile(text, ctx).map_err(|e| format!("{text}: {e}"))?;
        if compiled.fixes.is_empty() {
            self.note(kind, map, line, Cat::ConditionStrict, text.to_string());
        } else {
            self.note(kind, map, line, Cat::ConditionTolerant, format!("{text} — {}", compiled.fixes.join(", ")));
        }
        Ok((Some(compiled.cond), compiled.error))
    }

    fn resolve_map(&mut self, kind: MapKind, map: &str, line: u64, target: MapKind, written: &str) -> Result<String, String> {
        let (canonical, changed) = self
            .catalogue
            .resolve(target, written)
            .ok_or_else(|| format!("no {} map {written:?}", target.label()))?;
        if changed {
            self.note(kind, map, line, Cat::MapNameNormalised, format!("{written} → {canonical}"));
        }
        Ok(canonical)
    }

    // -----------------------------------------------------------------
    // Concept maps
    // -----------------------------------------------------------------

    fn concept_map(&mut self, sheet: &Sheet) -> ConceptMap {
        let name = &sheet.name;
        let mut codes: BTreeMap<String, Vec<Coding>> = BTreeMap::new();
        let mut errors = Vec::new();
        let mut mapped = 0;
        for raw in &sheet.rows {
            let line = raw.line;
            let code = raw.get(col::CODE);
            let fhir_code = raw.get(col::FHIR_CODE);
            let key = || format!("{}|{}", raw.get(col::SYSTEM).unwrap_or(""), code.unwrap_or(""));
            if self.dropped.contains_key(&(MapKind::Vocab, name.clone(), line)) {
                self.note(MapKind::Vocab, name, line, Cat::Dropped(DropReason::Override), key());
                continue;
            }
            if let Some(c) = raw.get(col::ANTLR) {
                if c == "IF NOT MAPPED ERROR" && code.is_some() && fhir_code.is_none() {
                    errors.push(key());
                    continue;
                }
                self.note(MapKind::Vocab, name, line, Cat::VocabConditionIgnored, format!("{}: {c}", key()));
                continue;
            }
            let Some(code) = code else {
                if fhir_code.is_some() {
                    self.note(MapKind::Vocab, name, line, Cat::VocabFhirOnly, fhir_code.unwrap_or("").to_string());
                }
                continue;
            };
            let Some(fhir_code) = fhir_code else {
                self.note(MapKind::Vocab, name, line, Cat::VocabNoTarget, key());
                continue;
            };
            mapped += 1;
            if raw.get(col::SYSTEM).is_none() {
                self.note(MapKind::Vocab, name, line, Cat::VocabNoV2System, code.to_string());
            }
            let display = match (raw.get(col::DISPLAY), raw.get(col::UNNAMED)) {
                (Some(d), _) => Some(d.to_string()),
                (None, Some(u)) => {
                    self.note(MapKind::Vocab, name, line, Cat::VocabDisplayMoved, format!("{}: {u}", key()));
                    Some(u.to_string())
                }
                (None, None) => None,
            };
            let system = match raw.get(col::FHIR_SYSTEM) {
                Some(s) if is_uri(s) => Some(s.to_string()),
                Some(s) => {
                    self.note(MapKind::Vocab, name, line, Cat::VocabSystemNotUri, format!("{}: {s}", key()));
                    None
                }
                None => None,
            };
            let coding = Coding { c: fhir_code.to_string(), s: system, d: display };
            let list = codes.entry(key()).or_default();
            if !list.contains(&coding) {
                list.push(coding);
            }
        }
        self.out.counts.insert((MapKind::Vocab, name.clone()), (sheet.rows.len(), mapped));
        errors.sort();
        errors.dedup();
        ConceptMap { codes, errors }
    }

    // -----------------------------------------------------------------
    // Message maps
    // -----------------------------------------------------------------

    fn message_map(&mut self, sheet: &Sheet) -> Result<MessageMap, String> {
        let msg = sheet.name.clone();
        // A stack of open groups; the bottom is the message itself.
        let mut stack: Vec<(String, GroupNode)> =
            vec![(msg.clone(), GroupNode { group: msg.clone(), opt: false, rep: false, items: Vec::new() })];
        let mut last_identifier: Option<String> = None;
        let mut mapped = 0;
        for raw in &sheet.rows {
            let line = raw.line;
            let ident = raw.get(col::IDENTIFIER).ok_or_else(|| format!("line {line}: no identifier"))?.to_string();
            let syntax = raw.get(col::SYNTAX).unwrap_or("").to_string();
            let name_col = raw.get(col::NAME).unwrap_or("");
            let opt = syntax.trim_start().starts_with('[') || raw.get(col::MIN) == Some("0");
            let rep = syntax.contains('{') || raw.get(col::MAX) == Some("-1");

            if let Some(closing) = ident.strip_prefix('/') {
                let path = closing.split('.').collect::<Vec<_>>();
                let name = *path.last().unwrap();
                let (open, group) = stack.pop().ok_or_else(|| format!("line {line}: {ident} closes nothing"))?;
                if open != name || stack.is_empty() {
                    return Err(format!("line {line}: {ident} closes {open}"));
                }
                stack.last_mut().unwrap().1.items.push(Node::Group(group));
                last_identifier = None;
                continue;
            }
            let (head, follow) = match ident.split_once(":follow:") {
                Some((before, after)) => {
                    let (f, seg) = after.split_once('.').ok_or_else(|| format!("line {line}: {ident}"))?;
                    (format!("{before}.{seg}"), Some(f.to_string()))
                }
                None => (ident.clone(), None),
            };
            let parts: Vec<&str> = head.split('.').collect();
            let expected: Vec<&str> = stack.iter().map(|(n, _)| n.as_str()).collect();
            if parts.len() != expected.len() + 1 || parts[..parts.len() - 1] != expected[..] {
                return Err(format!("line {line}: {ident} is not inside {}", expected.join(".")));
            }
            let last = parts[parts.len() - 1].to_string();
            let is_group = !syntax.is_empty()
                && syntax.chars().all(|c| matches!(c, '[' | ']' | '{' | '}' | ' '))
                && name_col.to_ascii_lowercase().contains("begin");
            if is_group {
                stack.push((last.clone(), GroupNode { group: last, opt, rep, items: Vec::new() }));
                last_identifier = None;
                continue;
            }
            if last.len() != 3 || !last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
                return Err(format!("line {line}: {last} is not a segment id"));
            }
            let items = &mut stack.last_mut().unwrap().1.items;
            let same_node = last_identifier.as_deref() == Some(ident.as_str());
            if !same_node {
                items.push(Node::Segment(SegmentNode {
                    seg: last.clone(),
                    opt,
                    rep,
                    follow,
                    rows: Vec::new(),
                    dropped: Vec::new(),
                }));
            }
            last_identifier = Some(ident.clone());
            if raw.get(col::TARGET).is_none() && raw.get(col::SEGMENT_MAP).is_none() {
                continue;
            }
            mapped += 1;
            let result = self.message_row(&msg, &last, raw);
            let Some(Node::Segment(node)) = stack.last_mut().unwrap().1.items.last_mut() else { unreachable!() };
            match result {
                Ok(row) => node.rows.push(row),
                Err((why, detail)) => {
                    self.note(MapKind::Message, &msg, line, Cat::Dropped(why), detail.clone());
                    node.dropped.push(DroppedRow { o: origin(&msg, raw), src: None, why, detail: Some(detail), when: None });
                }
            }
        }
        if stack.len() != 1 {
            return Err(format!("group {} never closed", stack.last().unwrap().0));
        }
        self.out.counts.insert((MapKind::Message, msg.clone()), (sheet.rows.len(), mapped));
        Ok(MessageMap { structure: stack.pop().unwrap().1.items })
    }

    fn message_row(&mut self, msg: &str, seg: &str, raw: &RawRow) -> Result<MessageRow, (DropReason, String)> {
        let line = raw.line;
        if let Some(reason) = self.dropped.get(&(MapKind::Message, msg.to_string(), line)) {
            return Err((DropReason::Override, reason.clone()));
        }
        let target = raw.get(col::TARGET).ok_or((DropReason::Malformed, "a segment map without a target".to_string()))?;
        let map_written = raw.get(col::SEGMENT_MAP).ok_or((DropReason::Malformed, format!("{target} without a segment map")))?;
        let ctx = Ctx { segment: Some(seg.to_string()), segments: self.segments.clone(), ..Default::default() };
        let (when, error) = self
            .condition(MapKind::Message, msg, line, raw, &ctx)
            .map_err(|e| (DropReason::ConditionNotComputable, e))?;
        if error {
            return Err((DropReason::ConditionNotComputable, "ERROR in a message map condition".into()));
        }
        let narr = raw.get(col::NARRATIVE).map(str::to_string);
        match (&when, &narr) {
            (None, Some(n)) => self.note(MapKind::Message, msg, line, Cat::Narrative, n.clone()),
            (Some(_), Some(n)) => self.note(MapKind::Message, msg, line, Cat::NarrativeAndComputable, n.clone()),
            _ => {}
        }

        let (res, rest) = self.res_key(msg, line, target).map_err(|e| (DropReason::Malformed, e))?;
        let (via, applies_to) = match rest {
            None => (None, res.t.clone()),
            Some(path_text) => {
                let parsed = fpath::parse(&path_text).map_err(|e| (DropReason::InvalidPath, format!("{target}: {e}")))?;
                let resolved = fpath::resolve(&parsed.path, &At::root(&res.t), self.r4)
                    .map_err(|e| (DropReason::InvalidPath, format!("{target}: {e}")))?;
                fpath::check_targets(&resolved.path, &resolved.targets)
                    .map_err(|e| (DropReason::ReferenceTarget, format!("{target}: {e}")))?;
                let (path, leaf, fixes) = (resolved.path, resolved.leaf, resolved.fixes);
                if !fixes.is_empty() || !parsed.fixes.is_empty() {
                    self.note(MapKind::Message, msg, line, Cat::PathFixed, target.to_string());
                }
                let applies = match path.steps.last().and_then(|s| s.reference.as_ref()) {
                    Some(r) => r.t.clone(),
                    None => leaf.unwrap_or_default(),
                };
                (Some(path), applies)
            }
        };
        let map = self
            .resolve_map(MapKind::Message, msg, line, MapKind::Segment, map_written)
            .map_err(|e| (DropReason::UnresolvedMap, e))?;
        if v2_name(&map) != seg {
            self.note(MapKind::Message, msg, line, Cat::MapForOtherSegment, format!("{map} on {seg}"));
        }
        let host = self.host_of(&map).unwrap_or_default();
        if host != applies_to {
            return Err((DropReason::TargetMismatch, format!("{map} writes {host}, but the target is {target} ({applies_to})")));
        }

        let mut refs = Vec::new();
        if let Some(text) = raw.get(col::REFERENCES) {
            for part in text.split([';', '\n']).map(str::trim).filter(|p| !p.is_empty()) {
                match self.reference(msg, line, part, &res) {
                    Ok(r) => refs.push(r),
                    Err((cat, e)) => self.note(MapKind::Message, msg, line, cat, format!("{part}: {e}")),
                }
            }
        }
        Ok(MessageRow { o: origin(msg, raw), when, narr, res, via, map, refs })
    }

    /// `Patient[1]`, `Specimen[n]`, `Account`, `Provenance[1].entity.what(Device)`
    /// → the key, and the path after it.
    fn res_key(&mut self, msg: &str, line: u64, text: &str) -> Result<(ResKey, Option<String>), String> {
        let name_end = text.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(text.len());
        let name = &text[..name_end];
        let t = self
            .r4
            .type_named(name)
            .filter(|t| *t == name && self.r4.is_resource(t))
            .ok_or_else(|| format!("{name:?} is not an R4 resource"))?
            .to_string();
        let mut rest = &text[name_end..];
        let mut key = ResKey { t, n: Some(1), each: false };
        if let Some(inner) = rest.strip_prefix('[') {
            let close = inner.find(']').ok_or_else(|| format!("{text}: unclosed ["))?;
            let index = &inner[..close];
            rest = &inner[close + 1..];
            match index {
                "n" | "each" | "1..n" => {
                    key.n = None;
                    key.each = true;
                }
                digits => key.n = Some(digits.parse().ok().filter(|n| *n > 0).ok_or_else(|| format!("{text}: instance {digits:?}"))?),
            }
        } else {
            self.note(MapKind::Message, msg, line, Cat::UnindexedResource, text.to_string());
        }
        if rest.is_empty() {
            return Ok((key, None));
        }
        let path = rest.strip_prefix('.').ok_or_else(|| format!("{text}: expected '.' after the resource"))?;
        if path.contains('=') {
            return Err(format!("{text}: an assignment in the target"));
        }
        Ok((key, Some(path.to_string())))
    }

    /// `Observation[2].subject.reference=Patient[1].id`, on the row making
    /// `own`. An error comes with the category it is reported under.
    ///
    /// The row's own resource is often written without its number
    /// (`Provenance.target.reference=…` on the row making Provenance[4]):
    /// read as the first, it would link another resource and leave the
    /// row's own without the element. An unnumbered resource of the row's
    /// own type is the row's own instance.
    fn reference(&mut self, msg: &str, line: u64, text: &str, own: &ResKey) -> Result<RefAssign, (Cat, String)> {
        let dropped = |e: String| (Cat::ReferenceDropped, e);
        let (lhs, rhs) = text.split_once('=').ok_or_else(|| dropped("no '='".into()))?;
        let (lhs, rhs) = (lhs.trim(), rhs.trim());
        let name_end = lhs.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(lhs.len());
        let numbered_own;
        let lhs = if lhs[..name_end] == own.t && !lhs[name_end..].starts_with('[') {
            numbered_own = format!("{}{}", own_label(own), &lhs[name_end..]);
            self.note(MapKind::Message, msg, line, Cat::UnindexedOwnResource, format!("{text}: {}", own_label(own)));
            numbered_own.as_str()
        } else {
            lhs
        };
        let (res, path_text) = self.res_key(msg, line, lhs).map_err(dropped)?;
        let path_text = path_text.ok_or_else(|| dropped("no element to write".into()))?;
        let parsed = fpath::parse(&path_text).map_err(dropped)?;
        let resolved = fpath::resolve(&parsed.path, &At::root(&res.t), self.r4).map_err(dropped)?;
        fpath::check_targets(&resolved.path, &resolved.targets).map_err(|e| (Cat::ReferenceTargetDropped, e))?;
        let (mut path, leaf, fixes, targets) = (resolved.path, resolved.leaf, resolved.fixes, resolved.targets);
        let mut liberties: Vec<&str> = parsed.fixes.iter().chain(fixes.iter()).copied().collect();
        let val = if let Some(lit) = rhs.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
            let leaf = leaf.clone().unwrap_or_default();
            if !self.r4.is_primitive(&leaf) {
                return Err(dropped(format!("a constant into {leaf}")));
            }
            RefValue::Lit(lit.to_string())
        } else {
            let (key, rest) = self.res_key(msg, line, rhs).map_err(dropped)?;
            match rest.as_deref() {
                Some("id") => {}
                None => liberties.push("missing .id"),
                Some(other) => return Err(dropped(format!("a reference to {other}, not to the resource"))),
            }
            // The Reference written to: the last step, or the one before
            // its `.reference`.
            let reference_step = if leaf.as_deref() == Some("Reference") { path.steps.len() - 1 } else { path.steps.len().saturating_sub(2) };
            // Written to the Reference itself (`Encounter.subject=…`):
            // its `reference` element is meant.
            if leaf.as_deref() == Some("Reference") {
                let last = path.steps.last().unwrap();
                if last.reference.is_some() {
                    return Err(dropped("a reference written into a created resource".into()));
                }
                let child = self.r4.child(&At::root("Reference"), "reference").map_err(dropped)?;
                path.steps.push(Step { e: child.json, i: None, ty: child.ty, rep: child.repeats, x: None, reference: None });
                liberties.push("written to the Reference, not its .reference");
            } else {
                let parent_is_reference = path.steps.len() >= 2 && path.steps[path.steps.len() - 2].ty == "Reference";
                let last = path.steps.last().map(|s| s.e.as_str());
                if !(parent_is_reference && last == Some("reference")) {
                    return Err(dropped(format!("{path_text} is not a Reference's .reference")));
                }
            }
            let allowed = targets.get(reference_step).map(Vec::as_slice).unwrap_or_default();
            if !allowed.is_empty() && !allowed.contains(&key.t) {
                let step = &path.steps[reference_step].e;
                return Err((Cat::ReferenceTargetDropped, format!("{step} may reference {}, not {}", allowed.join("|"), key.t)));
            }
            RefValue::Id(key)
        };
        if !liberties.is_empty() {
            liberties.sort_unstable();
            liberties.dedup();
            self.note(MapKind::Message, msg, line, Cat::ReferenceFixed, format!("{text}: {}", liberties.join(", ")));
        }
        Ok(RefAssign { res, path, val })
    }
}

fn own_label(k: &ResKey) -> String {
    if k.each {
        format!("{}[n]", k.t)
    } else {
        format!("{}[{}]", k.t, k.n.unwrap_or(1))
    }
}

/// A row's origin: `PID[Patient]:12`, or `XTN[ContactPoint]:19+1` for the
/// first row an override adds after line 19.
fn origin(map: &str, raw: &RawRow) -> String {
    if raw.added > 0 {
        format!("{map}:{}+{}", raw.line, raw.added)
    } else {
        format!("{map}:{}", raw.line)
    }
}

/// The field (segment map) or component (data type map) a row reads, and,
/// for a data type map row naming another type (`CWE.1` in CF), that
/// identifier.
fn source_number(kind: MapKind, v2: &str, raw: &RawRow) -> Result<(Option<u32>, Option<String>), String> {
    let ident = raw.get(col::IDENTIFIER).unwrap_or("");
    let sort = raw.get(col::SORT).unwrap_or("");
    // A row that writes a constant whenever the map applies: no
    // identifier, or the bare segment or type name, with sort order 0.
    if ident.is_empty() || ident == v2 {
        if sort == "0" {
            return Ok((None, None));
        }
        return Err(format!("identifier {ident:?} names no field (sort order {sort:?})"));
    }
    let mut other = None;
    let rest = match ident.strip_prefix(v2) {
        Some(r) => r,
        // CF[CodeableConcept] numbers its rows CWE.1, CWE.2…: copied from
        // CWE, whose components CF shares. Only in data type maps, and only
        // for a type-like name.
        None if kind == MapKind::Datatype => {
            let cut = ident.find(['.', '-']).ok_or_else(|| format!("identifier {ident} in a map for {v2}"))?;
            let name = &ident[..cut];
            if !(2..=3).contains(&name.len()) || !name.chars().all(|c| c.is_ascii_uppercase()) {
                return Err(format!("identifier {ident} in a map for {v2}"));
            }
            other = Some(ident.to_string());
            &ident[cut..]
        }
        None => return Err(format!("identifier {ident} in a map for {v2}")),
    };
    let (sep, number) = rest.split_at(1.min(rest.len()));
    let expected = if kind == MapKind::Segment { "-" } else { "." };
    if sep != expected && !(kind == MapKind::Datatype && sep == "-") {
        return Err(format!("identifier {ident}"));
    }
    let n = number.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| format!("identifier {ident}"))?;
    Ok((Some(n), other))
}

/// `status="finished"` → (`status`, `"finished"`), when the `=` is outside
/// any parentheses.
fn split_assignment(attribute: &str) -> Option<(String, String)> {
    let mut depth = 0i32;
    for (i, c) in attribute.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '=' if depth == 0 => {
                return Some((attribute[..i].trim().to_string(), attribute[i + 1..].trim().to_string()));
            }
            _ => {}
        }
    }
    None
}

fn is_uri(s: &str) -> bool {
    let s = s.trim();
    !s.contains(char::is_whitespace) && (s.starts_with("http://") || s.starts_with("https://") || s.starts_with("urn:"))
}

/// Whether the FHIR Data Type column agrees with R4: the same type in any
/// case, `Reference(X)` for a reference to X, a primitive for `$value`.
fn declared_matches(declared: &str, leaf: &str, path: &Path, r4: &R4) -> bool {
    let declared = declared.trim();
    let target = path.steps.last().and_then(|s| s.reference.as_ref()).map(|r| r.t.as_str());
    if let Some(inner) = declared.strip_prefix("Reference(").and_then(|d| d.strip_suffix(')')) {
        return leaf == "Reference" || inner.split('|').any(|t| Some(t.trim()) == target || t.trim() == leaf);
    }
    // A path ending in a reference target ends, for its row, at the
    // Reference.
    if declared == "Reference" && (target.is_some() || leaf == "Reference") {
        return true;
    }
    if declared.eq_ignore_ascii_case(leaf) || r4.compatible(declared, leaf) && !r4.is_primitive(leaf) {
        return true;
    }
    // A backbone element is declared as its type.
    leaf.contains('.') && declared.eq_ignore_ascii_case("BackboneElement")
}

#[cfg(test)]
mod tests {
    use crate::r4::R4;
    use crate::sheet::parse_sheet;

    const ROW_MAP_HEADER: &str = "HL7 v2,,,,,,Condition (IF True),,,HL7 FHIR,,,,,,,,,Comments\n\
        Sort Order,Identifier,Name,Data Type,Cardinality - Min,Cardinality - Max,Computable ANTLR,\
        Computable FHIRPath,Narrative,FHIR Attribute,,Data Type,Cardinality - Min,Cardinality - Max,\
        Data Type Mapping,Vocabulary Mapping,Assignment,,\n";

    fn r4() -> R4 {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src-tauri/resources/fhir/hl7.fhir.r4.core-4.0.1.json.gz");
        R4::load(&path).unwrap()
    }

    /// OBX-25 as the guide writes it, and as the override corrects it.
    fn obx25(attribute: &str) -> (Vec<Row>, Vec<DroppedRow>) {
        let segment = format!(
            "{ROW_MAP_HEADER}25,OBX-25,Performing Organization Medical Director,XCN,0,1,,,,{attribute},,\
             Reference(PractitionerRole),0,1,XCN[PractitionerRole],,,,\n"
        );
        let datatype = format!("{ROW_MAP_HEADER}2,XCN.2,Family Name,FN,0,1,,,,practitioner(Practitioner.name),,HumanName,0,1,,,,,\n");
        let sheets = vec![
            parse_sheet(MapKind::Segment, "OBX[Observation]", "obx.csv", &segment).unwrap(),
            parse_sheet(MapKind::Datatype, "XCN[PractitionerRole]", "xcn.csv", &datatype).unwrap(),
        ];
        let r4 = r4();
        let catalogue = Catalogue::new(&sheets).unwrap();
        let (dropped, hosts) = (Dropped::new(), BTreeMap::new());
        let segments = Rc::new(["OBX".to_string()].into_iter().collect());
        let mut compiler = Compiler::new(&r4, &catalogue, &dropped, &hosts, segments);
        compiler.compile_all(&sheets);
        let map = compiler.out.segments.remove("OBX[Observation]").unwrap();
        (map.rows, map.dropped)
    }

    /// Rows of an OBX map and an ID[code] map, compiled.
    fn status_rows(rows: &str, datatype_rows: &str) -> Vec<Row> {
        let segment = format!("{ROW_MAP_HEADER}{rows}");
        let datatype = format!("{ROW_MAP_HEADER}{datatype_rows}");
        let vocab = "HL7 v2,,,Condition (IF True),,,HL7 FHIR,,,,,Comments\n\
            Code,Text,Code System,Computable ANTLR,Computable FHIRPath,Narrative,Code,,Display,Code System,,\n\
            F,Final,HL70085,,,,final,,Final,http://hl7.org/fhir/observation-status,,\n";
        let sheets = vec![
            parse_sheet(MapKind::Segment, "OBX[Observation]", "obx.csv", &segment).unwrap(),
            parse_sheet(MapKind::Datatype, "ID[code]", "id.csv", &datatype).unwrap(),
            parse_sheet(MapKind::Vocab, "ObservationResultStatusCodesInterpretation", "v.csv", vocab).unwrap(),
        ];
        let r4 = r4();
        let catalogue = Catalogue::new(&sheets).unwrap();
        let (dropped, hosts) = (Dropped::new(), BTreeMap::new());
        let segments = Rc::new(["OBX".to_string()].into_iter().collect());
        let mut compiler = Compiler::new(&r4, &catalogue, &dropped, &hosts, segments);
        compiler.compile_all(&sheets);
        compiler.out.segments.remove("OBX[Observation]").unwrap().rows
    }

    #[test]
    fn a_value_copied_into_a_required_code_is_checked_at_run_time() {
        let status = "http://hl7.org/fhir/ValueSet/observation-status|4.0.1";
        let rows = status_rows(
            "11,OBX-11,Status,ID,1,1,,,,status,,code,1,1,,,,,\n             11,OBX-11,Status,ID,1,1,,,,status,,code,1,1,,ObservationResultStatusCodesInterpretation,,,\n             11,OBX-11,Status,ID,1,1,,,,status,,code,1,1,,,\"final\",,\n             11,OBX-11,Status,ID,1,1,,,,status,,code,1,1,ID[code],,,,\n             17,OBX-17,Method,CWE,0,1,,,,language,,code,0,1,,,,,\n",
            "1,ID.1,Value,ST,0,1,,,,$value,,code,0,1,,,,,\n",
        );
        let binds: Vec<Option<&str>> = rows.iter().map(|r| r.bind.as_deref()).collect();
        assert_eq!(
            binds,
            [
                Some(status), // copied as it is
                None,         // translated by a concept map
                None,         // a constant
                Some(status), // through a data type map that passes it on
                None,         // Resource.language: a preferred binding
            ]
        );
        // A data type map that translates is a concept map too.
        let rows = status_rows(
            "11,OBX-11,Status,ID,1,1,,,,status,,code,1,1,ID[code],,,,\n",
            "1,ID.1,Value,ST,0,1,,,,$value,,code,0,1,,ObservationResultStatusCodesInterpretation,,,\n",
        );
        assert_eq!(rows[0].bind, None);
    }

    #[test]
    fn a_reference_r4_does_not_allow_drops_the_row() {
        // The data type map names the target of `practitioner`, a
        // Reference(Practitioner): a PractitionerRole there is invalid.
        let (rows, dropped) = obx25("performer[2](PractitionerRole[1].practitioner)");
        assert!(rows.is_empty());
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].why, DropReason::ReferenceTarget);
        assert!(dropped[0].detail.as_deref().unwrap().contains("may reference Practitioner, not PractitionerRole"));
        // Applied to the role itself, the row ships.
        let (rows, dropped) = obx25("performer[2](PractitionerRole[1])");
        assert!(dropped.is_empty(), "{dropped:?}");
        let last = rows[0].t.steps.last().unwrap();
        assert_eq!((last.e.as_str(), last.reference.as_ref().map(|r| (r.t.as_str(), r.n))), ("performer", Some(("PractitionerRole", Some(1)))));
        assert_eq!(rows[0].dt.as_deref(), Some("XCN[PractitionerRole]"));
    }

    use super::*;

    #[test]
    fn map_names_are_compared_without_case_spaces_or_slashes() {
        assert_eq!(normalise_name("Yes/NoIndicator"), normalise_name("YesNoIndicator"));
        assert_eq!(normalise_name("Contact Role"), normalise_name("ContactRole"));
        assert_eq!(normalise_name("CWE[Code]"), normalise_name("CWE[code]"));
        assert_ne!(normalise_name("YesNoIndicator"), normalise_name("YesNoIndicator[AvailabilityStatus]"));
    }

    #[test]
    fn assignments_written_into_the_path() {
        assert_eq!(split_assignment("status=\"finished\""), Some(("status".into(), "\"finished\"".into())));
        assert_eq!(
            split_assignment("participant[5].type.coding.code=\"PART\""),
            Some(("participant[5].type.coding.code".into(), "\"PART\"".into()))
        );
        assert_eq!(split_assignment("identifier[2].value"), None);
    }

    #[test]
    fn row_sources() {
        let row = |ident: &str, sort: &str| {
            let mut r = RawRow::default();
            r.cells.insert(col::IDENTIFIER, ident.into());
            r.cells.insert(col::SORT, sort.into());
            r
        };
        assert_eq!(source_number(MapKind::Segment, "PID", &row("PID-8", "8")), Ok((Some(8), None)));
        assert_eq!(source_number(MapKind::Datatype, "XPN", &row("XPN.15", "15")), Ok((Some(15), None)));
        // RI-1 in RI[Timing]: a dash for the component.
        assert_eq!(source_number(MapKind::Datatype, "RI", &row("RI-1", "1")), Ok((Some(1), None)));
        assert_eq!(source_number(MapKind::Segment, "MSH", &row("MSH", "0")), Ok((None, None)));
        assert_eq!(source_number(MapKind::Segment, "PV1", &row("", "0")), Ok((None, None)));
        // CF[CodeableConcept]'s rows say CWE.n.
        assert_eq!(source_number(MapKind::Datatype, "CF", &row("CWE.3", "3")), Ok((Some(3), Some("CWE.3".into()))));
        // TXA[Provenance] names the segment alone on numbered rows.
        assert!(source_number(MapKind::Segment, "TXA", &row("TXA", "9")).is_err());
        assert!(source_number(MapKind::Segment, "PID", &row("PV1-3", "3")).is_err());
    }
}
