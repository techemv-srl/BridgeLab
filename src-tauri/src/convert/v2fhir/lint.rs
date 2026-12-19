//! Consistency checks over compiled mappings that the paths alone do not
//! catch. The importer refuses to ship data that fails them, and the app's
//! data tests run them again on what shipped; both compile this one file.
//!
//! - **Slot collisions.** `[n]` names an instance: rows of a map that write
//!   `extension[2]` fill the same Extension. Two rows giving that instance
//!   different constants for the same element (two `url`s), or two
//!   different values for an Extension (`valueCodeableConcept` and
//!   `valueDateTime`), would overwrite each other whenever both apply.
//!   Rows whose conditions cannot both hold (`OBX-2 EQUALS "ED"` against
//!   `OBX-2 EQUALS "RP"`) do not collide, nor do rows under different
//!   narrative conditions ("If in the US…", "If outside the US…"): those
//!   are alternatives a converter policy chooses between.
//! - **A data type map with a constant.** The constant replaces the value
//!   the data type map would read: one of the two is almost always on the
//!   wrong row.
//! - **Single values** ([`single_value_collisions`]): an element that
//!   holds one value (it does not repeat, or a slot of one that does) must
//!   not be written by two rows of a map with different values unless
//!   their conditions cannot both hold. An instance number on an element
//!   that does not repeat names nothing: `value[1]` and `value[2]` are the
//!   same `Identifier.value`.
//! - **Invariants** ([`missing_companions`]): R4 rules between elements of
//!   one data type that the validator does not evaluate: cpt-2 (a
//!   ContactPoint with a value has a system), qty-3 (a Quantity with a
//!   unit code has its system) and att-1 (an Attachment with data has its
//!   content type). Whenever a row writes the first, a row
//!   writes the second.
//! - **Choice types** ([`choice_conflicts`]): rows of a map writing two
//!   types of one choice element (`valueSampledData`, `valueQuantity`) on
//!   one instance must never both apply, an instance holding one type.
//! - **Systems without their value** ([`orphan_systems`]): a row setting a
//!   ContactPoint, Coding or Identifier `system` because a field is valued
//!   needs a row writing that field to the value under the same condition.
//! - **Required elements** ([`missing_required`]): an element a row
//!   creates (a SampledData, a backbone element, an Extension…) gets every
//!   child R4 requires in it from rows that apply whenever it is created.
//! - **Coded components** ([`coded_components`]): a `system` read from a
//!   CWE, CE, CNE or CF reads a component the v2 catalogue names a coding
//!   system, and a `version` one it names a coding system version.
//! - **Systems copied from the code** ([`system_copies`]): a Coding,
//!   Identifier or Quantity `system` is a namespace (a constant, or a value
//!   a concept map or data type map gives), never the field or component
//!   the `code` or `value` beside it is read from.
//! - **Constants** ([`value_findings`]): (a) an Extension's `url` is a
//!   constant absolute URL, and an Extension given a value has a `url`;
//!   (b) a constant `uri`, `url` or `canonical` is an absolute URI, not a
//!   page of the specification, and a `system` is no ValueSet or extension
//!   URL; (c) a
//!   constant `code` has R4's lexical form; (d) one code or identifier
//!   system is spelled one way everywhere; (e) `SampledData.data` is built
//!   from values joined by single spaces.
//! - **OBX value types** ([`obx_value_types`]): an OBX-5 row that fixes
//!   OBX-2 to a v2 type applies the data type map for that type
//!   (`RP[Attachment]` for RP, not `ED[Attachment]`).
//! - **Resource instances** ([`shared_instances`]): in a data type map
//!   making several resources from one value, each is made by one
//!   component; another reading a different one writes there only under a
//!   condition.
//! - **Boolean vocabularies** ([`boolean_vocab_targets`]): a concept map
//!   giving `true` and `false` writes a boolean.
//! - **Links** ([`unlinked_resources`], [`foreign_instances`]): a message
//!   row making a resource R4 requires a link in (a patient, a target)
//!   gives it, and its References write its own instance, not another of
//!   its type.
//! - **Translations into a required code** ([`vocab_systems`]): a concept
//!   map translating into a `code` R4 binds as required gives codes of
//!   that value set's code system only (`mobile` is a ContactPoint use,
//!   not a system).
//! - **Codes that ignore their source** ([`unread_codes`]): a row writing
//!   a constant code because a coded field is there says which of the
//!   field's values it is for.

use std::collections::{BTreeMap, BTreeSet};

use super::model::{Cond, Index, MappingSet, MessageRow, Node, Operand, Part, Path, RefValue, ResKey, Row, RowMap, SrcRef, Step};

/// Two rows that write different things into one instance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlotCollision {
    /// The map the rows are in.
    pub map: String,
    /// The element both write: `extension[2].url`.
    pub element: String,
    /// The two rows' origins.
    pub rows: [String; 2],
    /// What each writes there.
    pub values: [String; 2],
}

/// The same slot number used by two maps that can both apply to one
/// resource instance. The guide scopes `[n]` to its spreadsheet, so these
/// are distinct instances; the converter has to keep each map
/// application's slots apart.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SharedSlot {
    pub resource: String,
    pub element: String,
    pub maps: [String; 2],
    /// The messages where both apply.
    pub messages: Vec<String>,
}

/// Every slot collision within a map.
pub fn slot_collisions(set: &MappingSet) -> Vec<SlotCollision> {
    let mut out = Vec::new();
    for (name, map) in set.segments.iter().chain(set.datatypes.iter()) {
        collisions_in(name, map, &mut out);
    }
    out.sort();
    out
}

fn collisions_in(name: &str, map: &RowMap, out: &mut Vec<SlotCollision>) {
    let writes: Vec<Write> = map.rows.iter().flat_map(writes_of).collect();
    for (i, a) in writes.iter().enumerate() {
        for b in &writes[i + 1..] {
            if a.element != b.element || a.value == b.value || a.row.o == b.row.o {
                continue;
            }
            if exclusive(a.row.when.as_ref(), b.row.when.as_ref()) || alternatives(a.row, b.row) {
                continue;
            }
            out.push(SlotCollision {
                map: name.to_string(),
                element: a.element.clone(),
                rows: [a.row.o.clone(), b.row.o.clone()],
                values: [a.value.clone(), b.value.clone()],
            });
        }
    }
}

/// Rows under different narrative conditions: a policy applies one or the
/// other.
fn alternatives(a: &Row, b: &Row) -> bool {
    matches!((&a.narr, &b.narr), (Some(x), Some(y)) if x != y)
}

/// What one row fixes about one element of a definite instance.
struct Write<'a> {
    row: &'a Row,
    /// The element, with the instance of every step: `extension[2].url`.
    element: String,
    value: String,
}

fn writes_of(row: &Row) -> Vec<Write<'_>> {
    let Some(steps) = rendered(&row.t) else { return Vec::new() };
    let mut out = Vec::new();
    // A constant written to an element of a definite instance. A repeating
    // leaf without an instance number adds an instance instead.
    if let (Some(value), Some(last)) = (constant(row), row.t.steps.last()) {
        if !(last.rep && last.i.is_none()) {
            out.push(Write { row, element: steps.join("."), value: format!("{value:?}") });
        }
    }
    // An Extension holds one value: two rows giving the same Extension
    // instance values of different types are two extensions.
    for (k, step) in row.t.steps.iter().enumerate() {
        if step.ty == "Extension" {
            if let Some(next) = row.t.steps.get(k + 1) {
                if next.e.starts_with("value") {
                    let element = format!("{}.value[x]", steps[..=k].join("."));
                    out.push(Write { row, element, value: next.e.clone() });
                }
            }
        }
    }
    out
}

/// The path's steps with their instances; None for a path over every
/// instance or a range (`[each]`, `[1-3]`), which names no single one.
fn rendered(path: &Path) -> Option<Vec<String>> {
    let mut out = Vec::new();
    match path.at {
        None => {}
        Some(Index::Slot(n)) => out.push(format!("[{n}]")),
        Some(_) => return None,
    }
    for s in &path.steps {
        let mut text = s.e.clone();
        match s.i {
            None => {}
            Some(Index::Slot(n)) => text.push_str(&format!("[{n}]")),
            Some(_) => return None,
        }
        if let Some(r) = &s.reference {
            text.push_str(&format!("({}{})", r.t, r.n.map(|n| format!("[{n}]")).unwrap_or_default()));
        }
        out.push(text);
    }
    Some(out)
}

fn constant(row: &Row) -> Option<&str> {
    match row.set.as_deref() {
        Some([Part::Lit(s)]) => Some(s),
        _ => None,
    }
}

/// Whether two conditions can never both hold, as far as their tests on
/// the same v2 element show. No condition always may hold.
pub fn exclusive(a: Option<&Cond>, b: Option<&Cond>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => excludes(a, b),
        _ => false,
    }
}

fn excludes(a: &Cond, b: &Cond) -> bool {
    // Each condition as alternatives of conjunctions of tests; two
    // conditions exclude each other when every alternative of one meets
    // every alternative of the other with two tests that cannot both hold.
    let (Some(da), Some(db)) = (dnf(a), dnf(b)) else { return false };
    let (da, db) = (satisfiable(da), satisfiable(db));
    da.iter().all(|ta| db.iter().all(|tb| ta.iter().any(|x| tb.iter().any(|y| atoms_exclude(x, y)))))
}

/// The alternatives that can hold: a conjunction with two tests that
/// exclude each other, or tests on one element that no value meets
/// together (`not ISO`, `not UUID`, `in (ISO, UUID)`), is left out.
fn satisfiable(terms: Vec<Vec<&Cond>>) -> Vec<Vec<&Cond>> {
    terms
        .into_iter()
        .filter(|t| !t.iter().enumerate().any(|(i, x)| t[i + 1..].iter().any(|y| atoms_exclude(x, y))))
        .filter(|t| values_meet(t))
        .collect()
}

/// Whether, for every element a conjunction tests, some value meets all
/// its tests: not valued, one of the strings they name, or any other.
fn values_meet(term: &[&Cond]) -> bool {
    let mut by_operand: BTreeMap<String, Vec<BTreeSet<Value>>> = BTreeMap::new();
    for atom in term {
        if let Some((op, allowed)) = values(atom) {
            by_operand.entry(format!("{op:?}")).or_default().push(allowed);
        }
    }
    by_operand.values().all(|tests| {
        let mut candidates = vec![Value::Unvalued, Value::Other];
        for v in tests.iter().flatten() {
            match v {
                Value::Is(x) => candidates.push(Value::Is(x.clone())),
                Value::OtherThan(xs) => candidates.extend(xs.iter().map(|x| Value::Is(x.clone()))),
                _ => {}
            }
        }
        // `Other` stands for a value none of the tests names.
        candidates.iter().any(|c| tests.iter().all(|allowed| allowed.iter().any(|v| admits(v, c))))
    })
}

/// Whether a test's allowed value admits a candidate (`Other`: a value no
/// test names).
fn admits(allowed: &Value, candidate: &Value) -> bool {
    use Value::*;
    match (allowed, candidate) {
        (Unvalued, Unvalued) => true,
        (Is(x), Is(y)) => x == y,
        (Other, Is(_) | Other) => true,
        (OtherThan(xs), Is(y)) => !xs.contains(y),
        (OtherThan(_), Other) => true,
        _ => false,
    }
}

/// The condition that `c` does not hold, negations pushed to the tests.
pub fn negate(c: &Cond) -> Cond {
    match c {
        Cond::And(xs) => Cond::Or(xs.iter().map(negate).collect()),
        Cond::Or(xs) => Cond::And(xs.iter().map(negate).collect()),
        Cond::Not(x) => (**x).clone(),
        other => Cond::Not(Box::new(other.clone())),
    }
}

/// Most alternatives a condition is expanded to; past it, nothing is
/// assumed exclusive.
const DNF_LIMIT: usize = 256;

/// A condition as a disjunction of conjunctions of tests (anything but AND
/// and OR). None when it expands past [`DNF_LIMIT`].
fn dnf(c: &Cond) -> Option<Vec<Vec<&Cond>>> {
    match c {
        Cond::Or(xs) => {
            let mut out = Vec::new();
            for x in xs {
                out.extend(dnf(x)?);
                if out.len() > DNF_LIMIT {
                    return None;
                }
            }
            Some(out)
        }
        Cond::And(xs) => {
            let mut out: Vec<Vec<&Cond>> = vec![Vec::new()];
            for x in xs {
                let terms = dnf(x)?;
                let mut next = Vec::with_capacity(out.len() * terms.len());
                for prefix in &out {
                    for term in &terms {
                        next.push(prefix.iter().chain(term.iter()).copied().collect());
                    }
                }
                if next.len() > DNF_LIMIT {
                    return None;
                }
                out = next;
            }
            Some(out)
        }
        other => Some(vec![vec![other]]),
    }
}

/// Two tests (no AND or OR) that cannot both hold.
fn atoms_exclude(a: &Cond, b: &Cond) -> bool {
    match (a, b) {
        (Cond::Not(x), y) if **x == *y => true,
        (y, Cond::Not(x)) if **x == *y => true,
        _ => match (values(a), values(b)) {
            (Some((ra, va)), Some((rb, vb))) if ra == rb => disjoint(&va, &vb),
            _ => match (range(a), range(b)) {
                (Some((ra, la, ha)), Some((rb, lb, hb))) if ra == rb => ha < lb || hb < la,
                _ => false,
            },
        },
    }
}

/// The numbers a comparison with a constant lets its operand take
/// (`OBX-5 LST.COUNT GREATER THAN 1`: 2 and up), inclusive.
fn range(c: &Cond) -> Option<(&Operand, i64, i64)> {
    let (op, n, lo, hi) = match c {
        Cond::Eq(op, Operand::Num(n)) => (op, *n as i64, 0, 0),
        Cond::Gt(op, Operand::Num(n)) => (op, *n as i64, 1, i64::MAX),
        Cond::Ge(op, Operand::Num(n)) => (op, *n as i64, 0, i64::MAX),
        Cond::Lt(op, Operand::Num(n)) => (op, *n as i64, i64::MIN, -1),
        Cond::Le(op, Operand::Num(n)) => (op, *n as i64, i64::MIN, 0),
        _ => return None,
    };
    Some((op, n.saturating_add(lo), n.saturating_add(hi)))
}

/// The values a test lets its operand take, as a set over the strings it
/// names plus `None` for "not valued" and "any other value": (operand,
/// allowed). Tests on anything but one reference give None.
fn values(c: &Cond) -> Option<(&Operand, BTreeSet<Value>)> {
    match c {
        Cond::Eq(r @ Operand::Ref(_), Operand::Lit(x)) => Some((r, [Value::Is(x.clone())].into())),
        Cond::In { of: r @ Operand::Ref(_), vals } => Some((r, vals.iter().map(|v| Value::Is(v.clone())).collect())),
        Cond::Valued(r @ Operand::Ref(_)) => Some((r, [Value::Other].into())),
        Cond::Not(inner) => match &**inner {
            // Not equal to x: unvalued, or any value but x.
            Cond::Eq(r @ Operand::Ref(_), Operand::Lit(x)) => {
                Some((r, [Value::Unvalued, Value::OtherThan(vec![x.clone()])].into()))
            }
            Cond::In { of: r @ Operand::Ref(_), vals } => Some((r, [Value::Unvalued, Value::OtherThan(vals.clone())].into())),
            Cond::Valued(r @ Operand::Ref(_)) => Some((r, [Value::Unvalued].into())),
            _ => None,
        },
        _ => None,
    }
}

