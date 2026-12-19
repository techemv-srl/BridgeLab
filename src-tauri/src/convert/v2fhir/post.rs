//! After the resources are filled: which survive, what their References
//! point at, which merge, and the Bundle.
//!
//! The phases, in order:
//!
//! 1. **Survival.** Every resource and element is checked against what R4
//!    requires in it (`fhir.required`). An element missing a required child
//!    is removed; a resource missing a required element gets the
//!    documented fallback (`status` `unknown` where the value set has it)
//!    or is dropped, with a note. A Reference counts as present only while
//!    the resource it points at survives, so a drop propagates: the
//!    AllergyIntolerance whose patient was dropped goes too. This repeats
//!    until nothing changes.
//! 2. **References.** Only surviving resources are pointed at: links to
//!    dropped ones were removed in 1. A reference to the Bundle itself
//!    (Provenance.target) becomes a logical reference by the Bundle's
//!    identifier, since the Bundle is no entry.
//! 3. **Merging.** Organizations, Practitioners, PractitionerRoles,
//!    Locations and Devices made by data type maps with the same content
//!    become one entry, references rewritten to the one kept.
//! 4. **Check.** No reference may point at a resource that is not an entry.

use std::collections::HashMap;

use super::engine::{Engine, Resource};
use super::report::{Position, Reason, Severity};
use super::tree::{to_json, JsonContext, Node, PValue, Target};

/// Required elements a resource can be completed with when the message
/// does not give them: the value sets of these codes have `unknown`, or
/// the default is what a v2 order always is.
const FALLBACKS: &[(&str, &str, &str, &str)] = &[
    ("Observation", "status", "code", "unknown"),
    ("DiagnosticReport", "status", "code", "unknown"),
    ("Encounter", "status", "code", "unknown"),
    ("Procedure", "status", "code", "unknown"),
    ("Account", "status", "code", "unknown"),
    ("ServiceRequest", "status", "code", "unknown"),
    ("ServiceRequest", "intent", "code", "order"),
    ("Immunization", "status", "code", "completed"),
    // The status of the Coverage record, not of the cover: a v2 IN1 sent
    // in a message is in force.
    ("Coverage", "status", "code", "active"),
    // The guide's DG1 map for the episode-of-care context writes only the
    // diagnosis; a diagnosis is sent for an episode under way.
    ("EpisodeOfCare", "status", "code", "active"),
];

const NULL_FLAVOR: &str = "http://terminology.hl7.org/CodeSystem/v3-NullFlavor";

/// Types merged when identical (made by data type maps). The original
/// message (embed_source) is a DocumentReference both Provenance point
/// at: one copy, however large the message.
const MERGED_TYPES: &[&str] = &["Organization", "Practitioner", "PractitionerRole", "Location", "Device", "DocumentReference"];

