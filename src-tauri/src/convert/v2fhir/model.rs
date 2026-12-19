//! The compiled HL7 v2-to-FHIR mappings, as shipped in
//! `resources/v2-to-fhir/`.
//!
//! The source is the HL7 v2-to-FHIR implementation guide, a set of CSV
//! spreadsheets whose conditions, FHIR paths and assignments are free text.
//! `tools/v2-fhir-importer` reads them, compiles every condition, path and
//! assignment into the trees below, checks each path against the FHIR R4
//! core and writes the result. The runtime only walks these trees; it never
//! parses mapping text, so a mapping that does not make sense fails the
//! import (and is listed in the importer's REPORT.md) instead of failing a
//! conversion on a user's machine.
//!
//! The importer compiles this same file (`#[path]` include), so the two
//! sides cannot drift: what it writes is what this module reads. Keep the
//! file free of anything but `serde` and `std` for that reason.
//!
//! The JSON favours short keys: it is embedded in the binary and a few
//! thousand rows repeat them. Each key is documented on its field.
//!
//! Nothing here is deserialised through `deserialize_any` or an untagged
//! or internally tagged enum: the app's serde_json has
//! `arbitrary_precision`, under which a number read that way arrives as a
//! map and no longer reads as a `u32`.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

/// Version of the layout below. The importer writes it and the loader
/// refuses any other, so a stale data file cannot be read as a new one.
pub const FORMAT: u32 = 1;

fn is_false(b: &bool) -> bool {
    !*b
}

/// Everything the converter needs, for every message it supports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappingSet {
    /// [`FORMAT`] at the time the file was written.
    pub format: u32,
    pub source: Source,
    /// Message maps by structure: `ADT_A01`, `ORU_R01`.
    pub messages: BTreeMap<String, MessageMap>,
    /// Segment maps by name: `PID[Patient]`.
    pub segments: BTreeMap<String, RowMap>,
    /// Data type maps by name: `CX[Identifier]`.
    pub datatypes: BTreeMap<String, RowMap>,
    /// Concept maps by name: `AdministrativeSex`.
    pub vocab: BTreeMap<String, ConceptMap>,
    /// HL7 coding system names (table 0396: `LN`, `SCT`) to FHIR system
    /// URIs. The guide has no such table; this one is BridgeLab's own.
    pub coding_systems: BTreeMap<String, String>,
    /// Trigger events (`ADT^A03`) the guide has no map for, and the map
    /// BridgeLab converts them with instead.
    pub events: BTreeMap<String, EventMap>,
    /// What the converter needs to know about FHIR R4 itself.
    pub fhir: FhirInfo,
}

/// Where the mappings come from, and that they were changed on the way.
/// The licence of the source repository (Apache-2.0) asks for both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// FHIR package id of the guide: `hl7.fhir.uv.v2mappings`.
    pub package: String,
    pub version: String,
    pub repository: String,
    /// The commit the CSV files were read at.
    pub commit: String,
    pub license: String,
    pub modified_by: String,
    /// What was done to the data, in a sentence.
    pub modifications: String,
}

/// A trigger event converted with another event's map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventMap {
    /// The message map to use: `ADT_A01`.
    pub map: String,
    /// Why, for the conversion report.
    pub note: String,
    /// Where the event's own structure orders the map's segments
    /// differently: top-level nodes of the map moved, in order. ADT_A03
    /// sends its OBX after the procedures, where ADT_A01 has them before
    /// the allergies.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<NodeMove>,
}

/// One top-level node of a message structure (a segment id or a group
/// name), moved to just after another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeMove {
    /// `OBSERVATION`.
    pub node: String,
    /// `PROCEDURE`.
    pub after: String,
}

/// The name of a structure node: its segment id or group name.
pub fn node_name(n: &Node) -> &str {
    match n {
        Node::Segment(s) => &s.seg,
        Node::Group(g) => &g.group,
    }
}