/// One kind of value a test admits. `Other` (valued) overlaps every value;
/// `OtherThan(xs)` overlaps every value but the ones listed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Value {
    Unvalued,
    Is(String),
    Other,
    OtherThan(Vec<String>),
}

/// No value one test admits is admitted by the other.
fn disjoint(a: &BTreeSet<Value>, b: &BTreeSet<Value>) -> bool {
    a.iter().all(|x| b.iter().all(|y| !overlaps(x, y)))
}

fn overlaps(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Unvalued, Unvalued) => true,
        (Unvalued, _) | (_, Unvalued) => false,
        (Is(x), Is(y)) => x == y,
        (Other, _) | (_, Other) => true,
        (Is(x), OtherThan(xs)) | (OtherThan(xs), Is(x)) => !xs.contains(x),
        (OtherThan(_), OtherThan(_)) => true,
    }
}

/// Rows that apply a data type map and also carry a constant: the constant
/// replaces the value the map would read, so one of the two is misplaced.
pub fn datatype_with_constant(set: &MappingSet) -> Vec<String> {
    datatype_with_constant_in(set.segments.values().chain(set.datatypes.values()))
}

fn datatype_with_constant_in<'a>(maps: impl Iterator<Item = &'a RowMap>) -> Vec<String> {
    let mut out: Vec<String> =
        maps.flat_map(|m| m.rows.iter()).filter(|r| r.dt.is_some() && r.set.is_some()).map(|r| r.o.clone()).collect();
    out.sort();
    out
}

/// Slot numbers two segment maps use on one resource instance of a message
/// (same resource key, applied at its root, under conditions that can both
/// hold). Not collisions — the guide scopes `[n]` to a spreadsheet — but
/// the converter must keep the instances apart.
pub fn shared_slots(set: &MappingSet) -> Vec<SharedSlot> {
    fn walk<'a>(nodes: &'a [Node], f: &mut dyn FnMut(&'a MessageRow)) {
        for n in nodes {
            match n {
                Node::Segment(s) => s.rows.iter().for_each(&mut *f),
                Node::Group(g) => walk(&g.items, f),
            }
        }
    }
    let slots_of = |map: &str| -> BTreeSet<String> {
        set.segments[map]
            .rows
            .iter()
            .filter_map(|r| rendered(&r.t))
            .filter_map(|steps| {
                let k = steps.iter().position(|s| s.ends_with(']'))?;
                Some(steps[..=k].join("."))
            })
            .collect()
    };
    let mut found: BTreeMap<(String, String, [String; 2]), BTreeSet<String>> = BTreeMap::new();
    for (message, m) in &set.messages {
        let mut by_resource: BTreeMap<(String, u32), Vec<&MessageRow>> = BTreeMap::new();
        walk(&m.structure, &mut |row| {
            if let (Some(n), false, None) = (row.res.n, row.res.each, &row.via) {
                by_resource.entry((row.res.t.clone(), n)).or_default().push(row);
            }
        });
        for ((t, n), rows) in by_resource {
            for (i, a) in rows.iter().enumerate() {
                for b in &rows[i + 1..] {
                    if a.map == b.map || exclusive(a.when.as_ref(), b.when.as_ref()) {
                        continue;
                    }
                    let mut maps = [a.map.clone(), b.map.clone()];
                    maps.sort();
                    for slot in slots_of(&maps[0]).intersection(&slots_of(&maps[1])) {
                        found.entry((format!("{t}[{n}]"), slot.clone(), maps.clone())).or_default().insert(message.clone());
                    }
                }
            }
        }
    }
    found
        .into_iter()
        .map(|((resource, element, maps), messages)| SharedSlot { resource, element, maps, messages: messages.into_iter().collect() })
        .collect()
}

/// When a row writes something: its condition, and, for a row copying its
/// source, that the source is valued — FHIR has no empty values, so an
/// empty source writes nothing. A row without a condition writes only
/// what is there. None: always.
fn effective(row: &Row, map: &str, segment_map: bool) -> Option<Cond> {
    let Some(own) = own_source(row, map, segment_map) else { return row.when.clone() };
    let valued = Cond::Valued(Operand::Ref(own));
    match (&row.when, row.set.is_none()) {
        (None, _) => Some(valued),
        (Some(c), true) => Some(Cond::And(vec![c.clone(), valued])),
        (Some(c), false) => Some(c.clone()),
    }
}

/// The field (segment map) or component (data type map) a row is on.
fn own_source(row: &Row, map: &str, segment_map: bool) -> Option<SrcRef> {
    let src = row.src?;
    let name = map.split('[').next().unwrap_or(map).to_string();
    Some(if segment_map {
        SrcRef { seg: Some(name), f: Some(src), ..Default::default() }
    } else {
        SrcRef { dt: Some(name), c: Some(src), ..Default::default() }
    })
}

/// The row maps with whether each is a segment map.
fn row_maps(set: &MappingSet) -> impl Iterator<Item = (&String, &RowMap, bool)> {
    set.segments.iter().map(|(n, m)| (n, m, true)).chain(set.datatypes.iter().map(|(n, m)| (n, m, false)))
}

/// The R4 invariants between two elements of one data type that the
/// importer enforces: (type, element written, element it requires,
/// invariant).
pub const COMPANIONS: &[(&str, &str, &str, &str)] = &[
    ("ContactPoint", "value", "system", "cpt-2: a system is required if a value is provided"),
    ("Quantity", "code", "system", "qty-3: if a code for the unit is present, the system shall also be present"),
    ("Attachment", "data", "contentType", "att-1: if the Attachment has data, it shall have a contentType"),
];

/// A row writing an element whose companion no row writes under the same
/// condition.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MissingCompanion {
    pub row: String,
    /// The element written: `value`.
    pub element: String,
    /// The one it requires: `system`.
    pub requires: String,
    pub invariant: String,
}

/// Every row writing the first element of a [`COMPANIONS`] pair on an
/// instance where, under some condition it applies in, no row writes the
/// second.
pub fn missing_companions(set: &MappingSet) -> Vec<MissingCompanion> {
    let mut out = Vec::new();
    for (name, map, segment_map) in row_maps(set) {
        // The instance a row's last element belongs to, and that element,
        // where the instance is of a type the table names.
        let owner = |row: &Row| -> Option<(String, String, &'static str)> {
            let steps = &row.t.steps;
            let last = steps.last()?;
            let (parent_ty, key) = if steps.len() >= 2 {
                let p = &steps[steps.len() - 2];
                (p.ty.as_str(), loose(&row.t, steps.len() - 2))
            } else {
                (map.host.as_str(), loose_at(&row.t))
            };
            let ty = COMPANIONS.iter().map(|c| c.0).find(|t| *t == parent_ty)?;
            Some((key, last.e.clone(), ty))
        };
        for row in &map.rows {
            let Some((key, element, ty)) = owner(row) else { continue };
            for (_, first, second, invariant) in COMPANIONS.iter().filter(|c| c.0 == ty && c.1 == element) {
                // A companion under a narrative condition applies only under
                // a policy, so it counts only for a row under the same one.
                let companions: Vec<Option<Cond>> = map
                    .rows
                    .iter()
                    .filter(|r| owner(r).is_some_and(|(k, e, _)| k == key && e == *second))
                    .filter(|r| r.narr.is_none() || r.narr == row.narr)
                    .map(|r| effective(r, name, segment_map))
                    .collect();
                // Missing unless a companion always applies, or the row
                // cannot apply while none of them does (no companion at all:
                // an empty AND, which always holds).
                let missing = !companions.iter().any(Option::is_none) && {
                    let none_applies = Cond::And(companions.iter().flatten().map(negate).collect());
                    !exclusive(effective(row, name, segment_map).as_ref(), Some(&none_applies))
                };
                if missing {
                    out.push(MissingCompanion {
                        row: row.o.clone(),
                        element: format!("{ty}.{first}"),
                        requires: format!("{ty}.{second}"),
                        invariant: invariant.to_string(),
                    });
                }
            }
        }
    }
    out.sort();
    out
}

/// Two rows writing different values into one single-valued element.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SingleValueCollision {
    pub map: String,
    /// The element, instance numbers of elements that repeat only.
    pub element: String,
    pub rows: [String; 2],
    /// What each writes: a constant, or its source and maps.
    pub values: [String; 2],
}

/// The element a row writes, with the instance numbers that mean
/// something: on elements that repeat. None for a path over every
/// instance or a range.
fn element_key(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    match path.at {
        None => {}
        Some(Index::Slot(n)) => parts.push(format!("[{n}]")),
        Some(_) => return None,
    }
    for s in &path.steps {
        let mut text = s.e.clone();
        match s.i {
            Some(Index::Slot(n)) if s.rep => text.push_str(&format!("[{n}]")),
            Some(Index::Each | Index::Range(..)) => return None,
            _ => {}
        }
        if let Some(r) = &s.reference {
            text.push_str(&format!("({}{})", r.t, r.n.map(|n| format!("[{n}]")).unwrap_or_default()));
        }
        parts.push(text);
    }
    Some(parts.join("."))
}

/// What a row writes, for comparing two rows writing one element.
fn written(row: &Row) -> String {
    match &row.set {
        Some(parts) => parts
            .iter()
            .map(|p| match p {
                Part::Lit(s) => format!("{s:?}"),
                Part::Ref(r) => format!("{r:?}"),
                Part::Var(v) => format!("{v:?}"),
            })
            .collect::<Vec<_>>()
            .join(" + "),
        None => format!(
            "source {}{}{}",
            row.src.map(|s| s.to_string()).unwrap_or_default(),
            row.dt.as_deref().map(|d| format!(" via {d}")).unwrap_or_default(),
            row.vocab.as_deref().map(|v| format!(" by {v}")).unwrap_or_default()
        ),
    }
}

/// Every pair of rows of a map writing different values into an element
/// that holds one (a primitive that does not repeat, or a slot of one that
/// does) under conditions that can both hold. A complex element filled by
/// two data type maps is left out: they fill different parts of it
/// (OBX-5's value and OBX-6's unit of one Quantity).
pub fn single_value_collisions(set: &MappingSet) -> Vec<SingleValueCollision> {
    let mut out = Vec::new();
    for (name, map, segment_map) in row_maps(set) {
        let mut writes: Vec<(String, String, &Row, Option<Cond>)> = Vec::new();
        for row in &map.rows {
            let Some(last) = row.t.steps.last() else { continue };
            let primitive = last.ty.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && !last.ty.contains('.');
            let single = !last.rep || matches!(last.i, Some(Index::Slot(_)));
            if !primitive || !single {
                continue;
            }
            let Some(key) = element_key(&row.t) else { continue };
            writes.push((key, written(row), row, effective(row, name, segment_map)));
        }
        for (i, (ka, va, ra, ca)) in writes.iter().enumerate() {
            for (kb, vb, rb, cb) in &writes[i + 1..] {
                if ka != kb || va == vb || exclusive(ca.as_ref(), cb.as_ref()) || alternatives(ra, rb) {
                    continue;
                }
                out.push(SingleValueCollision {
                    map: name.clone(),
                    element: ka.clone(),
                    rows: [ra.o.clone(), rb.o.clone()],
                    values: [va.clone(), vb.clone()],
                });
            }
        }
    }
    out.sort();
    out
}

/// Two types of one choice element written to one instance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChoiceConflict {
    pub map: String,
    /// The choice element: `valueQuantity[1]`'s is `value[x]`.
    pub element: String,
    pub rows: [String; 2],
    pub types: [String; 2],
}