impl Engine<'_, '_> {
    /// Phase 2: survival. References to the Bundle are resolved first, so
    /// that the rounds below judge every resource as it will be written:
    /// what a round removes is judged again by the next one, until nothing
    /// changes, and no later step removes an element (merging only sends
    /// references to the entity kept). [`Self::incomplete`] checks it.
    pub fn survive(&mut self) {
        self.drop_dataless();
        self.inherit_links();
        self.bundle_references();
        loop {
            let mut changed = false;
            // Who is alive, as this round starts: a resource dropped during
            // the round is seen by the next one.
            let mut alive: Vec<bool> = self.resources.iter().map(|r| r.alive && !r.bundle).collect();
            for i in 0..self.resources.len() {
                if !self.resources[i].alive || self.resources[i].bundle {
                    continue;
                }
                let mut removed = Vec::new();
                let mut merged = Vec::new();
                let mut node = std::mem::replace(&mut self.resources[i].node, Node::new(""));
                prune_children(&mut node, &self.set.fhir.required, &alive, &mut removed, &mut merged);
                self.resources[i].node = node;
                self.consumed.extend(merged);
                for (what, srcs) in removed {
                    for p in srcs {
                        self.reason(p, Reason::RequiredMissing, what.clone());
                    }
                }
                // The resource's own required elements.
                let ty = self.resources[i].node.ty.to_string();
                let missing = self.missing_required(&self.resources[i].node);
                // What no fallback completes drops the resource; only then
                // are fallbacks worth a note.
                let mut dead = missing.iter().find(|m| !FALLBACKS.iter().any(|(t, e, _, _)| *t == ty && e == m) && !(ty == "Encounter" && *m == "class")).cloned();
                for m in missing.into_iter().filter(|_| dead.is_none()) {
                    if let Some(&(_, _, kind, value)) = FALLBACKS.iter().find(|(t, e, _, _)| *t == ty && *e == m) {
                        let node = &mut self.resources[i].node;
                        let (fi, ii) = node.child(&m, None, false, kind, None).expect("not a choice");
                        node.fields[fi].items[ii].node.value = Some(PValue::Str(value.into()));
                        let origin = self.resources[i].origin;
                        self.note(
                            "required_fallback",
                            Severity::Warning,
                            vec![("resource", ty.clone()), ("element", m.clone()), ("value", value.into())],
                            format!("{ty}.{m} is required and the message gives no value for it that FHIR can use: set to '{value}'"),
                            origin,
                        );
                    } else if ty == "Encounter" && m == "class" {
                        // The class's binding is extensible: the null
                        // flavour "unknown" says the message gives none.
                        let node = &mut self.resources[i].node;
                        let (fi, ii) = node.child("class", None, false, "Coding", None).expect("not a choice");
                        let class = &mut node.fields[fi].items[ii].node;
                        for (name, ty, value) in [("system", "uri", NULL_FLAVOR), ("code", "code", "UNK"), ("display", "string", "unknown")] {
                            let (f, k) = class.child(name, None, false, ty, None).expect("not a choice");
                            class.fields[f].items[k].node.value = Some(PValue::Str(value.into()));
                        }
                        let origin = self.resources[i].origin;
                        self.note(
                            "required_fallback",
                            Severity::Warning,
                            vec![("resource", ty.clone()), ("element", m.clone()), ("value", "UNK".into())],
                            format!("{ty}.{m} is required and the message gives no value for it that FHIR can use: set to unknown (v3 NullFlavor UNK)"),
                            origin,
                        );
                    } else {
                        dead = Some(m);
                        break;
                    }
                }
                if let Some(m) = dead {
                    changed = true;
                    alive[i] = false;
                    self.drop_resource(i, &m);
                } else if !self.resources[i].node.has_content() {
                    // Made only to be pointed at, and left empty.
                    self.resources[i].alive = false;
                    alive[i] = false;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Resources made to hold values of the message that got none (an
    /// Account for a PID without an account number, a Location level a PL
    /// leaves empty) are not kept. Values in a resource made through a
    /// path (an assigner's Organization) count for the one that made it.
    fn drop_dataless(&mut self) {
        let mut data: Vec<bool> = self
            .resources
            .iter()
            .map(|r| {
                let mut found = false;
                r.node.walk(&mut |n| found |= n.src.is_some());
                found
            })
            .collect();
        for i in (0..self.resources.len()).rev() {
            if let Some(p) = self.resources[i].parent {
                if data[i] {
                    data[p] = true;
                }
            }
        }
        for (r, has) in self.resources.iter_mut().zip(data) {
            if r.holds_data && !has && !r.bundle {
                r.alive = false;
            }
        }
    }

    /// A resource made through a path of another (the Condition of an
    /// Encounter's diagnosis) is about the same patient: when R4 requires
    /// its `subject` or `patient` and nothing gave it, it takes the one of
    /// the resource that made it.
    fn inherit_links(&mut self) {
        const LINKS: &[&str] = &["subject", "patient"];
        for i in 0..self.resources.len() {
            let Some(parent) = self.resources[i].parent else { continue };
            if !self.resources[i].alive {
                continue;
            }
            let ty = self.resources[i].node.ty.to_string();
            let Some(required) = self.set.fhir.required.get(&ty) else { continue };
            let patient = LINKS.iter().find_map(|l| {
                self.resources[parent].node.field(l).and_then(|f| f.items.iter().find_map(|it| match it.node.target {
                    Some(Target::Res(t)) => Some(t),
                    _ => None,
                }))
            });
            let Some(patient) = patient else { continue };
            for link in required.iter().filter(|e| LINKS.contains(&e.as_str())) {
                if !has_element(&self.resources[i].node, link) {
                    let node = &mut self.resources[i].node;
                    let (fi, ii) = node.child(link, None, false, "Reference", None).expect("not a choice");
                    node.fields[fi].items[ii].node.target = Some(Target::Res(patient));
                }
            }
        }
    }

    fn missing_required(&self, node: &Node) -> Vec<String> {
        let Some(required) = self.set.fhir.required.get(&*node.ty) else { return Vec::new() };
        required.iter().filter(|r| !has_element(node, r)).cloned().collect()
    }

    /// Resource `i` is not created: it lacks `missing`, an element R4
    /// requires in it.
    fn drop_resource(&mut self, i: usize, missing: &str) {
        self.resources[i].alive = false;
        let ty = self.resources[i].node.ty.to_string();
        let mut srcs = Vec::new();
        self.resources[i].node.walk(&mut |n| srcs.extend(n.src));
        let origin = self.resources[i].origin;
        // The Coverage PV1-20 (financial class) makes: the guide's PV1 map
        // gives it no payor, which only IN1 does, and keeps it apart from
        // IN1's (each INSURANCE group has its own). Expected whenever PV1-20
        // is sent, so said for what it is, not as a warning: PV1-20 is not
        // converted.
        let from_pv1 = ty == "Coverage" && origin.is_some_and(|p| self.view.segment_type(p.segment_index as usize) == "PV1");
        let (severity, why) = if from_pv1 && missing == "payor" {
            (Severity::Info, "the guide's PV1 map puts PV1-20 (financial class) in a Coverage of its own, without the payor R4 requires (only IN1 gives one), so PV1-20 is not converted".to_string())
        } else {
            (Severity::Warning, format!("{ty} needs {missing}, for which the message gives no value FHIR can use"))
        };
        // A resource that carried something of the message is news; one
        // made empty and never filled is not.
        if !srcs.is_empty() || origin.is_some() {
            self.note(
                "resource_dropped",
                severity,
                vec![("resource", ty.clone()), ("element", missing.to_string()), ("why", why.clone())],
                format!("{ty} not created: {why}"),
                origin,
            );
        }
        for p in srcs {
            self.reason(p, Reason::RequiredMissing, format!("{ty} not created: {why}"));
        }
    }

    /// The Bundle is no entry: a Reference to it names it by its
    /// identifier (MSH-10). Without one, it points at the MessageHeader,
    /// the entry that stands for the message: the conversion's Provenance
    /// then says the message was converted, as the guide's own MSH
    /// Provenance targets the MessageHeader. With no MessageHeader either,
    /// the Reference goes, and survival judges what loses its last one.
    fn bundle_references(&mut self) {
        let identifier = self
            .resources
            .iter()
            .find(|r| r.bundle)
            .and_then(|b| b.node.field("identifier"))
            .and_then(|f| f.items.first())
            .map(|i| i.node.clone())
            .filter(Node::has_content);
        let header = self.resources.iter().position(|r| r.alive && !r.bundle && &*r.node.ty == "MessageHeader");
        let mut unnamed = 0;
        for r in self.resources.iter_mut().filter(|r| r.alive && !r.bundle) {
            r.node.walk_mut(&mut |n| {
                if n.target != Some(Target::Bundle) {
                    return;
                }
                n.target = None;
                match (&identifier, header) {
                    (Some(id), _) => {
                        let (fi, ii) = n.child("type", None, false, "uri", None).expect("not a choice");
                        n.fields[fi].items[ii].node.value = Some(PValue::Str("Bundle".into()));
                        let (fi, ii) = n.child("identifier", None, false, "Identifier", None).expect("not a choice");
                        n.fields[fi].items[ii].node = id.clone();
                    }
                    (None, Some(h)) => {
                        n.target = Some(Target::Res(h));
                        unnamed += 1;
                    }
                    (None, None) => unnamed += 1,
                }
            });
        }
        if unnamed > 0 {
            let instead = if header.is_some() { "refers to the MessageHeader instead" } else { "is left without that reference" };
            self.note(
                "bundle_unnamed",
                Severity::Warning,
                vec![],
                format!("MSH-10 (Message Control ID) has no value, so the Bundle has no identifier to be referred to by: what refers to it (the conversion's Provenance) {instead}"),
                Some(Position::field(0, 10, 0)),
            );
        }
    }

    /// Every entry missing an element R4 requires in it, as `Type.element`:
    /// none once survival has run (see [`Self::survive`]).
    pub fn incomplete(&self) -> Vec<String> {
        self.resources
            .iter()
            .filter(|r| r.alive && !r.bundle)
            .flat_map(|r| self.missing_required(&r.node).into_iter().map(move |m| format!("{}.{m}", r.node.ty)))
            .collect()
    }

    /// Phase 3: identical entities become one.
    pub fn merge(&mut self) -> usize {
        let mut merged = 0;
        loop {
            let mut seen: HashMap<String, usize> = HashMap::new();
            let mut any = false;
            for i in 0..self.resources.len() {
                let r = &self.resources[i];
                if !r.alive || !r.entity || !MERGED_TYPES.contains(&&*r.node.ty) {
                    continue;
                }
                let key = format!("{}|{}", r.node.ty, canonical(&r.node, &self.resources));
                match seen.get(&key) {
                    Some(&keep) => {
                        self.resources[i].alive = false;
                        self.resources[i].merged_into = Some(keep);
                        merged += 1;
                        any = true;
                    }
                    None => {
                        seen.insert(key, i);
                    }
                }
            }
            if !any {
                break;
            }
        }
        merged
    }

    /// The resource a reference to `i` lands on, after merging; None when
    /// it is no entry.
    pub fn landing(&self, mut i: usize) -> Option<usize> {
        while let Some(next) = self.resources[i].merged_into {
            i = next;
        }
        (self.resources[i].alive && !self.resources[i].bundle).then_some(i)
    }

    /// Phase 4: every Reference of every entry lands on an entry.
    pub fn dangling(&self) -> Vec<String> {
        let mut out = Vec::new();
        for r in self.resources.iter().filter(|r| r.alive && !r.bundle) {
            r.node.walk(&mut |n| match n.target {
                Some(Target::Res(t)) if self.landing(t).is_none() => out.push(format!("{} → {}", r.node.ty, self.resources[t].node.ty)),
                Some(Target::Bundle) => out.push(format!("{} → Bundle", r.node.ty)),
                _ => {}
            });
        }
        out
    }

    /// The message positions the Bundle holds a value of.
    pub fn covered(&self) -> super::report::PositionSet {
        let mut out = self.consumed.clone();
        for r in self.resources.iter().filter(|r| r.alive || r.merged_into.is_some()) {
            r.node.walk(&mut |n| {
                if let Some(p) = n.src {
                    out.insert(p);
                }
            });
        }
        out
    }
}

/// Whether `node` has element `name` (`event[x]`: any type of it).
fn has_element(node: &Node, name: &str) -> bool {
    match name.strip_suffix("[x]") {
        Some(base) => node.fields.iter().any(|f| f.choice.as_deref() == Some(base) && f.items.iter().any(|i| i.node.has_content())),
        None => node.field(name).is_some_and(|f| f.items.iter().any(|i| i.node.has_content())),
    }
}

/// Prune what cannot stay below `node`: links to resources that did not
/// survive, extensions without a value, codings without a code, elements
/// missing a required child, anything left empty. Removed elements that
/// carried message values are returned with why.
fn prune_children(
    node: &mut Node,
    required: &std::collections::BTreeMap<String, Vec<String>>,
    alive: &[bool],
    removed: &mut Vec<(String, Vec<Position>)>,
    merged: &mut Vec<Position>,
) {
    for f in &mut node.fields {
        // The same element written twice by the mapping goes once: two
        // rows linking the same resource (EVN's Provenance and MSH-4's
        // agent both target the MessageHeader; ORC and OBR both base the
        // report on the order), or the same message position written by
        // two rows. Distinct values that happen to be equal stay: `Smith^
        // John^John` has two given names, `98~98` two results.
        // Two codings of one concept are the exception: a CodeableConcept
        // coding the same thing twice says it once (IN1-10 and IN1-49 both
        // typing the subscriber id SN; a CWE whose alternate triplet
        // translates to its primary's code), and a constant coding goes
        // when a value of the message gives the same system and code.
        // Items are bucketed by a hash of their content and, but for
        // codings, by their positions: an item can only be the same as an
        // earlier one of its bucket, so a field with thousands of items (a
        // report's results, or one value repeated thousands of times, each
        // repetition from a place of its own) costs no more than a pass
        // over them.
        if f.rep && f.items.len() > 1 {
            let positions: Vec<Vec<Position>> = f
                .items
                .iter()
                .map(|i| {
                    let mut p = Vec::new();
                    i.node.walk(&mut |n| p.extend(n.src));
                    p.sort();
                    p
                })
                .collect();
            let mut keep = vec![true; f.items.len()];
            let mut seen: HashMap<(u64, Option<&[Position]>), Vec<usize>> = HashMap::new();
            // Codings by system and code: the first with values, and the
            // constant ones.
            let mut codings: std::collections::HashMap<CodingKey, CodingItems> = std::collections::HashMap::new();
            for (b, item) in f.items.iter().enumerate() {
                let node = &item.node;
                let coding = &*node.ty == "Coding";
                // Items of one bucket have the same positions, unless they
                // are codings, whose positions do not count.
                let bucket = seen.entry((content_hash(node), (!coding).then_some(positions[b].as_slice()))).or_default();
                let dup = bucket.iter().any(|&a| same(&f.items[a].node, node));
                if dup {
                    keep[b] = false;
                    continue;
                }
                bucket.push(b);
                if coding {
                    let key = (field_value(node, "system"), field_value(node, "code"));
                    if key.1.is_some() {
                        let entry = codings.entry(key).or_default();
                        if positions[b].is_empty() {
                            entry.1.push(b);
                        } else if entry.0.is_none() {
                            entry.0 = Some(b);
                        }
                    }
                }
            }
            for (valued, constants) in codings.into_values() {
                if valued.is_some() {
                    for c in constants {
                        keep[c] = false;
                    }
                }
            }
            if keep.iter().any(|k| !k) {
                for (b, k) in keep.iter().enumerate() {
                    if !k {
                        merged.extend(positions[b].iter().copied());
                    }
                }
                let mut k = keep.into_iter();
                Node::retain_items(f, |_| k.next().unwrap_or(true));
            }
        }
        Node::retain_items(f, |child| {
            prune_children(child, required, alive, removed, merged);
            if let Some(Target::Res(t)) = child.target {
                if !alive[t] {
                    child.target = None;
                }
            }
            let why = rejected(child, required);
            if let Some(why) = why {
                let mut srcs = Vec::new();
                child.walk(&mut |n| srcs.extend(n.src));
                if !srcs.is_empty() {
                    removed.push((why, srcs));
                }
                return false;
            }
            child.has_content()
        });
    }
    // R4 invariants between two elements of one type, which a failed
    // value can break: a Quantity's code needs its system (qty-3), a
    // ContactPoint's value its system (cpt-2).
    match &*node.ty {
        "Quantity" | "SimpleQuantity" | "Age" | "Duration" | "Count" | "Distance" if !has_element(node, "system") => {
            if let Some(f) = node.field_mut("code") {
                f.items.clear();
            }
        }
        "ContactPoint" if has_element(node, "value") && !has_element(node, "system") => {
            let (fi, ii) = node.child("system", None, false, "code", None).expect("not a choice");
            node.fields[fi].items[ii].node.value = Some(PValue::Str("other".into()));
        }
        _ => {}
    }
}

/// A Coding's system and code.
type CodingKey = (Option<PValue>, Option<PValue>);
/// The items of one system and code: the first with values of the message,
/// and the constant ones.
type CodingItems = (Option<usize>, Vec<usize>);

fn field_value(n: &Node, e: &str) -> Option<PValue> {
    n.field(e).and_then(|f| f.items.first()).and_then(|i| i.node.value.clone())
}

/// A hash of what [`same`] compares. The number of fields is fed too, so
/// that two different trees never feed the same sequence.
fn content_hash(n: &Node) -> u64 {
    use std::hash::{Hash, Hasher};
    fn feed(n: &Node, h: &mut std::collections::hash_map::DefaultHasher) {
        n.ty.hash(h);
        n.value.hash(h);
        n.target.hash(h);
        n.fields.len().hash(h);
        for f in &n.fields {
            f.name.hash(h);
            f.items.len().hash(h);
            for i in &f.items {
                feed(&i.node, h);
            }
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    feed(n, &mut h);
    h.finish()
}

/// The same element: type, value, link and children, positions aside.
fn same(a: &Node, b: &Node) -> bool {
    a.ty == b.ty
        && a.value == b.value
        && a.target == b.target
        && a.fields.len() == b.fields.len()
        && a.fields.iter().zip(&b.fields).all(|(x, y)| x.name == y.name && x.items.len() == y.items.len() && x.items.iter().zip(&y.items).all(|(i, j)| same(&i.node, &j.node)))
}

/// Why an element cannot stay, if it cannot.
fn rejected(n: &Node, required: &std::collections::BTreeMap<String, Vec<String>>) -> Option<String> {
    if !n.has_content() {
        return None;
    }
    match &*n.ty {
        "Extension" => {
            if !has_element(n, "url") {
                return Some("an extension without its URL".into());
            }
            let valued = n.fields.iter().any(|f| f.choice.as_deref() == Some("value") && f.items.iter().any(|i| i.node.has_content())) || has_element(n, "extension");
            if !valued {
                return Some("an extension without a value".into());
            }
        }
        "Coding" if !has_element(n, "code") && !has_element(n, "display") => return Some("a coding without a code".into()),
        // An identifier says nothing without its value (PL.11's assigner
        // for a PL.10 identifier the PL does not have).
        "Identifier" if !has_element(n, "value") => return Some("an identifier without its value".into()),
        // A unit without its number (OBX-6 beside an OBX-5 that is no
        // number) says nothing.
        "Quantity" | "SimpleQuantity" | "Age" | "Duration" | "Count" | "Distance" if !has_element(n, "value") && !has_element(n, "extension") => {
            return Some("a quantity without its value".into())
        }
        _ => {}
    }
    let missing: Vec<&String> = required.get(&*n.ty).map(|r| r.iter().filter(|e| !has_element(n, e)).collect()).unwrap_or_default();
    if !missing.is_empty() && !n.resource {
        let names: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
        return Some(format!("{} needs {}, for which the message gives no value FHIR can use", n.ty, names.join(", ")));
    }
    None
}

/// The content of a resource without its id, references by where they
/// land: what makes two entities the same.
fn canonical(node: &Node, resources: &[Resource]) -> String {
    struct Cx<'a>(&'a [Resource]);
    impl JsonContext for Cx<'_> {
        fn order(&self, _: &str) -> Option<&[String]> {
            None
        }
        fn reference(&self, t: Target) -> Option<String> {
            match t {
                Target::Res(mut i) => {
                    while let Some(n) = self.0[i].merged_into {
                        i = n;
                    }
                    Some(format!("#{i}"))
                }
                Target::Bundle => None,
            }
        }
    }
    let mut copy = node.clone();
    copy.walk_mut(&mut |n| n.src = None);
    to_json(&copy, &Cx(resources))
}