/// A structure with `moves` applied to its top level. Fails when a node
/// named is not there exactly once.
pub fn reordered(structure: &[Node], moves: &[NodeMove]) -> Result<Vec<Node>, String> {
    let mut nodes = structure.to_vec();
    let at = |nodes: &[Node], name: &str| -> Result<usize, String> {
        let found: Vec<usize> = nodes.iter().enumerate().filter(|(_, n)| node_name(n) == name).map(|(i, _)| i).collect();
        match found.as_slice() {
            [i] => Ok(*i),
            [] => Err(format!("no top-level node {name}")),
            _ => Err(format!("{name} is at the top level {} times", found.len())),
        }
    };
    for m in moves {
        let node = nodes.remove(at(&nodes, &m.node)?);
        let after = at(&nodes, &m.after)?;
        nodes.insert(after + 1, node);
    }
    Ok(nodes)
}

// ---------------------------------------------------------------------------
// Message maps
// ---------------------------------------------------------------------------

/// One message structure and what each of its segments produces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageMap {
    /// The guide's structure for the message, in order. It is the v2.9
    /// structure with the deprecated segments kept, a superset of what
    /// earlier versions send.
    pub structure: Vec<Node>,
}

/// A segment or a group in a message structure. In JSON, an object with
/// either `seg` or `group`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "NodeRepr", into = "NodeRepr")]
pub enum Node {
    Segment(SegmentNode),
    Group(GroupNode),
}

/// The JSON form of [`Node`]: one flat object, so that reading it needs no
/// buffering (see the module comment).
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    opt: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    rep: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    items: Option<Vec<Node>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rows: Vec<MessageRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    dropped: Vec<DroppedRow>,
}

impl TryFrom<NodeRepr> for Node {
    type Error = String;
    fn try_from(r: NodeRepr) -> Result<Node, String> {
        match (r.seg, r.group) {
            (Some(seg), None) if r.items.is_none() => {
                Ok(Node::Segment(SegmentNode { seg, opt: r.opt, rep: r.rep, follow: r.follow, rows: r.rows, dropped: r.dropped }))
            }
            (None, Some(group)) if r.follow.is_none() && r.rows.is_empty() && r.dropped.is_empty() => {
                Ok(Node::Group(GroupNode { group, opt: r.opt, rep: r.rep, items: r.items.unwrap_or_default() }))
            }
            (seg, group) => Err(format!("a structure node needs a seg or a group with its items (seg {seg:?}, group {group:?})")),
        }
    }
}