/// Every pair of rows of a map writing two types of one choice element on
/// one instance under conditions that can both hold.
pub fn choice_conflicts(set: &MappingSet) -> Vec<ChoiceConflict> {
    let mut out = Vec::new();
    for (name, map, segment_map) in row_maps(set) {
        let mut writes: Vec<(String, &str, &Row, Option<Cond>)> = Vec::new();
        for row in &map.rows {
            for (k, step) in row.t.steps.iter().enumerate() {
                if let Some(base) = &step.x {
                    let parent = if k == 0 { loose_at(&row.t) } else { format!("{}.", loose(&row.t, k - 1)) };
                    writes.push((format!("{parent}{base}[x]"), step.e.as_str(), row, effective(row, name, segment_map)));
                }
            }
        }
        for (i, (ea, ta, ra, ca)) in writes.iter().enumerate() {
            for (eb, tb, rb, cb) in &writes[i + 1..] {
                if ea != eb || ta == tb || ra.o == rb.o || exclusive(ca.as_ref(), cb.as_ref()) || alternatives(ra, rb) {
                    continue;
                }
                out.push(ChoiceConflict {
                    map: name.clone(),
                    element: ea.clone(),
                    rows: [ra.o.clone(), rb.o.clone()],
                    types: [ta.to_string(), tb.to_string()],
                });
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The `[n].` a data type map row's path starts with, if any.
fn loose_at(path: &Path) -> String {
    path.at.map(|at| format!("[{at}].")).unwrap_or_default()
}

/// A system set because a field is valued, with nothing writing that field
/// to the value under the same condition.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OrphanSystem {
    /// The row setting the system.
    pub row: String,
    /// The value it lacks: `value`, `code`.
    pub element: String,
    /// The field or component the condition says is valued.
    pub source: u32,
    /// The rows writing that source to the value, none under the system's
    /// condition.
    pub value_rows: Vec<String>,
}

/// Rows setting a ContactPoint, Coding or Identifier `system` under a
/// condition that requires a field to be valued, where rows write that
/// field to the value but none whenever the system is set (`XTN.3` empty
/// and `XTN.4` valued gives system email; the value row read XTN.4 only for
/// `XTN.3` Internet or X.400).
pub fn orphan_systems(set: &MappingSet) -> Vec<OrphanSystem> {
    let mut out = Vec::new();
    for (name, map, segment_map) in row_maps(set) {
        let v2 = name.split('[').next().unwrap_or(name);
        for row in &map.rows {
            let steps = &row.t.steps;
            let Some(last) = steps.last() else { continue };
            let parent_ty = if steps.len() >= 2 { steps[steps.len() - 2].ty.as_str() } else { map.host.as_str() };
            let value_element = match (last.e.as_str(), parent_ty) {
                ("system", "ContactPoint" | "Identifier") => "value",
                ("system", "Coding") => "code",
                _ => continue,
            };
            let Some(condition) = effective(row, name, segment_map) else { continue };
            let parent = if steps.len() >= 2 { loose(&row.t, steps.len() - 2) } else { loose_at(&row.t) };
            let value_path = if steps.len() >= 2 { format!("{parent}.{value_element}") } else { format!("{parent}{value_element}") };
            // The fields the condition says are valued.
            for source in valued_sources(&condition, v2, segment_map) {
                let readers: Vec<&Row> = map
                    .rows
                    .iter()
                    .filter(|r| r.src == Some(source) && r.t.steps.len() == steps.len() && rendered_all(&r.t) == value_path)
                    .collect();
                if readers.is_empty() {
                    continue;
                }
                let covered = readers.iter().any(|r| match effective(r, name, segment_map) {
                    None => true,
                    Some(c) => implies(&condition, &c),
                });
                if !covered {
                    out.push(OrphanSystem {
                        row: row.o.clone(),
                        element: value_path.clone(),
                        source,
                        value_rows: readers.iter().map(|r| r.o.clone()).collect(),
                    });
                }
            }
        }
    }
    out.sort();
    out
}

/// The whole path, every instance spelled out.
fn rendered_all(path: &Path) -> String {
    match path.steps.len() {
        0 => loose_at(path),
        n => loose(path, n - 1),
    }
}

/// A row creating an element without a child R4 requires in it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MissingRequired {
    /// The row creating the element.
    pub row: String,
    /// The element, as the map's paths name it: `valueSampledData`.
    pub element: String,
    /// Its type: `SampledData`, `Observation.component`.
    pub ty: String,
    /// The required child no row writes whenever the element is created.
    pub child: String,
}

/// Every element a row of a segment or data type map creates (one it
/// writes into, or one it applies a data type map to) whose type or
/// backbone element R4 gives a child with min 1 (`fhir.required`), where,
/// under some condition the row applies in, no row writes that child: a
/// row of the same map writing it on the same instance, a data type map
/// applied to the instance that writes it whatever the value holds, or a
/// reference every message applying the map sets. A field the v2 standard
/// requires (OBX-3) counts as sent: a message without it is not valid v2,
/// which BridgeLab's validator reports. A Reference's own target is
/// another resource, which the converter completes as a resource.
pub fn missing_required(set: &MappingSet, v2: &V2Names) -> Vec<MissingRequired> {
    let from_messages = message_ref_paths(set);
    let mut out = BTreeSet::new();
    for (name, map, segment_map) in row_maps(set) {
        let refs = from_messages.get(name.as_str()).map(Vec::as_slice).unwrap_or_default();
        for row in &map.rows {
            let steps = &row.t.steps;
            for (k, step) in steps.iter().enumerate() {
                let creates = k + 1 < steps.len() || row.dt.is_some();
                if !creates || step.reference.is_some() {
                    continue;
                }
                let Some(required) = set.fhir.required.get(&step.ty) else { continue };
                let key = instance_key(&row.t, k);
                for child in required {
                    if !required_written(set, v2, map, name, segment_map, row, k, &key, child, refs) {
                        out.insert(MissingRequired {
                            row: row.o.clone(),
                            element: rendered_all(&Path { steps: steps[..=k].to_vec(), ..row.t.clone() }),
                            ty: step.ty.clone(),
                            child: child.clone(),
                        });
                    }
                }
            }
        }
    }
    out.into_iter().collect()
}

/// Whether `child` of the instance `row` creates at step `k` is written
/// whenever `row` applies.
#[allow(clippy::too_many_arguments)]
fn required_written(
    set: &MappingSet,
    v2: &V2Names,
    map: &RowMap,
    name: &str,
    segment_map: bool,
    row: &Row,
    k: usize,
    key: &str,
    child: &str,
    refs: &[Path],
) -> bool {
    if refs.iter().any(|p| p.steps.len() > k + 1 && instance_key(p, k) == key && names_child(&p.steps[k + 1], child)) {
        return true;
    }
    let same_policy = |w: &Row| w.narr.is_none() || w.narr == row.narr;
    // A row copying a field v2 requires, with no condition, always applies.
    let segment = name.split('[').next().unwrap_or(name);
    let when = |w: &Row| {
        let sent = segment_map && w.when.is_none() && w.src.is_some_and(|f| v2.required_fields.contains(&(segment.to_string(), f)));
        if sent {
            None
        } else {
            effective(w, name, segment_map)
        }
    };
    let mut writers = Vec::new();
    for w in map.rows.iter().filter(|w| same_policy(w)) {
        let ws = &w.t.steps;
        // A row writing the child, or applying to the instance a data type
        // map that writes it.
        let writes = (ws.len() > k + 1 && instance_key(&w.t, k) == key && names_child(&ws[k + 1], child))
            || (ws.len() == k + 1 && instance_key(&w.t, k) == key && w.dt.as_deref().is_some_and(|d| writes_whenever_valued(set, d, child)));
        if writes {
            writers.push(when(w));
        }
    }
    if writers.iter().any(Option::is_none) {
        return true;
    }
    // Written unless the row can apply while none of the writers does (no
    // writer at all: an empty AND, which always holds).
    let none_applies = Cond::And(writers.iter().flatten().map(negate).collect());
    exclusive(effective(row, name, segment_map).as_ref(), Some(&none_applies))
}

/// Whether a data type map writes `child` of its host whenever the value
/// it is applied to holds anything: its rows writing the child leave no
/// case uncovered in which one of the components it reads is valued.
fn writes_whenever_valued(set: &MappingSet, map: &str, child: &str) -> bool {
    let Some(m) = set.datatypes.get(map) else { return false };
    let v2 = map.split('[').next().unwrap_or(map);
    let writers: Vec<Option<Cond>> = m
        .rows
        .iter()
        .filter(|r| r.narr.is_none() && r.t.at.is_none() && r.t.steps.first().is_some_and(|s| names_child(s, child)))
        .map(|r| effective(r, map, false))
        .collect();
    if writers.is_empty() {
        return false;
    }
    if writers.iter().any(Option::is_none) {
        return true;
    }
    let components: BTreeSet<u32> = m.rows.iter().filter_map(|r| r.src).collect();
    let valued = Cond::Or(
        components
            .into_iter()
            .map(|c| Cond::Valued(Operand::Ref(SrcRef { dt: Some(v2.to_string()), c: Some(c), ..Default::default() })))
            .collect(),
    );
    let none_applies = Cond::And(writers.iter().flatten().map(negate).collect());
    exclusive(Some(&valued), Some(&none_applies))
}

/// Whether a step writes the element R4 names `child` (`value[x]`: any of
/// its types).
fn names_child(step: &Step, child: &str) -> bool {
    match child.strip_suffix("[x]") {
        Some(base) => step.x.as_deref() == Some(base),
        None => step.e == child,
    }
}

/// The instance a path names at step `k`: an instance number counts only
/// on an element that repeats (`source[1]` and `source` are one
/// MessageHeader.source).
fn instance_key(path: &Path, k: usize) -> String {
    let mut parts: Vec<String> = path.at.map(|a| format!("[{a}]")).into_iter().collect();
    for s in &path.steps[..=k] {
        let mut text = s.e.clone();
        if let (true, Some(i)) = (s.rep, s.i) {
            text.push_str(&format!("[{i}]"));
        }
        if let Some(r) = &s.reference {
            text.push_str(&format!("({}{})", r.t, r.n.map(|n| format!("[{n}]")).unwrap_or_default()));
        }
        parts.push(text);
    }
    parts.join(".")
}

/// For each segment map, the paths in its own resource that every message
/// row applying it (at the resource's root) sets as a reference: what the
/// map's rows need not write themselves. A map some row applies with none
/// is absent.
fn message_ref_paths(set: &MappingSet) -> BTreeMap<&str, Vec<Path>> {
    fn walk<'a>(nodes: &'a [Node], f: &mut dyn FnMut(&'a MessageRow)) {
        for n in nodes {
            match n {
                Node::Segment(s) => s.rows.iter().for_each(&mut *f),
                Node::Group(g) => walk(&g.items, f),
            }
        }
    }
    let mut seen: BTreeMap<&str, Option<Vec<Path>>> = BTreeMap::new();
    for m in set.messages.values() {
        walk(&m.structure, &mut |row| {
            let own: Vec<Path> =
                if row.via.is_some() { Vec::new() } else { row.refs.iter().filter(|r| r.res == row.res).map(|r| r.path.clone()).collect() };
            let entry = seen.entry(row.map.as_str()).or_insert_with(|| Some(own.clone()));
            if let Some(kept) = entry {
                kept.retain(|p| own.contains(p));
            }
        });
    }
    seen.into_iter().filter_map(|(k, v)| v.filter(|v| !v.is_empty()).map(|v| (k, v))).collect()
}

/// What a check needs from the v2 catalogue: the names of the coded types'
/// components and the data type of every field.
#[derive(Debug, Clone, Default)]
pub struct V2Names {
    /// (`CWE`, 3) → `Name of Coding System`.
    pub components: BTreeMap<(String, u32), String>,
    /// (`OBX`, 5) → `CWE`.
    pub fields: BTreeMap<(String, u32), String>,
    /// The fields the v2 standard requires (`OBX-3`).
    pub required_fields: BTreeSet<(String, u32)>,
}

/// The coded types whose components [`coded_components`] checks.
pub const CODED_TYPES: &[&str] = &["CWE", "CE", "CNE", "CF"];

/// A `system` or `version` read from a component of a coded type that
/// names something else.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CodedComponent {
    pub row: String,
    /// `system`, `version`.
    pub element: String,
    /// `CWE.13`.
    pub component: String,
    /// The catalogue's name for it.
    pub name: String,
}

/// Rows writing a `system` (of a Coding, Identifier or Quantity) or a
/// Coding's `version` from a component of a CWE, CE, CNE or CF whose
/// catalogue name is not a coding system (`Name of Coding System`,
/// `Coding System OID`…) or, for a version, a coding system version
/// (`Coding System Version ID`…): CWE.13 is the second alternate coding
/// system's version, not its name.
pub fn coded_components(set: &MappingSet, v2: &V2Names) -> Vec<CodedComponent> {
    let mut out = Vec::new();
    for (name, map, segment_map) in row_maps(set) {
        let v2_type = name.split('[').next().unwrap_or(name);
        for row in &map.rows {
            let steps = &row.t.steps;
            let Some(last) = steps.last() else { continue };
            let parent = if steps.len() >= 2 { steps[steps.len() - 2].ty.as_str() } else { map.host.as_str() };
            let wants_system = match (last.e.as_str(), parent) {
                ("system", "Coding" | "Identifier" | "Quantity") => true,
                ("version", "Coding") => false,
                _ => continue,
            };
            // The components read: the row's own, in a coded type's map, or
            // those its assignment names.
            let mut read: Vec<(String, u32)> = Vec::new();
            if row.set.is_none() && !segment_map {
                read.extend(row.src.map(|c| (v2_type.to_string(), c)));
            }
            for part in row.set.iter().flatten() {
                let Part::Ref(r) = part else { continue };
                match (&r.seg, &r.dt, r.f, r.c) {
                    (_, Some(dt), _, Some(c)) => read.push((dt.clone(), c)),
                    (Some(seg), None, Some(f), Some(c)) => {
                        read.extend(v2.fields.get(&(seg.clone(), f)).map(|t| (t.clone(), c)));
                    }
                    _ => {}
                }
            }
            for (ty, c) in read {
                if !CODED_TYPES.contains(&ty.as_str()) {
                    continue;
                }
                let Some(component) = v2.components.get(&(ty.clone(), c)) else { continue };
                let fits = if wants_system { names_coding_system(component) } else { component.contains("Coding System Version") };
                if !fits {
                    out.push(CodedComponent { row: row.o.clone(), element: last.e.clone(), component: format!("{ty}.{c}"), name: component.clone() });
                }
            }
        }
    }
    out.sort();
    out
}

/// A component naming a coding system: its name or OID, not its version.
fn names_coding_system(component: &str) -> bool {
    component.contains("Coding System") && !component.contains("Version")
}

/// A `system` read from the field or component its code or value is read
/// from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SystemCopy {
    /// The row writing the system.
    pub row: String,
    /// Its element: `category[1].coding.system`.
    pub element: String,
    /// The row writing the code or value from the same source.
    pub sibling: String,
    /// What that row writes: `code`, `value`.
    pub sibling_element: String,
    /// That source: `OBX-29`, `CWE.1`.
    pub source: String,
}

/// Rows writing a Coding, Identifier or Quantity `system` from the field or
/// component that a row writes, on the same instance and under a condition
/// that can hold with it, to the `code` or `value`: the system would be the
/// code itself (OBX-29's observation type was both the code and the system
/// of the category). A system mapped through a concept map is a value the
/// map gives, not a copy, and is left out; a ContactPoint's system is a code
/// of its own.
pub fn system_copies(set: &MappingSet) -> Vec<SystemCopy> {
    // The instance a row's last element belongs to, that element and the
    // instance's type.
    fn instance<'a>(row: &'a Row, host: &'a str) -> Option<(String, &'a str, &'a str)> {
        let steps = &row.t.steps;
        let last = steps.last()?;
        Some(if steps.len() >= 2 {
            (loose(&row.t, steps.len() - 2), last.e.as_str(), steps[steps.len() - 2].ty.as_str())
        } else {
            (loose_at(&row.t), last.e.as_str(), host)
        })
    }
    let mut out = Vec::new();
    for (name, map, segment_map) in row_maps(set) {
        for row in map.rows.iter().filter(|r| r.vocab.is_none()) {
            let Some((key, element, ty)) = instance(row, &map.host) else { continue };
            if element != "system" || !matches!(ty, "Coding" | "Identifier" | "Quantity") {
                continue;
            }
            let fed = sources(row, name, segment_map);
            for sibling in &map.rows {
                let Some((k, sibling_element, _)) = instance(sibling, &map.host) else { continue };
                if k != key
                    || !matches!(sibling_element, "code" | "value")
                    || alternatives(row, sibling)
                    || exclusive(effective(row, name, segment_map).as_ref(), effective(sibling, name, segment_map).as_ref())
                {
                    continue;
                }
                let theirs = sources(sibling, name, segment_map);
                if let Some(shared) = fed.iter().find(|a| theirs.iter().any(|b| overlap(a, b))) {
                    out.push(SystemCopy {
                        row: row.o.clone(),
                        element: rendered_all(&row.t),
                        sibling: sibling.o.clone(),
                        sibling_element: sibling_element.to_string(),
                        source: source_text(shared),
                    });
                }
            }
        }
    }
    out.sort();
    out
}

/// The message parts a row writes into its element: its own field or
/// component when it copies it, else the ones its assignment reads.
fn sources(row: &Row, map: &str, segment_map: bool) -> Vec<SrcRef> {
    match &row.set {
        None => own_source(row, map, segment_map).into_iter().collect(),
        Some(parts) => parts
            .iter()
            .filter_map(|p| match p {
                Part::Ref(r) => Some(r.clone()),
                _ => None,
            })
            .collect(),
    }
}

/// Whether two references can read the same value: one field or component,
/// or a field and one of its components.
fn overlap(a: &SrcRef, b: &SrcRef) -> bool {
    let within = |x: Option<u32>, y: Option<u32>| x.is_none() || y.is_none() || x == y;
    a.seg == b.seg && a.dt == b.dt && a.f == b.f && within(a.c, b.c) && within(a.s, b.s)
}

/// `OBX-29`, `OBX-29.1`, `CWE.1`.
fn source_text(r: &SrcRef) -> String {
    let mut out = match (&r.seg, r.f) {
        (Some(seg), Some(f)) => format!("{seg}-{f}"),
        (Some(seg), None) => seg.clone(),
        _ => r.dt.clone().unwrap_or_default(),
    };
    for n in [r.c, r.s].into_iter().flatten() {
        out.push_str(&format!(".{n}"));
    }
    out
}