impl From<Node> for NodeRepr {
    fn from(n: Node) -> NodeRepr {
        match n {
            Node::Segment(s) => NodeRepr {
                seg: Some(s.seg),
                opt: s.opt,
                rep: s.rep,
                follow: s.follow,
                rows: s.rows,
                dropped: s.dropped,
                ..Default::default()
            },
            Node::Group(g) => NodeRepr { group: Some(g.group), opt: g.opt, rep: g.rep, items: Some(g.items), ..Default::default() },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentNode {
    /// Segment id: `PID`.
    pub seg: String,
    /// May be absent (`[ PD1 ]`).
    pub opt: bool,
    /// May repeat (`{ ROL }`).
    pub rep: bool,
    /// The segment this one must come after, where the same segment id
    /// appears twice in a row of optional positions: the guide's
    /// `ADT_A01:follow:PID.ROL` tells the ROL after PID from the one after
    /// PV1. A positional matcher needs no more than the order; it is kept
    /// for the report.
    pub follow: Option<String>,
    /// What each occurrence of the segment produces, one entry per row of
    /// the guide: the same segment can create several resources.
    pub rows: Vec<MessageRow>,
    /// Rows of the guide not shipped, and why.
    pub dropped: Vec<DroppedRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupNode {
    /// Group name: `NEXT_OF_KIN`.
    pub group: String,
    pub opt: bool,
    pub rep: bool,
    pub items: Vec<Node>,
}

/// One row of a message map: apply a segment map to a resource.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageRow {
    /// Origin: map name and CSV line, `ADT_A01:16`.
    pub o: String,
    /// Computable condition; the row applies only when it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Cond>,
    /// Condition the guide states only in words. A row with one applies
    /// only under an explicit converter policy (on top of `when`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narr: Option<String>,
    /// The resource the row creates or adds to.
    pub res: ResKey,
    /// Where in `res` the segment map applies, when not at its root:
    /// `entity.what(Device)` creates a Device referenced from the
    /// Provenance and fills that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<Path>,
    /// The segment map to apply: `PID[Patient]`.
    pub map: String,
    /// Links set once every resource exists (the guide's References).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<RefAssign>,
}

/// A resource instance as message maps name it: `Patient[1]`.
///
/// The same key within the same group occurrence means the same resource:
/// PID, PD1 and PV1 all write to `Patient[1]`. A key with `each` is a new
/// resource for every occurrence (`Specimen[n]`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResKey {
    /// Resource type.
    pub t: String,
    /// Instance number. A resource the guide writes without one counts as
    /// the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    /// A new instance for each occurrence of the segment.
    #[serde(default, skip_serializing_if = "is_false")]
    pub each: bool,
}

/// `Observation[2].subject.reference = Patient[1].id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefAssign {
    /// The resource written to.
    pub res: ResKey,
    /// Where, within it.
    pub path: Path,
    pub val: RefValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum RefValue {
    /// A reference to another resource of the message. `Bundle` is the
    /// Bundle itself, which is no entry and cannot be referenced.
    Id(ResKey),
    /// A constant: `Provenance[1].entity.role = "source"`.
    Lit(String),
}

// ---------------------------------------------------------------------------
// Segment and data type maps
// ---------------------------------------------------------------------------

/// A segment map (fields of a segment) or a data type map (components of
/// a data type): the same shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RowMap {
    /// The FHIR type the map's paths start from: a resource for a segment
    /// map (`Patient`), a resource, data type, primitive or backbone
    /// element for a data type map (`Identifier`, `uri`,
    /// `MessageHeader.destination`).
    pub host: String,
    pub rows: Vec<Row>,
    /// Rows of the guide not shipped, and why: the converter reports a
    /// value in one of these fields with the reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<DroppedRow>,
}

/// One row: one field or component to one FHIR element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Origin: map name and CSV line, `PID[Patient]:12`.
    pub o: String,
    /// The field (segment map) or component (data type map) read. None for
    /// a row that writes a constant whenever the map applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<u32>,
    /// Computable condition. Without one, a row with a source applies only
    /// when the source is valued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Cond>,
    /// Condition stated only in words (see [`MessageRow::narr`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narr: Option<String>,
    /// When `when` holds, the message cannot be converted
    /// (`IF OBR-25 NOT VALUED ERROR`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub error: bool,
    /// Where the value goes.
    pub t: Path,
    /// Data type map to apply to the value: `CX[Identifier]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dt: Option<String>,
    /// Concept map to translate the value with: `AdministrativeSex`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vocab: Option<String>,
    /// The value to write instead of the source's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<Vec<Part>>,
    /// The row copies the message's value, through no concept map, into a
    /// `code` R4 binds to this value set as `required`. Nothing at import
    /// time keeps the value inside it, so the converter checks it when it
    /// converts, and leaves out a value outside the value set (with a
    /// note) rather than write invalid FHIR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<String>,
}

/// A row of the guide that is not shipped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DroppedRow {
    pub o: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<u32>,
    pub why: DropReason,
    /// The text at fault, for the report: the placeholder, the path, the
    /// condition. For a row an override drops, its reason, which the
    /// converter shows for the field it leaves unconverted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// For a row an override drops, the computable condition it would have
    /// applied under (`OBX-2 = NA`), so that the converter gives its reason
    /// only for the values it was written for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Cond>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DropReason {
    /// The guide proposes an extension it does not define
    /// (`extension??-assigningFacility`) or leaves it to the implementation.
    ExtensionUndefined,
    /// The path is not valid FHIR R4 and could not be corrected.
    InvalidPath,
    /// The value cannot go where the path points (a text into a complex
    /// type, a data type map for another type).
    TypeMismatch,
    /// A Reference made to point at a resource type its R4 definition does
    /// not allow (`PractitionerRole.practitioner` to a PractitionerRole).
    ReferenceTarget,
    /// The condition cannot be evaluated (it refers to an external
    /// registry, or does not parse).
    ConditionNotComputable,
    /// The value is an instruction to the implementer rather than data
    /// (`/to be determined by the implementer/`).
    ImplementerInstruction,
    /// The assignment is an expression the converter does not evaluate.
    AssignmentNotComputable,
    /// The row names a map that does not exist.
    UnresolvedMap,
    /// The row writes into a resource the map was not written for.
    TargetMismatch,
    /// The row's identifier, target or reference cannot be read.
    Malformed,
    /// Removed by a BridgeLab override (the override gives the reason).
    Override,
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

/// A compiled FHIR path, every step checked against FHIR R4.
///
/// A path with no step (and no `$value`, `$this`) is the element the map
/// is being applied to: in a data type map, a row whose own data type map
/// writes into the same element (XAD.1 with SAD[Address], whose rows write
/// `line[1]`, `line[2]`…).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    /// In a data type map, which instance of the element hosting the data
    /// type the row writes to: XPN.15 "Called By" goes to `[2].given`, a
    /// second HumanName from the same XPN. In PL, which of the up to six
    /// Location resources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Index>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    /// `$value`: the primitive the data type map is for, itself.
    #[serde(default, skip_serializing_if = "is_false")]
    pub value: bool,
    /// `$this`: the data type map applies to the resource being built.
    #[serde(default, skip_serializing_if = "is_false")]
    pub this: bool,
}

/// One element of a path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The element's JSON name; for a choice element, with its type
    /// (`valueString`).
    pub e: String,
    /// Which instance: the same number means the same instance (two rows
    /// filling one `identifier[2]`), not a position — no empty slot is
    /// ever written. The numbering belongs to one application of one map,
    /// as the guide numbers per spreadsheet: PID[Patient]'s `extension[1]`
    /// and PD1[Patient]'s, both written to Patient[1], are two Extensions
    /// (REPORT.md lists where maps share numbers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub i: Option<Index>,
    /// The element's FHIR type. A backbone element is named by its path
    /// (`Patient.contact`), the key its element order is listed under in
    /// [`FhirInfo::order`].
    pub ty: String,
    /// The element repeats in R4: a JSON array.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rep: bool,
    /// For one type of a choice element (`valueQuantity`), the element's
    /// name without its type (`value`): an instance holds one type only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    /// The element is a Reference to a resource the row creates (or finds,
    /// with the same slot) and the rest of the path writes into:
    /// `assigner(Organization)`, `diagnosis.condition(Condition.code)`.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<RefTarget>,
}

/// A resource referenced from a path: `Organization`, `Location[2]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefTarget {
    pub t: String,
    /// An explicit instance number. Without one, the resource belongs to
    /// the referencing element instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
}

/// An instance selector: `[2]`, `[each]`, `[1-3]`. In JSON a string in the
/// guide's notation without the brackets: `"2"`, `"each"`, `"1-3"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Index {
    /// The instance with this number.
    Slot(u32),
    /// Every instance: one per repetition of the source
    /// (`component[each].code`).
    Each,
    /// The instances from the first to the last number, inclusive: XAD.1
    /// to `line[1-3]`.
    Range(u32, u32),
}

impl fmt::Display for Index {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Index::Slot(n) => write!(f, "{n}"),
            Index::Each => f.write_str("each"),
            Index::Range(a, b) => write!(f, "{a}-{b}"),
        }
    }
}

impl std::str::FromStr for Index {
    type Err = String;
    fn from_str(s: &str) -> Result<Index, String> {
        let number = |t: &str| t.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| format!("instance {s:?}"));
        match s.split_once('-') {
            _ if s == "each" => Ok(Index::Each),
            Some((a, b)) => {
                let (a, b) = (number(a)?, number(b)?);
                if b < a {
                    return Err(format!("empty range {s:?}"));
                }
                Ok(Index::Range(a, b))
            }
            None => number(s).map(Index::Slot),
        }
    }
}

impl Serialize for Index {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Index {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(de::Error::custom)
    }
}

// ---------------------------------------------------------------------------
// Conditions and values
// ---------------------------------------------------------------------------