/// The map's own fields or components a condition requires to be valued
/// (its top-level conjuncts).
fn valued_sources(c: &Cond, v2: &str, segment_map: bool) -> Vec<u32> {
    fn flat(c: &Cond) -> Vec<&Cond> {
        match c {
            Cond::And(xs) => xs.iter().flat_map(flat).collect(),
            other => vec![other],
        }
    }
    let conjuncts = flat(c);
    conjuncts
        .into_iter()
        .filter_map(|c| match c {
            Cond::Valued(Operand::Ref(r)) if r.s.is_none() => {
                if segment_map && r.seg.as_deref() == Some(v2) && r.c.is_none() {
                    r.f
                } else if !segment_map && r.dt.as_deref() == Some(v2) {
                    r.c
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

/// Whether `c` holding means `d` holds, as far as tests on the same v2
/// element show. False when it cannot tell.
pub fn implies(c: &Cond, d: &Cond) -> bool {
    match (c, d) {
        (_, Cond::And(ys)) => ys.iter().all(|y| implies(c, y)),
        (_, Cond::Or(ys)) if ys.iter().any(|y| implies(c, y)) => true,
        (Cond::Or(xs), _) => xs.iter().all(|x| implies(x, d)),
        (Cond::And(xs), _) => xs.iter().any(|x| implies(x, d)),
        _ if c == d => true,
        _ => match (values(c), values(d)) {
            (Some((rc, vc)), Some((rd, vd))) if rc == rd => vc.iter().all(|x| vd.iter().any(|y| within(x, y))),
            _ => false,
        },
    }
}

/// Every value `a` admits is admitted by `b`.
fn within(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Unvalued, Unvalued) => true,
        (Unvalued, _) | (_, Unvalued) => false,
        (_, Other) => true,
        (Is(x), Is(y)) => x == y,
        (Is(x), OtherThan(ys)) => !ys.contains(x),
        (OtherThan(xs), OtherThan(ys)) => ys.iter().all(|y| xs.contains(y)),
        _ => false,
    }
}

/// An OBX-5 row that fixes OBX-2 to one type but applies another type's
/// data type map.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ValueTypeMismatch {
    pub row: String,
    /// The types OBX-2 is fixed to.
    pub obx2: Vec<String>,
    /// The data type map applied.
    pub map: String,
}

/// OBX-5's data type is OBX-2: a row of an OBX map that reads OBX-5 under a
/// condition fixing OBX-2 must apply a data type map for that type.
pub fn obx_value_types(set: &MappingSet) -> Vec<ValueTypeMismatch> {
    let obx2 = Operand::Ref(SrcRef { seg: Some("OBX".into()), f: Some(2), ..Default::default() });
    let mut out = Vec::new();
    for (name, map) in &set.segments {
        if !name.starts_with("OBX[") {
            continue;
        }
        for row in &map.rows {
            let (Some(5), Some(dt), Some(when)) = (row.src, row.dt.as_deref(), row.when.as_ref()) else { continue };
            let conjuncts: Vec<&Cond> = match when {
                Cond::And(xs) => xs.iter().collect(),
                other => vec![other],
            };
            let fixed: Option<Vec<String>> = conjuncts.iter().find_map(|c| match c {
                Cond::Eq(of, Operand::Lit(x)) if *of == obx2 => Some(vec![x.clone()]),
                Cond::In { of, vals } if *of == obx2 => Some(vals.clone()),
                _ => None,
            });
            let Some(types) = fixed else { continue };
            let dt_type = dt.split('[').next().unwrap_or(dt);
            if !types.iter().any(|t| t == dt_type) {
                out.push(ValueTypeMismatch { row: row.o.clone(), obx2: types, map: dt.to_string() });
            }
        }
    }
    out.sort();
    out
}

/// The four checks on constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValueCheck {
    /// (a) Extension URLs.
    ExtensionUrl,
    /// (b) URIs.
    Uri,
    /// (c) Codes.
    Code,
    /// (d) One spelling per system.
    SystemSpelling,
    /// (e) SampledData values joined by spaces.
    SampledData,
}

impl ValueCheck {
    pub const ALL: [ValueCheck; 5] =
        [ValueCheck::ExtensionUrl, ValueCheck::Uri, ValueCheck::Code, ValueCheck::SystemSpelling, ValueCheck::SampledData];

    pub fn label(self) -> &'static str {
        match self {
            ValueCheck::ExtensionUrl => "Extension.url is a constant absolute URL, and every Extension given a value has one",
            ValueCheck::Uri => "constant uri, url and canonical values are absolute URIs, not pages of the specification, and no system is a ValueSet or an extension's URL",
            ValueCheck::Code => "constant codes have R4's lexical form",
            ValueCheck::SystemSpelling => "each code or identifier system is spelled the same everywhere",
            ValueCheck::SampledData => "SampledData.data is built from values joined by single spaces",
        }
    }
}

/// A constant that fails a check.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ValueFinding {
    pub check: ValueCheck,
    /// The row (`map:line`), concept map entry or table entry.
    pub origin: String,
    pub detail: String,
}

/// What is wrong with a constant for an element of type `uri`, `url` or
/// `canonical`, if anything. `system`: the element is a code or
/// identifier system.
pub fn uri_problem(value: &str, system: bool) -> Option<String> {
    if value != value.trim() {
        return Some("whitespace around it".into());
    }
    if value.contains(char::is_whitespace) {
        return Some("whitespace inside".into());
    }
    if let Some(c) = value.chars().find(|c| matches!(c, '\\' | '"' | '<' | '>' | '{' | '}' | '|' | '^' | '`')) {
        return Some(format!("{c:?}, which a URI cannot hold"));
    }
    let Some((scheme, rest)) = value.split_once(':') else {
        return Some("not absolute (no scheme)".into());
    };
    let scheme_ok = scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !scheme_ok || rest.is_empty() {
        return Some("not absolute (no scheme)".into());
    }
    if matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        let host = rest.strip_prefix("//").map(|r| r.split('/').next().unwrap_or(""));
        if host.is_none_or(str::is_empty) {
            return Some("an http URL without a host".into());
        }
    }
    if value.ends_with(['.', ',', ';', ')']) {
        return Some("trailing punctuation".into());
    }
    // HL7's canonical URLs (http://hl7.org/fhir/…, http://terminology.hl7.org/…)
    // are http: in https they name no extension or code system a receiver knows.
    if let Some(rest) = value.strip_prefix("https://") {
        let host = rest.split(['/', ':']).next().unwrap_or("");
        if host == "hl7.org" || host.ends_with(".hl7.org") {
            return Some("an HL7 canonical URL in https, which is http".into());
        }
    }
    if value.contains("hl7.org/fhir/") && (value.ends_with(".html") || value.contains(".html#")) {
        return Some("a page of the specification, not a canonical URL".into());
    }
    if system && value.contains("/ValueSet/") {
        return Some("a ValueSet used as a code system".into());
    }
    // An extension's own URL is no code system either (OBX-30's sub-type
    // codes were given observation-structure-type as their system).
    if system && value.contains("/StructureDefinition/") {
        return Some("a StructureDefinition (an extension's URL) used as a code system".into());
    }
    None
}

/// What is wrong with a constant `code`, if anything: R4 allows no
/// whitespace but single spaces between words.
pub fn code_problem(value: &str) -> Option<String> {
    if value.is_empty() {
        return Some("empty".into());
    }
    if value != value.trim() {
        return Some("whitespace around it".into());
    }
    if value.contains("  ") || value.contains(|c: char| c.is_whitespace() && c != ' ') {
        return Some("whitespace other than single spaces".into());
    }
    None
}

/// Spellings of one system that differ only by trailing punctuation, case
/// or http/https compare equal under this key.
fn system_key(value: &str) -> String {
    let v = value.trim().trim_end_matches(['.', ',', ';', ')', '/']).to_ascii_lowercase();
    match v.strip_prefix("https://") {
        Some(rest) => format!("http://{rest}"),
        None => v,
    }
}

/// What an element is, for the checks on the constants written to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Plain,
    /// The `system` of a Coding or Identifier.
    System,
    /// The `url` of an Extension: absolute.
    ExtensionUrl,
    /// The `url` of an Extension inside another: the name of its slice
    /// (`value`, `species`), which R4 allows instead of a URL.
    NestedExtensionUrl,
    /// `Reference.type`: a URL relative to
    /// `http://hl7.org/fhir/StructureDefinition/`, so a resource type name.
    ReferenceType,
}

/// A constant assigned somewhere, with what it is assigned to.
struct Constant<'a> {
    origin: String,
    value: &'a str,
    /// The FHIR type of the element.
    ty: String,
    role: Role,
}

fn leaf_info(path: &Path, host: &str) -> Option<(String, Role)> {
    match path.steps.as_slice() {
        [] if path.value => Some((host.to_string(), Role::Plain)),
        [] => None,
        steps => {
            let n = steps.len();
            let last = &steps[n - 1];
            let ty_at = |k: Option<usize>| k.map(|k| steps[k].ty.as_str()).unwrap_or(host);
            let parent_ty = ty_at(n.checked_sub(2));
            let role = match (last.e.as_str(), parent_ty) {
                ("system", "Coding" | "Identifier") => Role::System,
                ("url", "Extension") if ty_at(n.checked_sub(3)) == "Extension" && n >= 3 => Role::NestedExtensionUrl,
                ("url", "Extension") => Role::ExtensionUrl,
                ("type", "Reference") => Role::ReferenceType,
                _ => Role::Plain,
            };
            Some((last.ty.clone(), role))
        }
    }
}

/// Run checks (a) to (d) over the constants of the mappings.
pub fn value_findings(set: &MappingSet) -> Vec<ValueFinding> {
    let mut out = Vec::new();
    let mut constants: Vec<Constant> = Vec::new();
    let push = |out: &mut Vec<ValueFinding>, check, origin: &str, detail: String| {
        out.push(ValueFinding { check, origin: origin.to_string(), detail });
    };

    // Rows of segment and data type maps.
    for map in set.segments.values().chain(set.datatypes.values()) {
        let mut with_url: BTreeSet<String> = BTreeSet::new();
        let mut with_value: BTreeMap<String, &str> = BTreeMap::new();
        for row in &map.rows {
            // (a) An Extension's url and value, per Extension instance.
            for (k, step) in row.t.steps.iter().enumerate() {
                if step.ty != "Extension" {
                    continue;
                }
                let Some(next) = row.t.steps.get(k + 1) else { continue };
                let key = loose(&row.t, k);
                if next.e == "url" && k + 2 == row.t.steps.len() {
                    with_url.insert(key.clone());
                    if !matches!(row.set.as_deref(), Some([Part::Lit(_)])) {
                        let what = if row.set.is_none() { "reads its value from the message" } else { "is computed" };
                        push(&mut out, ValueCheck::ExtensionUrl, &row.o, format!("{key}.url {what}"));
                    }
                } else if next.e.starts_with("value") {
                    with_value.entry(key).or_insert(&row.o);
                }
            }
            // (e) R4's SampledData.data is decimals (or E, U, L) separated
            // by single spaces: a concatenation building it joins with " ".
            let n = row.t.steps.len();
            let sampled = n >= 2 && row.t.steps[n - 1].e == "data" && row.t.steps[n - 2].ty == "SampledData"
                || n == 1 && row.t.steps[0].e == "data" && map.host == "SampledData";
            if let (true, Some(parts)) = (sampled, row.set.as_deref()) {
                if let Some(Part::Lit(sep)) = parts.iter().find(|p| matches!(p, Part::Lit(s) if s != " ")) {
                    push(&mut out, ValueCheck::SampledData, &row.o, format!("joined with {sep:?}"));
                }
            }
            let Some([Part::Lit(value)]) = row.set.as_deref() else { continue };
            let Some((ty, role)) = leaf_info(&row.t, &map.host) else { continue };
            constants.push(Constant { origin: row.o.clone(), value, ty, role });
        }
        for (key, origin) in with_value {
            if !with_url.contains(&key) {
                push(&mut out, ValueCheck::ExtensionUrl, origin, format!("{key} has a value but no url"));
            }
        }
    }

    // Constants of the References column.
    let mut ref_constants: Vec<(String, &str, String, Role)> = Vec::new();
    for m in set.messages.values() {
        fn walk<'a>(nodes: &'a [Node], f: &mut dyn FnMut(&'a MessageRow)) {
            for n in nodes {
                match n {
                    Node::Segment(s) => s.rows.iter().for_each(&mut *f),
                    Node::Group(g) => walk(&g.items, f),
                }
            }
        }
        walk(&m.structure, &mut |row| {
            for r in &row.refs {
                if let RefValue::Lit(v) = &r.val {
                    if let Some((ty, role)) = leaf_info(&r.path, &r.res.t) {
                        ref_constants.push((row.o.clone(), v.as_str(), ty, role));
                    }
                }
            }
        });
    }

    let mut systems: Vec<(String, &str)> = Vec::new();
    let check_value = |out: &mut Vec<ValueFinding>, origin: &str, value: &str, ty: &str, role: Role| {
        let finding = |check, p: String| ValueFinding { check, origin: origin.into(), detail: format!("{value:?}: {p}") };
        if role == Role::ExtensionUrl {
            if let Some(p) = uri_problem(value, false) {
                out.push(finding(ValueCheck::ExtensionUrl, p));
            }
        } else if role == Role::NestedExtensionUrl {
            if let Some(p) = code_problem(value).or_else(|| value.contains(' ').then(|| "a space in a slice name".into())) {
                out.push(finding(ValueCheck::ExtensionUrl, p));
            }
        } else if role == Role::ReferenceType && value.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            if !value.chars().all(|c| c.is_ascii_alphanumeric()) {
                out.push(finding(ValueCheck::Uri, "not a resource type name".into()));
            }
        } else if matches!(ty, "uri" | "url" | "canonical") {
            if let Some(p) = uri_problem(value, role == Role::System) {
                out.push(ValueFinding { check: ValueCheck::Uri, origin: origin.into(), detail: format!("{value:?}: {p}") });
            }
        } else if ty == "code" {
            if let Some(p) = code_problem(value) {
                out.push(ValueFinding { check: ValueCheck::Code, origin: origin.into(), detail: format!("{value:?}: {p}") });
            }
        }
    };
    for c in &constants {
        check_value(&mut out, &c.origin, c.value, &c.ty, c.role);
        if c.role == Role::System {
            systems.push((c.origin.clone(), c.value));
        }
    }
    for (origin, value, ty, role) in &ref_constants {
        check_value(&mut out, origin, value, ty, *role);
        if *role == Role::System {
            systems.push((origin.clone(), value));
        }
    }
    // Concept maps: their codes are codes, their systems Coding.systems.
    for (name, map) in &set.vocab {
        for (key, codings) in &map.codes {
            for c in codings {
                let origin = format!("{name} {key}");
                check_value(&mut out, &origin, &c.c, "code", Role::Plain);
                if let Some(s) = &c.s {
                    check_value(&mut out, &origin, s, "uri", Role::System);
                    systems.push((origin, s.as_str()));
                }
            }
        }
    }
    for (name, uri) in &set.coding_systems {
        let origin = format!("coding_systems {name}");
        check_value(&mut out, &origin, uri, "uri", Role::System);
        systems.push((origin, uri.as_str()));
    }

    // (d) One spelling per system.
    let mut by_key: BTreeMap<String, BTreeMap<&str, Vec<String>>> = BTreeMap::new();
    for (origin, value) in systems {
        by_key.entry(system_key(value)).or_default().entry(value).or_default().push(origin);
    }
    for spellings in by_key.values() {
        if spellings.len() > 1 {
            let list: Vec<String> = spellings.iter().map(|(v, origins)| format!("{v:?} ({})", origins.join(", "))).collect();
            let first = spellings.values().next().and_then(|o| o.first()).cloned().unwrap_or_default();
            out.push(ValueFinding { check: ValueCheck::SystemSpelling, origin: first, detail: list.join(" / ") });
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The path up to step `k`, every instance spelled out (`[each]` too):
/// rows that write one Extension share it.
fn loose(path: &Path, k: usize) -> String {
    let mut parts = Vec::new();
    if let Some(at) = path.at {
        parts.push(format!("[{at}]"));
    }
    for s in &path.steps[..=k] {
        parts.push(step_text(s));
    }
    parts.join(".")
}

fn step_text(s: &Step) -> String {
    let mut text = s.e.clone();
    if let Some(i) = s.i {
        text.push_str(&format!("[{i}]"));
    }
    if let Some(r) = &s.reference {
        text.push_str(&format!("({}{})", r.t, r.n.map(|n| format!("[{n}]")).unwrap_or_default()));
    }
    text
}

/// The elements by which a resource is about the patient (or what it
/// records), which only a message row's References can give.
pub const LINKS: &[&str] = &["subject", "patient", "beneficiary", "target"];

/// A message row whose resource R4 requires a link the row never gives.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnlinkedResource {
    /// The message row: `ADT_A05:59`.
    pub row: String,
    /// `Coverage[1]`.
    pub resource: String,
    /// `beneficiary`.
    pub element: String,
}

/// A message row that writes, in its References, an instance of its own
/// resource type other than its own (the row making Provenance[4] linking
/// Provenance[1]): the guide named its own resource without the number.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ForeignInstance {
    pub row: String,
    pub own: String,
    pub written: String,
}