/// A compiled condition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Cond {
    And(Vec<Cond>),
    Or(Vec<Cond>),
    Not(Box<Cond>),
    /// The operand has a value (a segment ref without a field: the segment
    /// is present). The HL7 null `""` counts as not valued.
    Valued(Operand),
    Eq(Operand, Operand),
    /// The operand equals one of the values.
    In {
        of: Operand,
        vals: Vec<String>,
    },
    Gt(Operand, Operand),
    Ge(Operand, Operand),
    Lt(Operand, Operand),
    Le(Operand, Operand),
}

/// Something a condition compares.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Operand {
    /// A value read from the message.
    Ref(SrcRef),
    /// A text constant.
    Lit(String),
    /// A number constant.
    Num(u32),
    /// How many repetitions the field has (`LST.COUNT`).
    Count(SrcRef),
    /// How many characters the value has (`LENGTH`).
    Len(SrcRef),
}

/// A place in the v2 message: `PID-11.9`, or, in a data type map, a
/// component of the value being mapped (`XAD.7`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SrcRef {
    /// Segment id. Alone, the segment itself (present or not).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seg: Option<String>,
    /// Data type whose component is meant, in a data type map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dt: Option<String>,
    /// Field number (with `seg`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub f: Option<u32>,
    /// Component number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c: Option<u32>,
    /// Subcomponent number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<u32>,
}

/// One part of an assigned value; several parts are concatenated
/// (`"urn:oid:" + HD.2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Part {
    Lit(String),
    Ref(SrcRef),
    Var(Var),
}

/// Values only the converter knows; the guide writes them as instructions
/// between slashes (`/time of transformation/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Var {
    /// The time of the conversion.
    Now,
    /// A reference to the Device that stands for BridgeLab.
    ConverterDevice,
    /// The canonical URL of the mapping guide.
    IgPolicy,
    /// The original message, base64-encoded (only when asked for).
    SourceBase64,
    /// The FHIR system URI for the HL7 coding system name read, from
    /// [`MappingSet::coding_systems`].
    CodingSystemUri,
}

// ---------------------------------------------------------------------------
// Concept maps
// ---------------------------------------------------------------------------

/// One vocabulary map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConceptMap {
    /// `HL70001|F` (v2 coding system and code) to the codings it
    /// translates to. More than one target means one coding each.
    pub codes: BTreeMap<String, Vec<Coding>>,
    /// Codes (same keys) the guide marks `IF NOT MAPPED ERROR`: a message
    /// carrying one cannot be converted (OBR-25 `Y`, "No order on record
    /// for this test").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coding {
    /// Code.
    pub c: String,
    /// System URI. Absent where the guide gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<String>,
    /// Display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<String>,
}

// ---------------------------------------------------------------------------
// FHIR R4
// ---------------------------------------------------------------------------

/// Facts about FHIR R4 the converter needs, taken from the R4 core the
/// importer checked the paths against.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FhirInfo {
    /// FHIR version of the output: `4.0.1`.
    pub version: String,
    /// The order of the elements of every type and backbone element a
    /// path goes through, as R4 defines it: JSON written in this order
    /// reads like any other FHIR. Choice elements keep their `[x]`.
    pub order: BTreeMap<String, Vec<String>>,
    /// For every type and backbone element in `order`, the elements R4
    /// requires in it (`Observation`: `status`, `code`; `SampledData`:
    /// `origin`, `period`, `dimensions`), when there are any.
    pub required: BTreeMap<String, Vec<String>>,
}

impl MappingSet {
    /// Every map name a message, segment or data type row refers to, with
    /// the kind of map it must be: what a consistency check walks.
    pub fn references(&self) -> Vec<(MapKind, &str, &str)> {
        let mut out = Vec::new();
        fn walk<'a>(nodes: &'a [Node], out: &mut Vec<(MapKind, &'a str, &'a str)>) {
            for node in nodes {
                match node {
                    Node::Segment(s) => {
                        for r in &s.rows {
                            out.push((MapKind::Segment, r.map.as_str(), r.o.as_str()));
                        }
                    }
                    Node::Group(g) => walk(&g.items, out),
                }
            }
        }
        for m in self.messages.values() {
            walk(&m.structure, &mut out);
        }
        for map in self.segments.values().chain(self.datatypes.values()) {
            for r in &map.rows {
                if let Some(dt) = &r.dt {
                    out.push((MapKind::Datatype, dt.as_str(), r.o.as_str()));
                }
                if let Some(v) = &r.vocab {
                    out.push((MapKind::Vocab, v.as_str(), r.o.as_str()));
                }
            }
        }
        out
    }
}