fn key_label(k: &ResKey) -> String {
    if k.each {
        format!("{}[n]", k.t)
    } else {
        format!("{}[{}]", k.t, k.n.unwrap_or(1))
    }
}

fn message_rows(set: &MappingSet) -> Vec<&MessageRow> {
    fn go<'a>(nodes: &'a [Node], out: &mut Vec<&'a MessageRow>) {
        for n in nodes {
            match n {
                Node::Segment(s) => out.extend(s.rows.iter()),
                Node::Group(g) => go(&g.items, out),
            }
        }
    }
    let mut out = Vec::new();
    for m in set.messages.values() {
        go(&m.structure, &mut out);
    }
    out
}

/// Every message row making a resource R4 requires a link in
/// ([`LINKS`]: AllergyIntolerance.patient, Coverage.beneficiary,
/// Provenance.target) that neither its segment map nor its References
/// give: the resource could never be valid.
pub fn unlinked_resources(set: &MappingSet) -> Vec<UnlinkedResource> {
    let mut out = Vec::new();
    for row in message_rows(set) {
        if row.via.is_some() {
            continue;
        }
        let Some(required) = set.fhir.required.get(&row.res.t) else { continue };
        let by_map = |e: &str| {
            set.segments.get(&row.map).is_some_and(|m| m.rows.iter().any(|r| r.t.steps.first().is_some_and(|s| s.e == e)))
        };
        let by_refs = |e: &str| row.refs.iter().any(|r| r.res == row.res && r.path.steps.first().is_some_and(|s| s.e == e));
        for e in required.iter().filter(|e| LINKS.contains(&e.as_str())) {
            if !by_map(e) && !by_refs(e) {
                out.push(UnlinkedResource { row: row.o.clone(), resource: key_label(&row.res), element: e.clone() });
            }
        }
    }
    out.sort();
    out
}

/// Every message row writing, in its References, another instance of its
/// own resource type.
pub fn foreign_instances(set: &MappingSet) -> Vec<ForeignInstance> {
    let mut out = Vec::new();
    for row in message_rows(set) {
        for r in &row.refs {
            if r.res.t == row.res.t && r.res != row.res {
                out.push(ForeignInstance { row: row.o.clone(), own: key_label(&row.res), written: key_label(&r.res) });
            }
        }
    }
    out.sort();
    out
}

/// In a data type map making several resources from one value (PL's six
/// Location levels, `[1]` to `[6]`), a resource written unconditionally by
/// rows reading different components: the second component alone makes
/// the resource (PL.9's description made a bed Location of a PL without a
/// bed, which the Encounter then pointed at).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SharedInstance {
    pub map: String,
    pub instance: u32,
    /// The components writing it unconditionally.
    pub components: Vec<u32>,
}

/// Every [`SharedInstance`]; `is_resource` tells a resource type from a
/// data type (HD[Identifier]'s two Identifiers are values of one element,
/// filled by several components on purpose).
pub fn shared_instances(set: &MappingSet, is_resource: &dyn Fn(&str) -> bool) -> Vec<SharedInstance> {
    let mut out = Vec::new();
    for (name, map) in &set.datatypes {
        if !is_resource(&map.host) {
            continue;
        }
        let mut writers: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for row in &map.rows {
            if let (Some(Index::Slot(n)), Some(src), None, None) = (row.t.at, row.src, &row.when, &row.narr) {
                writers.entry(n).or_default().insert(src);
            }
        }
        for (instance, components) in writers {
            if components.len() > 1 {
                out.push(SharedInstance { map: name.clone(), instance, components: components.into_iter().collect() });
            }
        }
    }
    out
}

/// A row translating through a concept map whose codes are `true` and
/// `false` (YesNoIndicator) into an element that is no boolean: PV2-22's
/// visit protection made a security label "false".
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct VocabTarget {
    pub row: String,
    pub vocab: String,
    /// The FHIR type of the element written.
    pub ty: String,
}

/// Every [`VocabTarget`].
pub fn boolean_vocab_targets(set: &MappingSet) -> Vec<VocabTarget> {
    let booleans = |name: &str| {
        set.vocab.get(name).is_some_and(|m| !m.codes.is_empty() && m.codes.values().flatten().all(|c| c.c == "true" || c.c == "false"))
    };
    let mut out = Vec::new();
    for map in set.segments.values().chain(set.datatypes.values()) {
        for row in &map.rows {
            let Some(v) = row.vocab.as_deref().filter(|v| booleans(v)) else { continue };
            let ty = match row.t.steps.last() {
                Some(s) => s.ty.clone(),
                None => map.host.clone(),
            };
            if ty != "boolean" {
                out.push(VocabTarget { row: row.o.clone(), vocab: v.to_string(), ty });
            }
        }
    }
    out.sort();
    out
}

/// A concept map translation that a row writes into a `code` R4 binds as
/// required to a value set of other codes: TelecommunicationEquipmentType
/// sending CP to `mobile` of contact-point-use, written into
/// `ContactPoint.system`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct VocabSystem {
    pub row: String,
    pub vocab: String,
    /// The v2 code translated (`HL70202|CP`).
    pub key: String,
    /// The FHIR code and system it translates to.
    pub code: String,
    pub system: String,
    /// The code system of the element's required value set.
    pub expected: String,
}

/// The code system of a required value set of the FHIR core: R4 names a
/// core value set of one code system after it (`ValueSet/contact-point-
/// system` holds the codes of `http://hl7.org/fhir/contact-point-system`).
/// None for a value set this rule does not cover.
pub fn core_value_set_system(value_set: &str) -> Option<String> {
    let url = value_set.split('|').next().unwrap_or(value_set);
    let id = url.strip_prefix("http://hl7.org/fhir/ValueSet/")?;
    (!id.is_empty() && !id.contains('/')).then(|| format!("http://hl7.org/fhir/{id}"))
}

/// Every [`VocabSystem`]: for each row translating through a concept map
/// into a `code` with a required binding (`binding_of` gives the value set
/// of the path's last element from a map's host), every translation of the
/// concept map must be a code of that value set's code system. A value
/// set [`core_value_set_system`] cannot name the system of is a finding
/// too, so that a new kind of binding is looked at before it ships.
pub fn vocab_systems(set: &MappingSet, binding_of: &dyn Fn(&str, &Path) -> Option<String>) -> Vec<VocabSystem> {
    let mut out = Vec::new();
    for (_, map, _) in row_maps(set) {
        for row in &map.rows {
            let Some(vocab) = row.vocab.as_deref() else { continue };
            if row.t.this || row.t.steps.last().is_none_or(|s| s.ty != "code") {
                continue;
            }
            let Some(value_set) = binding_of(&map.host, &row.t) else { continue };
            let expected = core_value_set_system(&value_set);
            let Some(concepts) = set.vocab.get(vocab) else { continue };
            for (key, codings) in &concepts.codes {
                for c in codings {
                    let system = c.s.clone().unwrap_or_default();
                    if expected.as_deref() != Some(system.as_str()) {
                        out.push(VocabSystem {
                            row: row.o.clone(),
                            vocab: vocab.to_string(),
                            key: key.clone(),
                            code: c.c.clone(),
                            system,
                            expected: expected.clone().unwrap_or_else(|| format!("(unknown for {value_set})")),
                        });
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A row writing a constant code because a coded field is valued, whatever
/// its value: DG1-21 (Diagnosis Action Code) made every diagnosis
/// entered-in-error, where only `D` (delete) means so.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnreadCode {
    pub row: String,
    /// `DG1-21`.
    pub field: String,
    /// Its v2 data type.
    pub v2_type: String,
    /// The code written.
    pub code: String,
}

/// The v2 types that carry a code.
const CODE_TYPES: &[&str] = &["ID", "IS", "CWE", "CE", "CNE", "CF"];

/// Every [`UnreadCode`]: a segment map row that writes only a constant into
/// a `code`, reading a field of a coded type, must say which values it is
/// for: its condition compares the field's value, or tests the field is
/// valued (the value does not matter: ORC-1 makes any ServiceRequest an
/// order) or not.
pub fn unread_codes(set: &MappingSet, v2: &V2Names) -> Vec<UnreadCode> {
    fn about(c: &Cond, seg: &str, f: u32) -> bool {
        let is_field = |o: &Operand| matches!(o, Operand::Ref(r) if r.seg.as_deref() == Some(seg) && r.f == Some(f));
        match c {
            Cond::And(cs) | Cond::Or(cs) => cs.iter().any(|c| about(c, seg, f)),
            Cond::Not(c) => about(c, seg, f),
            Cond::Valued(o) => is_field(o),
            Cond::In { of, .. } => is_field(of),
            Cond::Eq(a, b) | Cond::Gt(a, b) | Cond::Ge(a, b) | Cond::Lt(a, b) | Cond::Le(a, b) => is_field(a) || is_field(b),
        }
    }
    let mut out = Vec::new();
    for (name, map) in &set.segments {
        let seg = name.split('[').next().unwrap_or(name);
        for row in &map.rows {
            let (Some(f), Some(parts)) = (row.src, &row.set) else { continue };
            let [Part::Lit(code)] = parts.as_slice() else { continue };
            if row.t.steps.last().is_none_or(|s| s.ty != "code") {
                continue;
            }
            let Some(ty) = v2.fields.get(&(seg.to_string(), f)) else { continue };
            if !CODE_TYPES.contains(&ty.as_str()) || row.when.as_ref().is_some_and(|w| about(w, seg, f)) {
                continue;
            }
            out.push(UnreadCode { row: row.o.clone(), field: format!("{seg}-{f}"), v2_type: ty.clone(), code: code.clone() });
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::super::model::{SrcRef, Step};
    use super::*;

    fn obx(f: u32) -> Operand {
        Operand::Ref(SrcRef { seg: Some("OBX".into()), f: Some(f), ..Default::default() })
    }

    fn eq(f: u32, v: &str) -> Cond {
        Cond::Eq(obx(f), Operand::Lit(v.into()))
    }

    fn not(c: Cond) -> Cond {
        Cond::Not(Box::new(c))
    }

    fn code_row(o: &str, src: u32, path: &str, set: Option<&str>, when: Option<Cond>) -> Row {
        let steps = path
            .split('.')
            .map(|e| Step { e: e.into(), i: None, ty: if e == "system" || e == "code" || e == "use" { "code".into() } else { "CodeableConcept".into() }, rep: false, x: None, reference: None })
            .collect();
        Row {
            o: o.into(),
            src: Some(src),
            when,
            narr: None,
            error: false,
            t: Path { steps, ..Default::default() },
            dt: None,
            vocab: None,
            set: set.map(|v| vec![Part::Lit(v.into())]),
            bind: None,
        }
    }

    fn segment_set(segments: Vec<(&str, &str, Vec<Row>)>) -> MappingSet {
        let mut set: MappingSet = serde_json::from_str(
            r#"{"format":1,"source":{"package":"p","version":"1","repository":"r","commit":"c","license":"l","modified_by":"m","modifications":"x"},
            "messages":{},"segments":{},"datatypes":{},"vocab":{},"coding_systems":{},"events":{},"fhir":{"version":"4.0.1","order":{},"required":{}}}"#,
        )
        .unwrap();
        for (name, host, rows) in segments {
            set.segments.insert(name.into(), RowMap { host: host.into(), rows, dropped: Vec::new() });
        }
        set
    }

    #[test]
    fn a_constant_code_says_which_values_of_its_coded_source_it_is_for() {
        let dg1 = |f: u32| Operand::Ref(SrcRef { seg: Some("DG1".into()), f: Some(f), ..Default::default() });
        let mut v2 = V2Names::default();
        v2.fields.insert(("DG1".into(), 21), "ID".into());
        v2.fields.insert(("DG1".into(), 19), "DTM".into());
        let unread = code_row("DG1[Condition]:26", 21, "verificationStatus.coding.code", Some("entered-in-error"), None);
        let compared = code_row("DG1[Condition]:26", 21, "verificationStatus.coding.code", Some("entered-in-error"), Some(Cond::Eq(dg1(21), Operand::Lit("D".into()))));
        let any_value = code_row("DG1[Condition]:26", 21, "verificationStatus.coding.code", Some("entered-in-error"), Some(Cond::Valued(dg1(21))));
        let not_coded = code_row("DG1[Condition]:22", 19, "verificationStatus.coding.code", Some("x"), None);
        let found = unread_codes(&segment_set(vec![("DG1[Condition]", "Condition", vec![unread, not_coded.clone()])]), &v2);
        assert_eq!(found.iter().map(|u| (u.row.as_str(), u.field.as_str())).collect::<Vec<_>>(), [("DG1[Condition]:26", "DG1-21")]);
        assert_eq!(unread_codes(&segment_set(vec![("DG1[Condition]", "Condition", vec![compared, any_value, not_coded])]), &v2), vec![]);
    }

    #[test]
    fn a_translation_into_a_required_code_stays_in_its_value_set() {
        let mut set = segment_set(vec![("XTN", "ContactPoint", vec![Row { vocab: Some("Equipment".into()), set: None, ..code_row("XTN:6", 3, "system", None, None) }])]);
        let codes = |cs: &[(&str, &str, &str)]| super::super::model::ConceptMap {
            codes: cs.iter().map(|(k, c, s)| (k.to_string(), vec![Coding { c: c.to_string(), s: Some(s.to_string()), d: None }])).collect(),
            errors: Vec::new(),
        };
        let binding = |_: &str, p: &Path| (p.steps.last().map(|s| s.e.as_str()) == Some("system")).then(|| "http://hl7.org/fhir/ValueSet/contact-point-system|4.0.1".to_string());
        set.vocab.insert(
            "Equipment".into(),
            codes(&[("HL70202|PH", "phone", "http://hl7.org/fhir/contact-point-system"), ("HL70202|CP", "mobile", "http://hl7.org/fhir/contact-point-use")]),
        );
        let found = vocab_systems(&set, &binding);
        assert_eq!(found.iter().map(|v| (v.key.as_str(), v.code.as_str())).collect::<Vec<_>>(), [("HL70202|CP", "mobile")]);
        assert_eq!(found[0].expected, "http://hl7.org/fhir/contact-point-system");
        set.vocab.insert("Equipment".into(), codes(&[("HL70202|CP", "phone", "http://hl7.org/fhir/contact-point-system")]));
        assert_eq!(vocab_systems(&set, &binding), vec![]);
    }

    #[test]
    fn conditions_that_cannot_both_hold() {
        let x = |a: Cond, b: Cond| exclusive(Some(&a), Some(&b));
        assert!(x(eq(2, "ED"), eq(2, "RP")));
        assert!(!x(eq(2, "ED"), eq(2, "ED")));
        assert!(x(eq(2, "P"), not(eq(2, "P"))));
        assert!(x(eq(2, "NM"), Cond::In { of: obx(2), vals: vec!["ST".into(), "TX".into()] }));
        assert!(!x(eq(2, "ST"), Cond::In { of: obx(2), vals: vec!["ST".into(), "TX".into()] }));
        assert!(x(eq(3, "+"), not(Cond::In { of: obx(3), vals: vec!["+".into(), "-".into()] })));
        assert!(x(Cond::Valued(obx(25)), not(Cond::Valued(obx(25)))));
        assert!(x(eq(25, "A"), not(Cond::Valued(obx(25)))));
        // A shared term excludes nothing; one exclusive term is enough.
        assert!(x(Cond::And(vec![eq(2, "SN"), eq(3, "+")]), Cond::And(vec![eq(2, "SN"), eq(3, "-")])));
        assert!(!x(Cond::And(vec![eq(2, "SN"), eq(3, "+")]), eq(5, "x")));
        assert!(x(Cond::Or(vec![eq(2, "A"), eq(2, "B")]), eq(2, "C")));
        // Counts: at most one repetition against more than one.
        let count = |c: fn(Operand, Operand) -> Cond, n| c(Operand::Count(SrcRef { seg: Some("OBX".into()), f: Some(5), ..Default::default() }), Operand::Num(n));
        assert!(x(count(Cond::Le, 1), count(Cond::Gt, 1)));
        assert!(!x(count(Cond::Le, 1), count(Cond::Ge, 1)));
        assert!(x(count(Cond::Eq, 1), count(Cond::Gt, 1)));
        // OBX[Observation] against OBX[Observation-Component] in ORU_R01.
        let single = Cond::Or(vec![count(Cond::Le, 1), eq(2, "NA")]);
        let several = Cond::And(vec![count(Cond::Gt, 1), not(eq(2, "NA"))]);
        assert!(x(single.clone(), several.clone()));
        assert!(x(several, single));
        assert!(!x(Cond::Or(vec![eq(2, "A"), eq(2, "B")]), eq(2, "B")));
        // Different elements, or no condition: may both hold.
        assert!(!x(eq(2, "ED"), eq(3, "RP")));
        assert!(!exclusive(None, Some(&eq(2, "ED"))));
    }

    fn step(e: &str, ty: &str, slot: Option<u32>) -> Step {
        Step { e: e.into(), i: slot.map(Index::Slot), ty: ty.into(), rep: ty == "Extension", x: None, reference: None }
    }

    fn row(o: &str, field: u32, steps: Vec<Step>, set: Option<&str>) -> Row {
        Row {
            o: o.into(),
            src: Some(field),
            when: None,
            narr: None,
            error: false,
            t: Path { steps, ..Default::default() },
            dt: None,
            vocab: None,
            set: set.map(|s| vec![Part::Lit(s.into())]),
            bind: None,
        }
    }

    fn map(rows: Vec<Row>) -> Vec<SlotCollision> {
        let mut out = Vec::new();
        collisions_in("OBX[Observation]", &RowMap { host: "Observation".into(), rows, dropped: vec![] }, &mut out);
        out
    }

    #[test]
    fn two_extensions_in_one_slot_collide() {
        let ext = |n| step("extension", "Extension", Some(n));
        let rows = |second: u32| {
            vec![
                row("OBX:41", 10, vec![ext(2), step("url", "uri", None)], Some("http://x/nature")),
                row("OBX:42", 10, vec![ext(2), step("valueCodeableConcept", "CodeableConcept", None)], None),
                row("OBX:77", 30, vec![ext(second), step("url", "uri", None)], Some("http://x/structure")),
                row("OBX:78", 30, vec![ext(second), step("valueCodeableConcept", "CodeableConcept", None)], None),
            ]
        };
        let found = map(rows(2));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].element, "extension[2].url");
        assert_eq!(found[0].rows, ["OBX:41".to_string(), "OBX:77".to_string()]);
        // In its own slot, no collision.
        assert!(map(rows(4)).is_empty());
        // Two value types in one Extension collide even without a url.
        let found = map(vec![
            row("OBX:42", 10, vec![ext(2), step("valueCodeableConcept", "CodeableConcept", None)], None),
            row("OBX:60", 19, vec![ext(2), step("valueDateTime", "dateTime", None)], None),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].element, "extension[2].value[x]");
        // The same constant twice (ED and RP rows) is no collision.
        assert!(map(vec![
            row("OBX:27", 5, vec![ext(1), step("url", "uri", None)], Some("http://x/attachment")),
            row("OBX:30", 5, vec![ext(1), step("url", "uri", None)], Some("http://x/attachment")),
        ])
        .is_empty());
    }

    #[test]
    fn exclusive_rows_and_repeating_leaves_do_not_collide() {
        let status = |o: &str, c: Cond, v: &str| {
            let mut r = row(o, 3, vec![step("status", "code", None)], Some(v));
            r.when = Some(c);
            r
        };
        assert!(map(vec![status("PV1:8", not(eq(2, "P")), "active"), status("PV1:9", eq(2, "P"), "planned")]).is_empty());
        assert_eq!(map(vec![status("PV1:8", eq(3, "A"), "active"), status("PV1:9", eq(2, "P"), "planned")]).len(), 1);
        // Alternatives under different narrative conditions.
        let narrative = |o: &str, text: &str, v: &str| {
            let mut r = row(o, 19, vec![step("identifier", "Identifier", Some(4)), step("type", "CodeableConcept", None)], Some(v));
            r.narr = Some(text.into());
            r
        };
        assert!(map(vec![narrative("PID:32", "If in the US", "SS"), narrative("PID:33", "If outside the US", "SB")]).is_empty());
        assert_eq!(map(vec![narrative("PID:32", "If in the US", "SS"), narrative("PID:33", "If in the US", "SB")]).len(), 1);
        // A repeating leaf without an instance adds one: no overwrite.
        let given = |o: &str, v: &str| {
            let mut s = step("given", "string", None);
            s.rep = true;
            row(o, 3, vec![step("name", "HumanName", Some(1)), s], Some(v))
        };
        assert!(map(vec![given("X:1", "a"), given("X:2", "b")]).is_empty());
    }

    #[test]
    fn a_datatype_map_with_a_constant_is_flagged() {
        // PV1-42 as the guide writes it: the constant on the row applying
        // PL[Location], none on the status row beside it.
        let mut applied = row("PV1[Encounter]:68", 42, vec![step("location", "Encounter.location", Some(4))], Some("reserved"));
        applied.t.steps.push(Step { reference: Some(super::super::model::RefTarget { t: "Location".into(), n: None }), ..step("location", "Reference", None) });
        applied.dt = Some("PL[Location]".into());
        let status = row("PV1[Encounter]:69", 42, vec![step("location", "Encounter.location", Some(4)), step("status", "code", None)], None);
        let guide = RowMap { host: "Encounter".into(), rows: vec![applied.clone(), status.clone()], dropped: vec![] };
        assert_eq!(datatype_with_constant_in([&guide].into_iter()), vec!["PV1[Encounter]:68".to_string()]);
        // The constant on the status row: nothing to flag.
        let (mut applied, mut status) = (applied, status);
        status.set = applied.set.take();
        let fixed = RowMap { host: "Encounter".into(), rows: vec![applied, status], dropped: vec![] };
        assert!(datatype_with_constant_in([&fixed].into_iter()).is_empty());
    }

    // --- Constants -----------------------------------------------------------

    use super::super::model::{Coding, ConceptMap, FhirInfo, Source};

    fn set_of(segments: Vec<(&str, &str, Vec<Row>)>, vocab: Vec<(&str, &str, Coding)>) -> MappingSet {
        let source = Source {
            package: String::new(),
            version: String::new(),
            repository: String::new(),
            commit: String::new(),
            license: String::new(),
            modified_by: String::new(),
            modifications: String::new(),
        };
        let mut set = MappingSet {
            format: 1,
            source,
            messages: BTreeMap::new(),
            segments: segments
                .into_iter()
                .map(|(name, host, rows)| (name.to_string(), RowMap { host: host.into(), rows, dropped: vec![] }))
                .collect(),
            datatypes: BTreeMap::new(),
            vocab: BTreeMap::new(),
            coding_systems: BTreeMap::new(),
            events: BTreeMap::new(),
            fhir: FhirInfo { version: "4.0.1".into(), order: BTreeMap::new(), required: BTreeMap::new() },
        };
        for (name, key, coding) in vocab {
            set.vocab
                .entry(name.to_string())
                .or_insert_with(|| ConceptMap { codes: BTreeMap::new(), errors: vec![] })
                .codes
                .insert(key.to_string(), vec![coding]);
        }
        set
    }

    fn checks(set: &MappingSet) -> Vec<(ValueCheck, String)> {
        value_findings(set).into_iter().map(|f| (f.check, f.origin)).collect()
    }

    fn ext(n: u32) -> Step {
        step("extension", "Extension", Some(n))
    }

    #[test]
    fn extension_urls_are_constant_absolute_urls() {
        let url = |o: &str, v: Option<&str>| row(o, 17, vec![ext(1), step("url", "uri", None)], v);
        let value = |o: &str| row(o, 17, vec![ext(1), step("valueContactPoint", "ContactPoint", None)], None);
        let good = "http://hl7.org/fhir/StructureDefinition/servicerequest-order-callback-phone-number";
        // OBR-17 as the guide writes it: the url read from the field.
        let found = checks(&set_of(vec![("OBR[ServiceRequest]", "ServiceRequest", vec![url("OBR:30", None), value("OBR:31")])], vec![]));
        assert_eq!(found, [(ValueCheck::ExtensionUrl, "OBR:30".to_string())]);
        assert!(checks(&set_of(vec![("OBR[ServiceRequest]", "ServiceRequest", vec![url("OBR:30", Some(good)), value("OBR:31")])], vec![])).is_empty());
        // A page of the specification, or a relative name, is no URL.
        for bad in [
            "http://hl7.org/fhir/R4/extension-humanname-assembly-order.html",
            "callback",
            "http://hl7.org/fhir/v\\5.0/x",
            "https://hl7.org/fhir/5.0/StructureDefinition/extension-Observation.valueAttachment",
        ] {
            let found = checks(&set_of(vec![("X[Patient]", "Patient", vec![url("X:1", Some(bad))])], vec![]));
            assert_eq!(found, [(ValueCheck::ExtensionUrl, "X:1".to_string())], "{bad}");
        }
        // A value with no url in its Extension.
        let found = checks(&set_of(vec![("OBR[ServiceRequest]", "ServiceRequest", vec![value("OBR:31")])], vec![]));
        assert_eq!(found, [(ValueCheck::ExtensionUrl, "OBR:31".to_string())]);
        // Inside a complex extension, a url is the slice name.
        let nested = |o: &str, v: &str| row(o, 1, vec![ext(1), ext(1), step("url", "uri", None)], Some(v));
        let found = checks(&set_of(vec![("ORC[ServiceRequest]", "ServiceRequest", vec![nested("ORC:7", "value")])], vec![]));
        assert!(found.iter().all(|(c, o)| !(c == &ValueCheck::ExtensionUrl && o == "ORC:7")), "{found:?}");
        assert!(!checks(&set_of(vec![("ORC[ServiceRequest]", "ServiceRequest", vec![nested("ORC:7", "a value")])], vec![])).is_empty());
    }

    #[test]
    fn uris_are_absolute_canonical_and_no_valueset_is_a_system() {
        for (value, system, problem) in [
            ("http://hl7.org/fhir/sid/us-ssn", true, false),
            ("https://terminology.hl7.org/CodeSystem/v2-0203", true, true),
            ("https://example.org/fhir/CodeSystem/local", true, false),
            ("urn:oid:2.16.840.1.113883.4.1", true, false),
            ("http://hl7.org/fhir/sid/us-ssn.", true, true),
            ("http://hl7.org/fhir/sid/us-ssn)", true, true),
            (" http://loinc.org", true, true),
            ("http://terminology.hl7.org/ValueSet/v2-0119", true, true),
            ("http://terminology.hl7.org/ValueSet/v2-0119", false, false),
            ("http://hl7.org/fhir/StructureDefinition/observation-structure-type", true, true),
            ("http://hl7.org/fhir/StructureDefinition/observation-structure-type", false, false),
            ("https://hl7.org/fhir/R4/v3/RoleCode/cs.html#v3-RoleCode-_PersonalRelationshipRoleType", true, true),
            ("ServiceRequest", false, true),
            ("http:/no-host", false, true),
        ] {
            assert_eq!(uri_problem(value, system).is_some(), problem, "{value:?} (system: {system})");
        }
        // As written to a Coding.system, an Identifier.system, a Reference.type.
        let system = |o: &str, v: &str| row(o, 19, vec![step("identifier", "Identifier", Some(4)), step("system", "uri", None)], Some(v));
        let found = checks(&set_of(vec![("PID[Patient]", "Patient", vec![system("PID:35", "http://hl7.org/fhir/sid/us-ssn.")])], vec![]));
        assert_eq!(found, [(ValueCheck::Uri, "PID:35".to_string())]);
        let reference_type = row("OBR:44", 29, vec![step("basedOn", "Reference", Some(1)), step("type", "uri", None)], Some("ServiceRequest"));
        assert!(checks(&set_of(vec![("OBR[ServiceRequest]", "ServiceRequest", vec![reference_type])], vec![])).is_empty());
    }

    #[test]
    fn codes_have_the_r4_lexical_form() {
        for (value, ok) in [("preliminary", true), ("SS", true), ("a b", true), (" a", false), ("a  b", false), ("a\tb", false), ("", false)] {
            assert_eq!(code_problem(value).is_none(), ok, "{value:?}");
        }
        let code = |o: &str, v: &str| row(o, 30, vec![step("status", "code", None)], Some(v));
        let found = checks(&set_of(vec![("X[Observation]", "Observation", vec![code("X:1", "final "), code("X:2", "final")])], vec![]));
        assert_eq!(found, [(ValueCheck::Code, "X:1".to_string())]);
        // Concept map codes too.
        let coding = Coding { c: "amended  ".into(), s: Some("http://hl7.org/fhir/observation-status".into()), d: None };
        assert_eq!(checks(&set_of(vec![], vec![("Status", "HL70085|A", coding)])).len(), 1);
    }

    #[test]
    fn a_system_is_spelled_one_way() {
        let system = |o: &str, v: &str| row(o, 19, vec![step("identifier", "Identifier", Some(4)), step("system", "uri", None)], Some(v));
        let pid = |v: &str| ("PID[Patient]", "Patient", vec![system("PID:35", v)]);
        let nk1 = ("NK1[RelatedPerson]", "RelatedPerson", vec![system("NK1:45", "http://hl7.org/fhir/sid/us-ssn")]);
        let found = value_findings(&set_of(vec![pid("http://hl7.org/fhir/sid/US-SSN"), nk1.clone()], vec![]));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].check, ValueCheck::SystemSpelling);
        assert!(found[0].detail.contains("PID:35") && found[0].detail.contains("NK1:45"), "{}", found[0].detail);
        // Spelled two ways, one of them an HL7 canonical URL in https.
        let https = checks(&set_of(vec![pid("https://hl7.org/fhir/sid/us-ssn"), nk1.clone()], vec![]));
        assert_eq!(https.iter().filter(|(c, _)| *c == ValueCheck::SystemSpelling).count(), 1, "{https:?}");
        assert_eq!(https.iter().filter(|(c, _)| *c == ValueCheck::Uri).count(), 1, "{https:?}");
        assert_eq!(https.len(), 2);
        assert!(checks(&set_of(vec![pid("http://hl7.org/fhir/sid/us-ssn"), nk1], vec![])).is_empty());
        // A concept map's system counts as a spelling.
        let coding = Coding { c: "F".into(), s: Some("http://hl7.org/fhir/sid/us-ssn/".into()), d: None };
        let found = checks(&set_of(vec![pid("http://hl7.org/fhir/sid/us-ssn")], vec![("X", "HL70001|F", coding)]));
        assert_eq!(found.iter().filter(|(c, _)| *c == ValueCheck::SystemSpelling).count(), 1);
    }

    // --- Choice types and systems ----------------------------------------------

    fn choice_step(e: &str, ty: &str, base: &str) -> Step {
        Step { x: Some(base.into()), ..step(e, ty, None) }
    }

    fn when(mut r: Row, c: Cond) -> Row {
        r.when = Some(c);
        r
    }

    fn conflicts(rows: Vec<Row>) -> Vec<(String, String)> {
        let set = set_of(vec![("OBX[Observation]", "Observation", rows)], vec![]);
        choice_conflicts(&set).into_iter().map(|c| (c.rows[0].clone(), c.rows[1].clone())).collect()
    }

    #[test]
    fn two_types_of_one_choice_element_conflict() {
        let sampled = |o: &str| when(row(o, 5, vec![choice_step("valueSampledData", "SampledData", "value")], None), eq(2, "NA"));
        let quantity = |o: &str, c: Cond| when(row(o, 6, vec![choice_step("valueQuantity", "Quantity", "value"), step("unit", "string", None)], None), c);
        // NA units in a valueQuantity beside NA's valueSampledData.
        let na_nm = Cond::In { of: obx(2), vals: vec!["NA".into(), "NM".into()] };
        assert_eq!(conflicts(vec![sampled("OBX:26"), quantity("OBX:32", na_nm)]), [("OBX:26".to_string(), "OBX:32".to_string())]);
        // NM alone: the two never apply together.
        assert!(conflicts(vec![sampled("OBX:26"), quantity("OBX:32", eq(2, "NM"))]).is_empty());
        // The same type twice is no conflict.
        assert!(conflicts(vec![quantity("OBX:8", eq(2, "NM")), quantity("OBX:32", eq(2, "NM"))]).is_empty());
        // A row with no condition applies when its source is valued: PID-29
        // (deceasedDateTime) and PID-30 IF PID-29 NOT VALUED never meet.
        let pid = |f: u32| Operand::Ref(SrcRef { seg: Some("PID".into()), f: Some(f), ..Default::default() });
        let date = row("PID:44", 29, vec![choice_step("deceasedDateTime", "dateTime", "deceased")], None);
        let flag = when(row("PID:45", 30, vec![choice_step("deceasedBoolean", "boolean", "deceased")], None), not(Cond::Valued(pid(29))));
        let set = set_of(vec![("PID[Patient]", "Patient", vec![date.clone(), flag])], vec![]);
        assert!(choice_conflicts(&set).is_empty());
        let unconditional = row("PID:45", 30, vec![choice_step("deceasedBoolean", "boolean", "deceased")], None);
        let set = set_of(vec![("PID[Patient]", "Patient", vec![date, unconditional])], vec![]);
        assert_eq!(choice_conflicts(&set).len(), 1);
    }

    #[test]
    fn implication_between_conditions() {
        let xtn = |c: u32| Operand::Ref(SrcRef { dt: Some("XTN".into()), c: Some(c), ..Default::default() });
        let unvalued = |c: u32| not(Cond::Valued(xtn(c)));
        let email = Cond::And(vec![unvalued(3), Cond::Valued(xtn(4))]);
        let internet = Cond::In { of: xtn(3), vals: vec!["Internet".into(), "X.400".into()] };
        assert!(!implies(&email, &internet));
        assert!(implies(&email, &Cond::Or(vec![internet.clone(), email.clone()])));
        assert!(implies(&email, &Cond::Valued(xtn(4))));
        assert!(implies(&Cond::Eq(xtn(3), Operand::Lit("Internet".into())), &internet));
        assert!(implies(&unvalued(3), &not(internet.clone())), "unvalued is not in any list");
        assert!(!implies(&Cond::Valued(xtn(3)), &internet));
    }

    #[test]
    fn a_system_needs_its_value_under_its_own_condition() {
        let xtn = |c: u32| Operand::Ref(SrcRef { dt: Some("XTN".into()), c: Some(c), ..Default::default() });
        let email = Cond::And(vec![not(Cond::Valued(xtn(3))), Cond::Valued(xtn(4))]);
        let internet = Cond::In { of: xtn(3), vals: vec!["Internet".into(), "X.400".into()] };
        let system = when(row("XTN:7", 3, vec![step("system", "code", None)], Some("email")), email.clone());
        let value = |c: Cond| when(row("XTN:9", 4, vec![step("value", "string", None)], None), c);
        let found = |rows: Vec<Row>| {
            let mut set = set_of(vec![], vec![]);
            set.datatypes.insert("XTN[ContactPoint]".into(), RowMap { host: "ContactPoint".into(), rows, dropped: vec![] });
            orphan_systems(&set)
        };
        // As the guide has it: the address is read only for Internet/X.400.
        let lost = found(vec![system.clone(), value(internet.clone())]);
        assert_eq!(lost.len(), 1);
        assert_eq!((lost[0].row.as_str(), lost[0].source, lost[0].value_rows.clone()), ("XTN:7", 4, vec!["XTN:9".to_string()]));
        // Covering the same case, it is not.
        assert!(found(vec![system, value(Cond::Or(vec![internet, email]))]).is_empty());
    }

    // --- SampledData and OBX value types --------------------------------------

    #[test]
    fn sampled_data_values_are_joined_by_spaces() {
        let data = |o: &str, sep: &str| {
            let mut r = row(o, 2, vec![step("data", "string", None)], None);
            let na = |c: u32| Part::Ref(SrcRef { dt: Some("NA".into()), c: Some(c), ..Default::default() });
            r.set = Some(vec![na(1), Part::Lit(sep.into()), na(2)]);
            r
        };
        let found = checks(&set_of(vec![("NA[SampledData]", "SampledData", vec![data("NA:6", "^")])], vec![]));
        assert_eq!(found, [(ValueCheck::SampledData, "NA:6".to_string())]);
        assert!(checks(&set_of(vec![("NA[SampledData]", "SampledData", vec![data("NA:6", " ")])], vec![])).is_empty());
        // Elsewhere, any separator: a MIME type joins with "/".
        let mime = {
            let mut r = data("RP:6", "/");
            r.t.steps[0] = step("contentType", "code", None);
            r
        };
        assert!(checks(&set_of(vec![("RP[Attachment]", "Attachment", vec![mime])], vec![])).is_empty());
    }

    #[test]
    fn an_obx_value_type_selects_its_data_type_map() {
        let attachment = |o: &str, obx2: &str, dt: &str| {
            let mut r = when(row(o, 5, vec![ext(1), step("valueAttachment", "Attachment", None)], None), eq(2, obx2));
            r.dt = Some(dt.into());
            r
        };
        let found = obx_value_types(&set_of(
            vec![("OBX[Observation]", "Observation", vec![attachment("OBX:28", "ED", "ED[Attachment]"), attachment("OBX:31", "RP", "ED[Attachment]")])],
            vec![],
        ));
        assert_eq!(found, [ValueTypeMismatch { row: "OBX:31".into(), obx2: vec!["RP".into()], map: "ED[Attachment]".into() }]);
        let fixed = obx_value_types(&set_of(vec![("OBX[Observation]", "Observation", vec![attachment("OBX:31", "RP", "RP[Attachment]")])], vec![]));
        assert!(fixed.is_empty());
        // Any of the listed types; and only OBX maps, only OBX-5.
        let mut listed = attachment("OBX:9", "ST", "ST[CodeableConcept]");
        listed.when = Some(Cond::In { of: obx(2), vals: vec!["ST".into(), "TX".into()] });
        assert!(obx_value_types(&set_of(vec![("OBX[Observation]", "Observation", vec![listed])], vec![])).is_empty());
        assert!(obx_value_types(&set_of(vec![("NTE[Observation]", "Observation", vec![attachment("NTE:1", "RP", "ED[Attachment]")])], vec![])).is_empty());
    }

    // --- Single values ---------------------------------------------------------

    fn singles(rows: Vec<Row>) -> Vec<(String, String)> {
        let mut set = set_of(vec![], vec![]);
        set.datatypes.insert("HD[Identifier]".into(), RowMap { host: "Identifier".into(), rows, dropped: vec![] });
        single_value_collisions(&set).into_iter().map(|c| (c.rows[0].clone(), c.element)).collect()
    }

    #[test]
    fn one_value_per_single_valued_element() {
        let value = |o: &str, src: u32, slot: Option<u32>, at: Option<u32>| {
            let mut r = row(o, src, vec![step("value", "string", slot)], None);
            r.t.at = at.map(Index::Slot);
            r
        };
        // value[1] and value[2]: value does not repeat, so one element.
        assert_eq!(singles(vec![value("HD:4", 1, Some(1), None), value("HD:5", 2, Some(2), None)]), [("HD:4".to_string(), "value".to_string())]);
        // On two Identifiers, two elements.
        assert!(singles(vec![value("HD:4", 1, None, Some(1)), value("HD:5", 2, None, Some(2))]).is_empty());
        // The same source twice, or conditions that cannot both hold.
        assert!(singles(vec![value("HD:4", 1, None, None), value("HD:6", 1, None, None)]).is_empty());
        let mut a = value("HD:4", 1, None, None);
        let mut b = value("HD:5", 2, None, None);
        let hd = |c: u32| Operand::Ref(SrcRef { dt: Some("HD".into()), c: Some(c), ..Default::default() });
        a.when = Some(not(Cond::Valued(hd(2))));
        assert!(singles(vec![a.clone(), b.clone()]).is_empty(), "b writes only when HD.2 is valued");
        // A constant written with a condition writes whatever the source.
        a.when = None;
        b.set = Some(vec![Part::Lit("x".into())]);
        b.when = Some(not(Cond::Valued(hd(2))));
        assert_eq!(singles(vec![a, b]).len(), 1);
        // A repeating leaf without a slot takes one value per row.
        let given = |o: &str, src: u32| {
            let mut s = step("given", "string", None);
            s.rep = true;
            row(o, src, vec![step("name", "HumanName", Some(1)), s], None)
        };
        assert!(singles(vec![given("XPN:3", 2), given("XPN:4", 3)]).is_empty());
    }

    // --- Invariants --------------------------------------------------------------

    #[test]
    fn negation_and_contradictory_alternatives() {
        let xtn = |c: u32| Operand::Ref(SrcRef { dt: Some("XTN".into()), c: Some(c), ..Default::default() });
        let valued = |c: u32| Cond::Valued(xtn(c));
        let a = Cond::Or(vec![valued(1), Cond::And(vec![valued(7), not(valued(12))])]);
        // De Morgan, double negations removed.
        assert_eq!(negate(&a), Cond::And(vec![not(valued(1)), Cond::Or(vec![not(valued(7)), valued(12)])]));
        assert!(exclusive(Some(&a), Some(&negate(&a))));
        // An alternative that cannot hold excludes nothing it would
        // otherwise share a test with.
        let never = Cond::And(vec![valued(4), not(valued(4))]);
        assert!(exclusive(Some(&Cond::Or(vec![never.clone(), valued(1)])), Some(&not(valued(1)))));
        assert!(exclusive(Some(&never), Some(&valued(9))));
    }

    fn companions(rows: Vec<Row>) -> Vec<(String, String)> {
        let mut set = set_of(vec![], vec![]);
        set.datatypes.insert("XTN[ContactPoint]".into(), RowMap { host: "ContactPoint".into(), rows, dropped: vec![] });
        missing_companions(&set).into_iter().map(|m| (m.row, format!("{} -> {}", m.element, m.requires))).collect()
    }

    #[test]
    fn a_contact_point_value_has_a_system() {
        let xtn = |c: u32| Operand::Ref(SrcRef { dt: Some("XTN".into()), c: Some(c), ..Default::default() });
        let unvalued = |c: u32| not(Cond::Valued(xtn(c)));
        let internet = Cond::In { of: xtn(3), vals: vec!["Internet".into(), "X.400".into()] };
        // The guide's rows: system from XTN.3, email without it; the
        // telephone number (XTN.1) is read with or without XTN.3.
        let from_type = row("XTN:6", 3, vec![step("system", "code", None)], None);
        let email = when(
            row("XTN:7", 3, vec![step("system", "code", None)], Some("email")),
            Cond::And(vec![unvalued(3), Cond::Valued(xtn(4)), unvalued(1)]),
        );
        let number = when(row("XTN:4", 1, vec![step("value", "string", None)], None), not(internet.clone()));
        let address = when(row("XTN:9", 4, vec![step("value", "string", None)], None), internet);
        let guide = vec![from_type.clone(), email.clone(), number.clone(), address.clone()];
        assert_eq!(companions(guide.clone()), [("XTN:4".to_string(), "ContactPoint.value -> ContactPoint.system".to_string())]);
        // A telephone system when XTN.3 is empty covers it.
        let phone = when(
            row("XTN:7+1", 3, vec![step("system", "code", None)], Some("phone")),
            Cond::And(vec![unvalued(3), Cond::Valued(xtn(1))]),
        );
        let mut fixed = guide.clone();
        fixed.push(phone.clone());
        assert!(companions(fixed).is_empty());
        // Only for the number it was written for: XTN.12 is still bare.
        let mut other = guide.clone();
        other.extend([phone, when(row("XTN:25", 12, vec![step("value", "string", None)], None), unvalued(7))]);
        assert_eq!(companions(other).len(), 1);
        // A system under a narrative condition does not count for a value
        // without it; with no system row at all, every value is flagged.
        let mut policy = phone_always();
        policy.narr = Some("If the sender says so".into());
        assert_eq!(companions(vec![number.clone(), policy.clone()]).len(), 1);
        policy.narr = None;
        assert!(companions(vec![number.clone(), policy]).is_empty());
        assert_eq!(companions(vec![number, address]).len(), 2);
    }

    fn phone_always() -> Row {
        let mut r = row("XTN:x", 3, vec![step("system", "code", None)], Some("phone"));
        r.src = None;
        r
    }

    #[test]
    fn a_quantity_unit_code_has_a_system() {
        let mut set = set_of(vec![], vec![]);
        let code = row("CWE[Quantity]:1", 1, vec![step("code", "code", None)], None);
        let system = row("CWE[Quantity]:3", 3, vec![step("system", "uri", None)], None);
        set.datatypes.insert("CWE[Quantity]".into(), RowMap { host: "Quantity".into(), rows: vec![code.clone()], dropped: vec![] });
        let found = missing_companions(&set);
        assert_eq!(found.len(), 1);
        assert!(found[0].invariant.starts_with("qty-3"));
        // System read from another component: written only when that one is
        // valued, so the unit code can still come alone.
        set.datatypes.get_mut("CWE[Quantity]").unwrap().rows.push(system);
        assert_eq!(missing_companions(&set).len(), 1);
        // A constant system with no condition always applies.
        let mut fixed = row("CWE[Quantity]:3", 3, vec![step("system", "uri", None)], Some("http://unitsofmeasure.org"));
        fixed.src = None;
        set.datatypes.get_mut("CWE[Quantity]").unwrap().rows[1] = fixed;
        assert!(missing_companions(&set).is_empty());
        // In a segment map, on the instance the path names: valueQuantity's
        // code needs valueQuantity's system, not another element's.
        let on = |o: &str, e: &str, set_to: Option<&str>| {
            let mut r = row(o, 6, vec![step("valueQuantity", "Quantity", None), step(e, "code", None)], set_to);
            r.src = if set_to.is_some() { None } else { Some(6) };
            r
        };
        let other = {
            let mut r = row("OBX:9", 6, vec![step("referenceRange", "BackboneElement", None), step("low", "Quantity", None), step("system", "uri", None)], Some("http://unitsofmeasure.org"));
            r.src = None;
            r
        };
        let seg = set_of(vec![("OBX[Observation]", "Observation", vec![on("OBX:6", "code", None), other])], vec![]);
        assert_eq!(missing_companions(&seg).len(), 1);
        let seg = set_of(vec![("OBX[Observation]", "Observation", vec![on("OBX:6", "code", None), on("OBX:7", "system", Some("http://unitsofmeasure.org"))])], vec![]);
        assert!(missing_companions(&seg).is_empty());
    }

    // --- Systems copied from the code -------------------------------------------

    #[test]
    fn a_system_is_not_a_copy_of_its_code() {
        let category = |o: &str, e: &str, ty: &str| row(o, 29, vec![step("category", "CodeableConcept", Some(1)), step("coding", "Coding", None), step(e, ty, None)], None);
        let found = |rows: Vec<Row>| -> Vec<(String, String, String)> {
            system_copies(&set_of(vec![("OBX[Observation]", "Observation", rows)], vec![]))
                .into_iter()
                .map(|c| (c.row, c.source, c.sibling))
                .collect()
        };
        // As the guide has it: OBX-29 is both the code and the system.
        let code = category("OBX:75", "code", "code");
        let copied = category("OBX:76", "system", "uri");
        assert_eq!(found(vec![code.clone(), copied.clone()]), [("OBX:76".into(), "OBX-29".into(), "OBX:75".into())]);
        // A constant system, or one a concept map gives, is fine.
        let mut constant = copied.clone();
        constant.set = Some(vec![Part::Lit("http://terminology.hl7.org/CodeSystem/v2-0936".into())]);
        assert!(found(vec![code.clone(), constant]).is_empty());
        let mut mapped = copied.clone();
        mapped.vocab = Some("ObservationType".into());
        assert!(found(vec![code.clone(), mapped]).is_empty());
        // A component of the code's field, read by an assignment, is the
        // same value.
        let mut part = category("OBX:76", "system", "uri");
        part.src = Some(30);
        part.set = Some(vec![Part::Lit("urn:".into()), Part::Ref(SrcRef { seg: Some("OBX".into()), f: Some(29), c: Some(1), ..Default::default() })]);
        assert_eq!(found(vec![code.clone(), part]), [("OBX:76".into(), "OBX-29.1".into(), "OBX:75".into())]);
        // Another instance, or conditions that cannot both hold.
        let mut elsewhere = copied.clone();
        elsewhere.t.steps[0].i = Some(Index::Slot(2));
        assert!(found(vec![code.clone(), elsewhere]).is_empty());
        let excluded = when(copied.clone(), not(Cond::Valued(obx(29))));
        assert!(found(vec![code.clone(), excluded]).is_empty());
        // In a data type map: CWE.3 names CWE.1's system and is fine;
        // CWE.1 twice is not. A ContactPoint's system is a code of its own.
        let cwe = |o: &str, src: u32, e: &str, ty: &str| row(o, src, vec![step(e, ty, None)], None);
        let mut set = set_of(vec![], vec![]);
        set.datatypes.insert(
            "CWE[Coding]".into(),
            RowMap { host: "Coding".into(), rows: vec![cwe("CWE:1", 1, "code", "code"), cwe("CWE:6", 3, "system", "uri")], dropped: vec![] },
        );
        set.datatypes.insert(
            "XTN[ContactPoint]".into(),
            RowMap { host: "ContactPoint".into(), rows: vec![cwe("XTN:4", 4, "value", "string"), cwe("XTN:6", 4, "system", "code")], dropped: vec![] },
        );
        assert!(system_copies(&set).is_empty());
        set.datatypes.get_mut("CWE[Coding]").unwrap().rows.push(cwe("CWE:2", 1, "system", "uri"));
        let found = system_copies(&set);
        assert_eq!((found.len(), found[0].row.as_str(), found[0].source.as_str(), found[0].sibling_element.as_str()), (1, "CWE:2", "CWE.1", "code"));
    }

    // --- Required elements -------------------------------------------------------

    #[test]
    fn tests_on_one_element_no_value_meets_together() {
        let hd = |c: u32| Operand::Ref(SrcRef { dt: Some("HD".into()), c: Some(c), ..Default::default() });
        let is = |v: &str| Cond::Eq(hd(3), Operand::Lit(v.into()));
        let listed = Cond::In { of: hd(3), vals: vec!["ISO".into(), "UUID".into()] };
        // Neither ISO nor UUID, yet one of them: no pair excludes the other.
        let never = Cond::And(vec![not(is("ISO")), not(is("UUID")), listed.clone()]);
        assert!(exclusive(Some(&never), Some(&Cond::Valued(hd(1)))));
        // Another value meets "neither"; "not valued" meets "not in".
        assert!(!exclusive(Some(&Cond::And(vec![not(is("ISO")), not(is("UUID"))])), Some(&Cond::Valued(hd(3)))));
        assert!(!exclusive(Some(&not(listed)), Some(&not(Cond::Valued(hd(3))))));
    }

    fn required_set(rows: Vec<Row>, required: &[(&str, &[&str])]) -> MappingSet {
        let mut set = set_of(vec![("OBX[Observation]", "Observation", rows)], vec![]);
        for (ty, children) in required {
            set.fhir.required.insert(ty.to_string(), children.iter().map(|c| c.to_string()).collect());
        }
        set
    }

    fn missing(set: &MappingSet, v2: &V2Names) -> Vec<(String, String)> {
        missing_required(set, v2).into_iter().map(|m| (m.row, m.child)).collect()
    }

    #[test]
    fn a_created_element_gets_what_r4_requires_in_it() {
        let sampled = |o: &str, src: u32, more: Vec<Step>| {
            let mut steps = vec![choice_step("valueSampledData", "SampledData", "value")];
            steps.extend(more);
            when(row(o, src, steps, None), eq(2, "NA"))
        };
        let required: &[(&str, &[&str])] = &[("SampledData", &["origin", "period", "dimensions"])];
        let mut data = sampled("OBX:26", 5, vec![]);
        data.dt = Some("NA[SampledData]".into());
        let origin = {
            let mut r = sampled("OBX:32+1", 6, vec![step("origin", "Quantity", None)]);
            r.dt = Some("CWE[Quantity]".into());
            r
        };
        let v2 = V2Names::default();
        // NA as the guide has it: the data and, from OBX-6, the origin; no
        // period or dimensions, and the origin only when OBX-6 is sent.
        let found = missing(&required_set(vec![data.clone(), origin.clone()], required), &v2);
        assert_eq!(
            found,
            [
                ("OBX:26".to_string(), "dimensions".to_string()),
                ("OBX:26".into(), "origin".into()),
                ("OBX:26".into(), "period".into()),
                ("OBX:32+1".into(), "dimensions".into()),
                ("OBX:32+1".into(), "period".into()),
            ]
        );
        // Written under the creator's own condition, a child is there.
        let constant = |o: &str, e: &str, v: &str| {
            let mut r = sampled(o, 5, vec![step(e, "decimal", None)]);
            r.set = Some(vec![Part::Lit(v.into())]);
            r.when = Some(Cond::And(vec![eq(2, "NA"), Cond::Valued(obx(5))]));
            r
        };
        let mut origin_always = sampled("OBX:x", 5, vec![step("origin", "Quantity", None)]);
        origin_always.dt = Some("CWE[Quantity]".into());
        let complete = vec![data.clone(), origin_always, constant("OBX:p", "period", "1"), constant("OBX:d", "dimensions", "1")];
        assert!(missing(&required_set(complete, required), &v2).is_empty());
        // A field v2 requires counts as sent.
        let component = |o: &str, src: u32, e: &str| row(o, src, vec![step("component", "Observation.component", Some(1)), step(e, "CodeableConcept", None)], None);
        let set = required_set(vec![component("OBX:7", 3, "code"), component("OBX:14", 5, "valueCodeableConcept")], &[("Observation.component", &["code"])]);
        assert_eq!(missing(&set, &v2), [("OBX:14".to_string(), "code".to_string())]);
        let mut sent = V2Names::default();
        sent.required_fields.insert(("OBX".into(), 3));
        assert!(missing(&set, &sent).is_empty());
        // An instance number on an element that does not repeat names
        // nothing; a Reference's target is another resource.
        let mut source = step("source", "MessageHeader.source", Some(1));
        source.rep = false;
        let name = row("MSH:6", 3, vec![source.clone(), step("name", "string", None)], None);
        let mut plain = source.clone();
        plain.i = None;
        let mut endpoint = row("MSH:x", 3, vec![plain, step("endpoint", "url", None)], None);
        endpoint.set = Some(vec![Part::Lit("urn:x".into())]);
        endpoint.src = None;
        assert!(missing(&required_set(vec![name, endpoint], &[("MessageHeader.source", &["endpoint"])]), &v2).is_empty());
        let mut target = step("target", "Reference", None);
        target.reference = Some(super::super::model::RefTarget { t: "Device".into(), n: None });
        let into_device = row("MSH:11", 5, vec![target, step("identifier", "Identifier", None)], None);
        assert!(missing(&required_set(vec![into_device], &[("Reference", &["x"])]), &v2).is_empty());
    }

    #[test]
    fn a_datatype_map_writes_a_required_child_whenever_its_value_is_sent() {
        let hd = |c: u32| Operand::Ref(SrcRef { dt: Some("HD".into()), c: Some(c), ..Default::default() });
        let endpoint = |o: &str, src: u32, c: Option<Cond>| {
            let mut r = row(o, src, vec![step("endpoint", "url", None)], None);
            r.when = c;
            r
        };
        let iso = Cond::Eq(hd(3), Operand::Lit("ISO".into()));
        let other = not(Cond::In { of: hd(3), vals: vec!["ISO".into()] });
        let absent = |c: Cond| {
            let mut r = row("HD:8", 3, vec![step("endpoint", "url", None), ext(1), step("valueCode", "code", None)], Some("unknown"));
            r.when = Some(c);
            r
        };
        let applied = row("MSH:13", 5, vec![step("destination", "MessageHeader.destination", Some(1))], None);
        let check = |hd_rows: Vec<Row>| {
            let mut a = applied.clone();
            a.dt = Some("HD[Endpoint]".into());
            let mut set = required_set(vec![a], &[("MessageHeader.destination", &["endpoint"])]);
            set.datatypes.insert("HD[Endpoint]".into(), RowMap { host: "MessageHeader.destination".into(), rows: hd_rows, dropped: vec![] });
            missing(&set, &V2Names::default())
        };
        // As the guide has it: an HD.3 without HD.2 gets no endpoint.
        let guide = vec![endpoint("HD:5", 2, Some(iso.clone())), endpoint("HD:7", 2, Some(other.clone())), absent(not(Cond::Valued(hd(3))))];
        assert_eq!(check(guide).len(), 1);
        let fixed = vec![endpoint("HD:5", 2, Some(iso)), endpoint("HD:7", 2, Some(other)), absent(not(Cond::Valued(hd(2))))];
        assert!(check(fixed).is_empty());
    }

    // --- Coded components -------------------------------------------------------

    #[test]
    fn a_system_reads_a_coding_system_component() {
        let mut v2 = V2Names::default();
        for (c, name) in [(3, "Name of Coding System"), (7, "Coding System Version ID"), (12, "Name of Second Alternate Coding System"), (13, "Second Alternate Coding System Version ID"), (14, "Coding System OID")] {
            v2.components.insert(("CWE".into(), c), name.into());
        }
        v2.fields.insert(("OBX".into(), 5), "CWE".into());
        let cwe = |o: &str, src: u32, e: &str, ty: &str| row(o, src, vec![step("coding", "Coding", Some(3)), step(e, ty, None)], None);
        let found = |rows: Vec<Row>| -> Vec<(String, String)> {
            let mut set = set_of(vec![], vec![]);
            set.datatypes.insert("CWE[CodeableConcept]".into(), RowMap { host: "CodeableConcept".into(), rows, dropped: vec![] });
            coded_components(&set, &v2).into_iter().map(|c| (c.row, c.component)).collect()
        };
        assert!(found(vec![cwe("CWE:15", 12, "system", "uri"), cwe("CWE:16", 13, "version", "string"), cwe("CWE:x", 14, "system", "uri")]).is_empty());
        assert_eq!(found(vec![cwe("CWE:16", 13, "system", "uri")]), [("CWE:16".to_string(), "CWE.13".to_string())]);
        assert_eq!(found(vec![cwe("CWE:10", 3, "version", "string")]), [("CWE:10".to_string(), "CWE.3".to_string())]);
        // A segment map's assignment reading a coded field's component.
        let mut seg = row("OBX:9", 5, vec![step("code", "CodeableConcept", None), step("coding", "Coding", None), step("system", "uri", None)], None);
        seg.set = Some(vec![Part::Ref(SrcRef { seg: Some("OBX".into()), f: Some(5), c: Some(7), ..Default::default() })]);
        let set = set_of(vec![("OBX[Observation]", "Observation", vec![seg])], vec![]);
        assert_eq!(coded_components(&set, &v2).len(), 1);
    }

    #[test]
    fn exclusivity_through_nested_disjunctions() {
        // XTN: the XTN.1 row against the XTN.4 row, whose condition is a
        // disjunction inside a conjunction.
        let xtn = |c: u32| Operand::Ref(SrcRef { dt: Some("XTN".into()), c: Some(c), ..Default::default() });
        let unvalued = |c: u32| not(Cond::Valued(xtn(c)));
        let internet = Cond::In { of: xtn(3), vals: vec!["Internet".into(), "X.400".into()] };
        let phone = Cond::And(vec![Cond::And(vec![not(internet.clone()), unvalued(7), unvalued(12)]), Cond::Valued(xtn(1))]);
        let email = Cond::And(vec![
            Cond::Or(vec![internet, Cond::And(vec![unvalued(3), Cond::Valued(xtn(4)), unvalued(1), unvalued(7), unvalued(12)])]),
            Cond::Valued(xtn(4)),
        ]);
        assert!(exclusive(Some(&phone), Some(&email)));
        assert!(exclusive(Some(&email), Some(&phone)));
        // Drop the XTN.1 test from the email case and they can meet.
        let email_any = Cond::Or(vec![Cond::And(vec![unvalued(3), Cond::Valued(xtn(4))])]);
        assert!(!exclusive(Some(&phone), Some(&email_any)));
    }
}