/// The four kinds of map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MapKind {
    Message,
    Segment,
    Datatype,
    Vocab,
}

impl MapKind {
    pub fn label(self) -> &'static str {
        match self {
            MapKind::Message => "message",
            MapKind::Segment => "segment",
            MapKind::Datatype => "datatype",
            MapKind::Vocab => "vocab",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_round_trips_in_its_three_forms() {
        for (index, json) in [
            (Index::Slot(2), "\"2\""),
            (Index::Each, "\"each\""),
            (Index::Range(1, 3), "\"1-3\""),
        ] {
            assert_eq!(serde_json::to_string(&index).unwrap(), json);
            assert_eq!(serde_json::from_str::<Index>(json).unwrap(), index);
        }
        for bad in ["\"all\"", "\"0\"", "\"3-1\"", "\"1-\"", "2"] {
            assert!(serde_json::from_str::<Index>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_condition_reads_as_the_compact_tree() {
        let cond = Cond::In {
            of: Operand::Ref(SrcRef { seg: Some("OBX".into()), f: Some(2), ..Default::default() }),
            vals: vec!["ST".into(), "FT".into()],
        };
        let json = serde_json::to_string(&cond).unwrap();
        assert_eq!(json, r#"{"in":{"of":{"ref":{"seg":"OBX","f":2}},"vals":["ST","FT"]}}"#);
        assert_eq!(serde_json::from_str::<Cond>(&json).unwrap(), cond);
    }

    #[test]
    fn moves_reorder_the_top_level_of_a_structure() {
        let json = r#"[{"seg":"MSH"},{"group":"OBSERVATION","items":[{"seg":"OBX"}]},{"seg":"AL1"},{"group":"PROCEDURE","items":[{"seg":"PR1"}]},{"seg":"GT1"}]"#;
        let nodes: Vec<Node> = serde_json::from_str(json).unwrap();
        let moved = reordered(&nodes, &[NodeMove { node: "OBSERVATION".into(), after: "PROCEDURE".into() }]).unwrap();
        let names: Vec<&str> = moved.iter().map(node_name).collect();
        assert_eq!(names, ["MSH", "AL1", "PROCEDURE", "OBSERVATION", "GT1"]);
        assert_eq!(reordered(&nodes, &[]).unwrap(), nodes);
        let missing = reordered(&nodes, &[NodeMove { node: "ROL".into(), after: "MSH".into() }]).unwrap_err();
        assert!(missing.contains("ROL"), "{missing}");
        let twice: Vec<Node> = serde_json::from_str(r#"[{"seg":"PID"},{"seg":"PV1"},{"seg":"PID"}]"#).unwrap();
        assert!(reordered(&twice, &[NodeMove { node: "PID".into(), after: "PV1".into() }]).is_err());
    }

    #[test]
    fn segment_and_group_nodes_are_told_apart() {
        let json = r#"[{"seg":"PID","rows":[{"o":"X:1","res":{"t":"Patient","n":1},"map":"PID[Patient]"}]},{"group":"VISIT","opt":true,"items":[{"seg":"PV1"}]}]"#;
        let nodes: Vec<Node> = serde_json::from_str(json).unwrap();
        assert!(matches!(&nodes[0], Node::Segment(s) if s.seg == "PID" && !s.opt && s.rows[0].res.n == Some(1)));
        assert!(matches!(&nodes[1], Node::Group(g) if g.group == "VISIT" && g.opt && g.items.len() == 1));
        assert_eq!(serde_json::to_string(&nodes).unwrap(), json);
        for bad in [r#"{"seg":"PID","group":"X"}"#, r#"{"seg":"PID","items":[]}"#, r#"{"group":"X","rows":[{"o":"X:1","res":{"t":"Patient"},"map":"M"}]}"#, r#"{}"#] {
            assert!(serde_json::from_str::<Node>(bad).is_err(), "{bad}");
        }
    }
}
