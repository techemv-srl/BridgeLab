//! Filling resources from a message: the guide's rows applied, segment by
//! segment, into the resource trees (the first phase of a conversion; the
//! others are in [`super::post`]).
//!
//! # Instances
//!
//! A row's path names the instance of each repeating element it writes:
//!
//! - `[n]` is a slot: rows naming the same number fill the same instance.
//!   Numbers belong to one *application* of a map (one segment, one value
//!   of a data type): PID's `extension[1]` and PD1's, both on Patient[1],
//!   are two Extensions.
//! - No number on an element that some row of the map goes *into*
//!   (`name` beside `name.given[1]`, `contact` beside `contact.telecom`) is
//!   the one unnumbered instance of the application. No number on an
//!   element only ever written as a whole (`contact.telecom` with XTN, a
//!   repeating primitive) is a new instance for each value.
//! - A repeating field gives each repetition its own instance of the first
//!   element its rows own: the first numbered one (`identifier[2]` for
//!   PID-3, `telecom[1]` for PID-13 and its `use` row), or the first
//!   unnumbered one only that field's rows write (`identifier` for OBX-21).
//!   An element shared with other fields (`contact`) is not split.
//! - `[each]` is one instance per repetition; `[a-b]` is every existing
//!   instance in the range.
//! - Instances are numbered by the repetitions holding a value, in order:
//!   empty and HL7 null ones are skipped, so `~a~b`, `a~~b` and `""~a~b`
//!   convert as `a~b` does.
//!
//! # Resources
//!
//! A message row names its resource `Patient[1]`. The key lives in the
//! scope of the segment that creates it (see [`super::structure`]) and is
//! found from inner scopes, so PD1, PV1 and NK1 all fill the Patient PID
//! made. A path step `sender(Organization)` makes a resource that belongs
//! to that Reference; `partOf(Location[6])` one numbered within the map
//! application.

use std::collections::HashMap;
use std::rc::Rc;

use super::cond::{compared, describe, holds, Facts};
use super::model::{Cond, Index, MappingSet, MessageRow, Part, Path, RefTarget, ResKey, Row, RowMap, SrcRef, Step, Var};
use super::options::ConvertOptions;
use super::policy::{hd_system, policy, Policy};
use super::primitives::{to_primitive, Zones};
use super::report::{Location, Note, Position, PositionMap, PositionSet, Reason, Severity};
use super::structure::{Matched, ScopeId};
use super::tree::{is_primitive, Node, PValue, Refused, Target};
use super::view::{Val, View};
use super::vocab::{in_value_set, system_uri, v2_media_type, Lookup, Vocab};

/// A node of a resource tree, by the indexes leading to it. Items are only
/// appended while resources are filled, so the indexes stay valid.
#[derive(Debug, Clone)]
pub(crate) struct NodeRef {
    pub res: usize,
    pub path: Vec<(u32, u32)>,
}

impl NodeRef {
    fn root(res: usize) -> NodeRef {
        NodeRef { res, path: Vec::new() }
    }
}

/// A resource being built.
#[derive(Debug)]
pub(crate) struct Resource {
    pub node: Node,
    /// The n-th resource of its type made, for its id.
    pub ordinal: u32,
    pub alive: bool,
    /// Merged into this identical resource.
    pub merged_into: Option<usize>,
    /// The segment that made it.
    pub origin: Option<Position>,
    /// Made by a path step (an Organization for an assigner): a candidate
    /// for merging with an identical one.
    pub entity: bool,
    /// The Bundle itself (MSH[Bundle]), which is no entry.
    pub bundle: bool,
    /// The resource whose path made it (an assigner's Organization: the
    /// Patient's): its values count for that resource too.
    pub parent: Option<usize>,
    /// Made to hold values of the message: without any, it is not kept.
    /// False for what only constants fill (the transformation's
    /// Provenance) and for the converter's Device.
    pub holds_data: bool,
}

/// How a step of a row's path picks its instance (see the module comment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The element does not repeat.
    Single,
    Slot(u32),
    Each,
    Range(u32, u32),
    /// The unnumbered instance of the application.
    Shared,
    /// A new instance for each value.
    Fresh,
}

#[derive(Debug)]
struct RowInfo {
    kinds: Vec<Kind>,
    /// The step a repeating field's repetitions each get their own instance of.
    split: Option<usize>,
    /// The row writes into `[each]` instances.
    each: bool,
}

/// What the converter knows about one map's rows, computed once.
#[derive(Debug)]
struct MapInfo {
    rows: Vec<RowInfo>,
}

fn render_step(s: &Step) -> String {
    let mut t = s.e.clone();
    if let Some(i) = s.i {
        t.push_str(&format!("[{i}]"));
    }
    if let Some(r) = &s.reference {
        t.push_str(&format!("({}{})", r.t, r.n.map(|n| format!("[{n}]")).unwrap_or_default()));
    }
    t
}

fn prefixes(path: &Path) -> Vec<String> {
    let mut acc = match path.at {
        Some(i) => format!("[{i}]"),
        None => String::new(),
    };
    path.steps
        .iter()
        .map(|s| {
            acc.push('.');
            acc.push_str(&render_step(s));
            acc.clone()
        })
        .collect()
}

impl MapInfo {
    fn of(map: &RowMap) -> MapInfo {
        let mut inner: std::collections::HashSet<String> = Default::default();
        let mut sources: HashMap<String, std::collections::BTreeSet<Option<u32>>> = HashMap::new();
        for row in &map.rows {
            let p = prefixes(&row.t);
            for (i, pre) in p.iter().enumerate() {
                if i + 1 < p.len() {
                    inner.insert(pre.clone());
                }
                sources.entry(pre.clone()).or_default().insert(row.src);
            }
        }
        let rows = map
            .rows
            .iter()
            .map(|row| {
                let p = prefixes(&row.t);
                let kinds: Vec<Kind> = row
                    .t
                    .steps
                    .iter()
                    .zip(&p)
                    .map(|(s, pre)| match (s.rep, s.i) {
                        (false, _) => Kind::Single,
                        (true, Some(Index::Slot(n))) => Kind::Slot(n),
                        (true, Some(Index::Each)) => Kind::Each,
                        (true, Some(Index::Range(a, b))) => Kind::Range(a, b),
                        (true, None) if inner.contains(pre) => Kind::Shared,
                        (true, None) => Kind::Fresh,
                    })
                    .collect();
                let split = kinds.iter().zip(&p).position(|(k, pre)| match k {
                    Kind::Slot(_) | Kind::Each => true,
                    Kind::Shared => sources.get(pre).is_some_and(|s| s.len() == 1),
                    _ => false,
                });
                let each = kinds.contains(&Kind::Each);
                RowInfo { kinds, split, each }
            })
            .collect();
        MapInfo { rows }
    }
}

/// Kinds for a path no map describes (a message row's `via` and
/// References): an unnumbered repeating element is the application's one.
fn plain_kinds(path: &Path) -> RowInfo {
    RowInfo {
        kinds: path
            .steps
            .iter()
            .map(|s| match (s.rep, s.i) {
                (false, _) => Kind::Single,
                (true, Some(Index::Slot(n))) => Kind::Slot(n),
                (true, Some(Index::Each)) => Kind::Each,
                (true, Some(Index::Range(a, b))) => Kind::Range(a, b),
                (true, None) => Kind::Shared,
            })
            .collect(),
        split: None,
        each: false,
    }
}

/// Why a value was not used, kept as what it refers to and put in words
/// only for the values the report shows (most conditions that do not hold
/// are about values another row converts).
#[derive(Debug, Clone)]
pub(crate) enum Why<'s> {
    Text(String),
    Static(&'static str),
    /// A row of a map applies only under this condition.
    Cond { row: &'s str, cond: &'s Cond },
    /// A row applies only under this narrative condition.
    Narr { row: &'s str, text: &'s str },
    /// A message row's map does not apply, under this condition.
    MapCond { map: &'s str, cond: &'s Cond },
    MapNarr { map: &'s str, text: &'s str },
    /// The import left the row out.
    Dropped(&'s super::model::DroppedRow),
}

impl Why<'_> {
    pub fn render(&self) -> String {
        match self {
            Why::Text(t) => t.clone(),
            Why::Static(t) => t.to_string(),
            Why::Cond { row, cond } => format!("{row} maps it only if {}", describe(cond)),
            Why::Narr { row, text } => format!("{row} maps it only \"{}\"", text.trim()),
            Why::MapCond { map, cond } => format!("{map} applies only if {}", describe(cond)),
            Why::MapNarr { map, text } => format!("{map} applies only \"{}\"", text.trim()),
            Why::Dropped(d) => dropped_reason(d).1,
        }
    }
}

impl From<String> for Why<'_> {
    fn from(t: String) -> Self {
        Why::Text(t)
    }
}

/// A Reference a message row asks for, set once every resource exists.
#[derive(Debug)]
pub(crate) struct PendingRef<'s> {
    pub row: &'s super::model::RefAssign,
    pub scope: ScopeId,
    /// The application of the row's `via`, for references into what it made.
    pub via_app: Option<u32>,
    pub via_first: Option<&'s str>,
    pub segment: usize,
}

/// Where a data type map's paths start.
#[derive(Clone)]
enum Host {
    /// This node.
    Node(NodeRef),
    /// The instances of a repeating element (`name`), `at` picking one.
    Element { parent: NodeRef, step: Step, key: String },
    /// Resources referenced from one Reference (`location(Location)`),
    /// `at` picking one (PL's six levels).
    Resources { reference: NodeRef, ty: String },
}

/// The context a value is read in.
#[derive(Clone)]
struct Ctx<'m> {
    /// The segment the map applies to.
    seg: usize,
    scope: ScopeId,
    /// The field being converted, and the repetition.
    field: Option<(u32, usize)>,
    /// The values data type maps are being applied to, outermost first,
    /// with the data type's name (`XTN`).
    dts: Vec<(String, Val<'m>)>,
    /// Writing the `[each]` instance of this number: other fields that
    /// repeat are read at their value of this number (OBX-6's units for
    /// the component of OBX-5's second value check OBX-5's second value).
    instance: Option<usize>,
}

pub(crate) struct Engine<'m, 's> {
    pub set: &'s MappingSet,
    pub opts: &'s ConvertOptions,
    pub view: View<'m>,
    pub matched: Matched<'s>,
    pub zones: Zones,
    pub resources: Vec<Resource>,
    /// Message-level keys (`Patient[1]`) by scope.
    keys: HashMap<(ScopeId, String), usize>,
    /// Resources numbered within one application (`Location[6]`), by
    /// application and type: each number with its resource. Kept by
    /// application, so that the resources of one are read without going
    /// through those of every other (a field repeated thousands of times
    /// is an application per repetition).
    app_res: HashMap<(u32, String), Vec<(u32, usize)>>,
    ordinals: HashMap<String, u32>,
    next_app: u32,
    infos: HashMap<String, Rc<MapInfo>>,
    pub notes: Vec<Note>,
    /// The strongest reason recorded for each place a value was not used.
    pub reasons: PositionMap<(Reason, Why<'s>)>,
    pub pending: Vec<PendingRef<'s>>,
    pub converter_device: Option<usize>,
    pub now: String,
    /// Coding system names FHIR has no URI for, reported once each.
    unknown_systems: std::collections::BTreeSet<String>,
    /// Codes a concept map has no translation for, kept as sent without a
    /// system: reported once each (concept map, code).
    untranslated: std::collections::BTreeSet<(String, String)>,
    /// Text values joined from several repetitions (see `joins_text`).
    joined: Vec<(String, Position)>,
    /// Values a row that applied read to decide what to write (a condition
    /// comparing them, a code looked up with its system): converted, as
    /// part of what was written.
    pub consumed: PositionSet,
    /// Links reported as impossible, once per pair of keys.
    missing_links: std::collections::HashSet<(String, String)>,
    fields_read: HashMap<String, Rc<Vec<u32>>>,
    vocabs: HashMap<&'s str, Rc<Vocab<'s>>>,
}

impl<'m, 's> Engine<'m, 's> {
    pub fn new(set: &'s MappingSet, opts: &'s ConvertOptions, view: View<'m>, matched: Matched<'s>, zones: Zones, now: String) -> Self {
        Engine {
            set,
            opts,
            view,
            matched,
            zones,
            resources: Vec::new(),
            keys: HashMap::new(),
            app_res: HashMap::new(),
            ordinals: HashMap::new(),
            next_app: 0,
            infos: HashMap::new(),
            notes: Vec::new(),
            reasons: PositionMap::default(),
            pending: Vec::new(),
            converter_device: None,
            now,
            unknown_systems: Default::default(),
            untranslated: Default::default(),
            joined: Vec::new(),
            consumed: Default::default(),
            missing_links: Default::default(),
            fields_read: HashMap::new(),
            vocabs: HashMap::new(),
        }
    }

    pub fn location(&self, p: Position) -> Location {
        Location { position: p, segment: self.view.segment_type(p.segment_index as usize).to_string() }
    }

    pub fn note(&mut self, code: &'static str, severity: Severity, params: Vec<(&'static str, String)>, message: String, at: Option<Position>) {
        let location = at.map(|p| self.location(p));
        self.notes.push(Note { code, severity, params: params.into_iter().collect(), message, location });
    }

    /// Record why the value at `p` was not used, keeping the strongest.
    pub fn reason(&mut self, p: Position, reason: Reason, why: impl Into<Why<'s>>) {
        use std::collections::hash_map::Entry;
        match self.reasons.entry(p) {
            Entry::Occupied(mut e) => {
                if reason.rank() > e.get().0.rank() {
                    e.insert((reason, why.into()));
                }
            }
            Entry::Vacant(e) => {
                e.insert((reason, why.into()));
            }
        }
    }

    /// A concept map of the data, indexed once per conversion.
    fn vocab(&mut self, name: &str) -> Rc<Vocab<'s>> {
        let set: &'s MappingSet = self.set;
        let (key, map) = set.vocab.get_key_value(name).expect("the data's references resolve");
        self.vocabs.entry(key.as_str()).or_insert_with(|| Rc::new(Vocab::new(map))).clone()
    }

    fn app(&mut self) -> u32 {
        self.next_app += 1;
        self.next_app
    }

    fn info(&mut self, name: &str, map: &RowMap) -> Rc<MapInfo> {
        self.infos.entry(name.to_string()).or_insert_with(|| Rc::new(MapInfo::of(map))).clone()
    }

    pub fn new_resource(&mut self, ty: &str, origin: Option<Position>, entity: bool) -> usize {
        let ord = self.ordinals.entry(ty.to_string()).or_insert(0);
        *ord += 1;
        let mut node = Node::new(ty);
        node.resource = true;
        self.resources.push(Resource { node, ordinal: *ord, alive: true, merged_into: None, origin, entity, bundle: false, parent: None, holds_data: true });
        self.resources.len() - 1
    }

    pub fn node_mut(&mut self, r: &NodeRef) -> &mut Node {
        let mut n = &mut self.resources[r.res].node;
        for &(fi, ii) in &r.path {
            n = &mut n.fields[fi as usize].items[ii as usize].node;
        }
        n
    }

    fn node(&self, r: &NodeRef) -> &Node {
        let mut n = &self.resources[r.res].node;
        for &(fi, ii) in &r.path {
            n = &n.fields[fi as usize].items[ii as usize].node;
        }
        n
    }

    // -----------------------------------------------------------------
    // Resources by key
    // -----------------------------------------------------------------

    fn key_text(k: &ResKey) -> String {
        if k.each {
            format!("{}[each]", k.t)
        } else {
            format!("{}[{}]", k.t, k.n.unwrap_or(1))
        }
    }

    /// The resource a message key names, seen from `scope`.
    pub fn find(&self, scope: ScopeId, k: &ResKey) -> Option<usize> {
        let text = Self::key_text(k);
        self.matched.chain(scope).find_map(|s| self.keys.get(&(s, text.clone())).copied())
    }

    /// The resource a message row writes to. A row that adds to a resource
    /// (NK1 giving Patient[1] a contact) finds it in its own scope or any
    /// around it. A row that makes one (it links it to the patient or what
    /// it records, see [`makes_resource`]) finds it only in its own scope:
    /// each INSURANCE group's IN1 makes its own Coverage[1], not more of
    /// the one PV1-20 made at the message's root.
    fn find_or_create(&mut self, scope: ScopeId, k: &ResKey, origin: Position, makes: bool) -> usize {
        if !k.each {
            let found = if makes { self.keys.get(&(scope, Self::key_text(k))).copied() } else { self.find(scope, k) };
            if let Some(r) = found {
                return r;
            }
        }
        let r = self.new_resource(&k.t, Some(origin), false);
        if k.t == "Bundle" {
            self.resources[r].bundle = true;
        }
        self.keys.insert((scope, Self::key_text(k)), r);
        r
    }

    fn app_resource(&mut self, app: u32, ty: &str, n: u32, origin: Option<Position>, parent: usize) -> usize {
        if let Some(r) = self.app_levels(app, ty).iter().find(|(m, _)| *m == n).map(|(_, r)| *r) {
            return r;
        }
        let r = self.new_resource(ty, origin, true);
        self.resources[r].parent = Some(parent);
        self.set_app_level(app, ty, n, r);
        r
    }

    /// The resources numbered within the application `app` of type `ty`,
    /// with their numbers.
    fn app_levels(&self, app: u32, ty: &str) -> &[(u32, usize)] {
        self.app_res.get(&(app, ty.to_string())).map_or(&[], Vec::as_slice)
    }

    /// Resource `r` is number `n` of type `ty` within the application
    /// `app`, in place of any other.
    fn set_app_level(&mut self, app: u32, ty: &str, n: u32, r: usize) {
        let levels = self.app_res.entry((app, ty.to_string())).or_default();
        match levels.iter_mut().find(|(m, _)| *m == n) {
            Some(level) => level.1 = r,
            None => levels.push((n, r)),
        }
    }

    pub fn converter_device(&mut self) -> usize {
        if let Some(d) = self.converter_device {
            return d;
        }
        let d = self.new_resource("Device", None, false);
        self.resources[d].holds_data = false;
        let version = self.opts.converter_version.clone().unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        let root = NodeRef::root(d);
        let name = self.plain_child(&root, "deviceName", true, "Device.deviceName");
        self.set_child(&name, "name", "string", PValue::Str("BridgeLab".into()));
        self.set_child(&name, "type", "code", PValue::Str("manufacturer-name".into()));
        self.set_child(&root, "manufacturer", "string", PValue::Str("TECHEMV SRL".into()));
        let v = self.plain_child(&root, "version", true, "Device.version");
        self.set_child(&v, "value", "string", PValue::Str(version));
        self.converter_device = Some(d);
        d
    }

    fn plain_child(&mut self, at: &NodeRef, name: &str, rep: bool, ty: &str) -> NodeRef {
        let (fi, ii) = self.node_mut(at).child(name, None, rep, ty, None).expect("no choice");
        let mut r = at.clone();
        r.path.push((fi as u32, ii as u32));
        r
    }

    fn set_child(&mut self, at: &NodeRef, name: &str, ty: &str, v: PValue) {
        let c = self.plain_child(at, name, false, ty);
        self.node_mut(&c).value = Some(v);
    }

    // -----------------------------------------------------------------
    // Phase 1: the message rows, segment by segment
    // -----------------------------------------------------------------

    pub fn fill(&mut self) {
        // Segments out of order are converted at their place, after the
        // others: an NK1 sent before PID adds its contact to the Patient
        // PID makes rather than making one of its own.
        let segments = &self.matched.segments;
        let order: Vec<usize> = (0..segments.len()).filter(|&i| !segments[i].out_of_order).chain((0..segments.len()).filter(|&i| segments[i].out_of_order)).collect();
        for i in order {
            let m = self.matched.segments[i];
            let Some(node) = m.node else { continue };
            // Fields a row's condition left out, and maps that applied here.
            let mut alternatives: Vec<Position> = Vec::new();
            let mut applied: Vec<&str> = Vec::new();
            for row in &node.rows {
                // Without Provenance, nor what only Provenance points at
                // (the converter's Device, the sending software's).
                if !self.opts.include_provenance && row.res.t == "Provenance" {
                    // On the fields the map reads: the others of the
                    // segment (EVN-1) the guide maps to nothing at all.
                    self.skipped_fields(i, &row.map, Reason::NarrativePolicyOff, Why::Static(PROVENANCE_OFF));
                    continue;
                }
                let at = Position::segment(i as u32);
                let ctx = Ctx { seg: i, scope: m.scope, field: None, dts: Vec::new(), instance: None };
                if let Some(c) = &row.when {
                    if !holds(c, &self.facts(&ctx)) {
                        alternatives.extend(self.skipped_map(i, &row.map, Reason::ConditionFalse, Why::MapCond { map: &row.map, cond: c }));
                        continue;
                    }
                }
                if let Some(text) = &row.narr {
                    if !self.policy_allows(text, &ctx, None) {
                        self.skipped_map(i, &row.map, Reason::NarrativePolicyOff, Why::MapNarr { map: &row.map, text });
                        continue;
                    }
                }
                // A repeating segment whose map only adds repeating elements
                // (DG1's diagnoses to EpisodeOfCare[1], PRT's participants
                // to CareTeam[1]) adds them to one resource, made in the
                // scope around the repetitions: the same key is the same
                // resource, and DG1-15's rank orders one list.
                let makes = makes_resource(row);
                let scope = if makes && node.rep && self.adds_only_repeating(&row.map) {
                    self.matched.scopes[m.scope].parent.unwrap_or(m.scope)
                } else {
                    m.scope
                };
                let res = self.find_or_create(scope, &row.res, at, makes);
                // A resource only constants fill (the transformation's
                // Provenance) is kept without values of the message.
                if !self.set.segments.get(&row.map).is_some_and(|map| map.rows.iter().any(|r| r.src.is_some())) && self.resources[res].node.fields.is_empty() {
                    self.resources[res].holds_data = false;
                }
                let mut host = NodeRef::root(res);
                let mut via_app = None;
                if let Some(via) = &row.via {
                    let app = self.app();
                    via_app = Some(app);
                    let info = plain_kinds(via);
                    match self.walk(&host, via, &info, app, 1, at, via.steps.len()) {
                        Ok(r) => {
                            // What the via made is the message's resource of
                            // that type too, for the row's References.
                            if let Some(t) = via.steps.last().and_then(|s| s.reference.as_ref()) {
                                let k = ResKey { t: t.t.clone(), n: Some(t.n.unwrap_or(1)), each: false };
                                self.keys.entry((m.scope, Self::key_text(&k))).or_insert(r.res);
                            }
                            host = r;
                        }
                        Err(e) => {
                            self.segment_reason(i, Reason::DroppedByQuality, format!("{}: {e:?}", row.o));
                            continue;
                        }
                    }
                }
                // The map's segment: its own (MSH[Provenance-Operator] on
                // EVN reads MSH).
                let map_seg = row.map.split('[').next().unwrap_or("");
                let seg = if self.view.segment_type(i) == map_seg {
                    Some(i)
                } else {
                    self.matched.find_segment(m.scope, |j| self.view.segment_type(j) == map_seg)
                };
                if let Some(seg) = seg {
                    let ctx = Ctx { seg, scope: m.scope, field: None, dts: Vec::new(), instance: None };
                    self.apply_segment_map(&row.map, &host, &ctx);
                    if seg == i {
                        applied.push(&row.map);
                    }
                }
                for r in &row.refs {
                    self.pending.push(PendingRef {
                        row: r,
                        scope: m.scope,
                        via_app,
                        via_first: row.via.as_ref().and_then(|v| v.steps.first()).map(|s| s.e.as_str()),
                        segment: i,
                    });
                }
            }
            // A field the map that applied reads is explained by that map,
            // not by the condition of an alternative that did not apply (an
            // OBX with one value is no component Observation).
            for p in alternatives {
                let read = applied.iter().any(|m| self.map_fields(m).is_some_and(|f| f.contains(&(p.field as u32))));
                if read && self.reasons.get(&p).is_some_and(|(r, _)| *r == Reason::ConditionFalse) {
                    self.reasons.remove(&p);
                }
            }
        }
    }

    fn input_position(&self, v: JoinedOrVal<'m>) -> Position {
        match v {
            JoinedOrVal::Val(v) => v.position,
            JoinedOrVal::Joined(i) => self.joined[i].1,
        }
    }

    fn consume_compared(&mut self, when: Option<&Cond>, ctx: &Ctx<'m>) {
        let Some(w) = when else { return };
        let mut refs = Vec::new();
        compared(w, &mut refs);
        for r in refs {
            if let Some(v) = self.facts(ctx).resolve(r) {
                if v.is_valued() {
                    self.consumed.insert(v.position);
                }
            }
        }
    }

    fn segment_reason(&mut self, seg: usize, reason: Reason, why: impl Into<Why<'s>>) {
        self.reason(Position::segment(seg as u32), reason, why);
    }

    /// A message row that did not apply: the fields its map would have read
    /// get its reason (OBR-16 goes to the ServiceRequest, off by default).
    /// Returns the positions given the reason.
    fn skipped_map(&mut self, seg: usize, map: &str, reason: Reason, why: Why<'s>) -> Vec<Position> {
        self.segment_reason(seg, reason, why.clone());
        self.skipped_fields(seg, map, reason, why)
    }

    /// The reason of a message row that did not apply, on the fields its
    /// map would have read only.
    fn skipped_fields(&mut self, seg: usize, map: &str, reason: Reason, why: Why<'s>) -> Vec<Position> {
        let Some(fields) = self.map_fields(map) else { return Vec::new() };
        let mut out = Vec::new();
        for &f in fields.iter() {
            if self.view.field(seg, f).is_some_and(|fv| fv.count() > 0) {
                let p = Position::field(seg as u32, f as u16, 0);
                self.reason(p, reason, why.clone());
                out.push(p);
            }
        }
        out
    }

    /// Whether every row of a segment map writes into an element that
    /// repeats (its path's first step), so that applying it again adds to
    /// a resource rather than overwriting it.
    fn adds_only_repeating(&self, map: &str) -> bool {
        self.set.segments.get(map).is_some_and(|m| !m.rows.is_empty() && m.rows.iter().all(|r| r.t.steps.first().is_some_and(|s| s.rep)))
    }

    /// The fields a segment map reads, once per map.
    fn map_fields(&mut self, map: &str) -> Option<Rc<Vec<u32>>> {
        if let Some(f) = self.fields_read.get(map) {
            return Some(f.clone());
        }
        let m = self.set.segments.get(map)?;
        let fields: std::collections::BTreeSet<u32> = m.rows.iter().filter_map(|r| r.src).collect();
        let fields = Rc::new(fields.into_iter().collect::<Vec<_>>());
        self.fields_read.insert(map.to_string(), fields.clone());
        Some(fields)
    }

    fn facts<'a>(&'a self, ctx: &'a Ctx<'m>) -> EngineFacts<'a, 'm, 's> {
        EngineFacts { eng: self, ctx }
    }

    /// Whether a narrative condition applies, by the converter's policy.
    /// `value` is the value the row reads, for the policies that look at it.
    fn policy_allows(&self, text: &str, ctx: &Ctx<'m>, value: Option<(&Row, Val<'m>)>) -> bool {
        match policy(text) {
            None | Some(Policy::Never) => false,
            Some(Policy::Always) => true,
            Some(Policy::Option(f)) => f(self.opts),
            Some(Policy::When(c)) => holds(&c, &self.facts(ctx)),
            Some(Policy::SourceFacility) => {
                self.opts.include_provenance
                    && holds(&Cond::Valued(super::model::Operand::Ref(SrcRef { seg: Some("MSH".into()), f: Some(4), ..Default::default() })), &self.facts(ctx))
            }
            Some(Policy::HdIsSystem) => value.is_some_and(|(_, v)| self.hd_system_of(v).is_some()),
            Some(Policy::HdIsOrganization) => value.is_some_and(|(_, v)| self.hd_system_of(v).is_none()),
            Some(Policy::Positive) => value.is_some_and(|(_, v)| self.text(v).parse::<f64>().is_ok_and(|n| n > 0.0)),
            // Decided where the host is known (see apply_dt).
            Some(Policy::HostRepeats) => true,
        }
    }

    fn hd_system_of(&self, hd: Val<'m>) -> Option<String> {
        hd_system(&self.text(hd.part(2)), &self.text(hd.part(3)))
    }

    /// The text of a value: its first simple value, escapes resolved,
    /// trimmed.
    pub fn text(&self, v: Val<'m>) -> String {
        if !v.is_valued() {
            return String::new();
        }
        self.view.text_of(v.first_raw()).0.trim().to_string()
    }

    /// The text of a value for writing, with a note for escapes kept.
    fn text_noted(&mut self, v: Val<'m>) -> String {
        self.text_whole(v).trim().to_string()
    }

    /// The text of a value with escapes resolved and nothing trimmed (the
    /// text of an attachment, whose spaces and line breaks are content),
    /// with a note for escapes kept.
    fn text_whole(&mut self, v: Val<'m>) -> String {
        let (t, kept) = self.view.text_of(v.first_raw());
        for k in kept {
            self.note(
                "escape_kept",
                Severity::Info,
                vec![("sequence", k.sequence.clone())],
                format!("The escape sequence {} cannot be resolved without the sender's character set setup; it is kept as written", k.sequence),
                Some(v.position),
            );
        }
        t
    }

    // -----------------------------------------------------------------
    // Segment and data type maps
    // -----------------------------------------------------------------

    fn apply_segment_map(&mut self, name: &str, host: &NodeRef, ctx: &Ctx<'m>) {
        let Some(map) = self.set.segments.get(name) else { return };
        let info = self.info(name, map);
        let app = self.app();
        // `[each]` instances: one per repetition of the field that repeats
        // most among the rows writing them (OBX-5's values in a component
        // OBX). A row reading a field with one value writes it into every
        // instance (OBX-3's code, OBX-6's units into each component).
        let instances = map
            .rows
            .iter()
            .zip(&info.rows)
            .filter(|(r, ri)| ri.each && r.src.is_some())
            .filter_map(|(r, _)| self.view.field(ctx.seg, r.src?))
            .map(|f| f.count())
            .max()
            .unwrap_or(0);
        // Field repetitions some row applied to, and the rows' conditions
        // that failed on one.
        let mut applied_fields: std::collections::HashSet<(u32, usize)> = Default::default();
        let mut failed: Vec<(u32, usize, Position)> = Vec::new();
        for (k, row) in map.rows.iter().enumerate() {
            let ri = &info.rows[k];
            match row.src {
                None => {
                    let mut c = ctx.clone();
                    c.field = None;
                    if row.when.as_ref().is_none_or(|w| holds(w, &self.facts(&c))) && row.narr.as_deref().is_none_or(|t| self.policy_allows(t, &c, None)) {
                        self.apply_row(row, ri, &Host::Node(host.clone()), app, 1, None, &c);
                    }
                }
                Some(f) => {
                    let Some(field) = self.view.field(ctx.seg, f) else {
                        self.constant_without_value(row, ri, host, app, ctx, f);
                        continue;
                    };
                    let reps: Vec<(usize, Val<'m>)> = field.valued_reps().collect();
                    if reps.iter().all(|(_, v)| !v.is_valued()) {
                        for (_, v) in &reps {
                            self.reason(v.position, Reason::Hl7Null, Why::Static(NULL_NOTE));
                        }
                        self.constant_without_value(row, ri, host, app, ctx, f);
                        continue;
                    }
                    for (_, v) in reps.iter().filter(|(_, v)| !v.is_valued()) {
                        self.reason(v.position, Reason::Hl7Null, Why::Static(NULL_NOTE));
                    }
                    let text_joined = self.joins_text(ctx, f, row);
                    // Instances are numbered by the values alone: the k-th
                    // repetition holding a value is instance k, wherever it
                    // sits. Numbering by position would put `~98~105`'s
                    // values in components 2 and 3 while OBX-3's code goes
                    // to 1 and 2, and an empty or `""` repetition would
                    // shift every key after it (`98~~105`).
                    // (instance written, repetition read, its value)
                    let valued: Vec<(usize, Val<'m>)> = reps.iter().copied().filter(|(_, v)| v.is_valued()).collect();
                    let targets: Vec<(usize, usize, Val<'m>)> = if ri.each && valued.len() == 1 && instances > 1 {
                        (1..=instances).map(|k| (k, valued[0].0, valued[0].1)).collect()
                    } else {
                        valued.iter().enumerate().map(|(i, &(r, v))| (i + 1, r, v)).collect()
                    };
                    for (instance, r, v) in targets {
                        // Joined text is written once, as the first value.
                        if text_joined && instance != 1 {
                            continue;
                        }
                        let mut c = ctx.clone();
                        c.field = Some((f, r));
                        c.instance = ri.each.then_some(instance);
                        // A row writing only a constant reads nothing of the
                        // value: its condition explains a value that is one
                        // simple value (DG1-21 A), not the components of a
                        // composite one (PV1-3.6 beside the location's status).
                        let explains = !constant_only(row) || single_leaf(v);
                        if let Some(w) = &row.when {
                            if !holds(w, &self.facts(&c)) {
                                if explains {
                                    self.reason(v.position, Reason::ConditionFalse, Why::Cond { row: &row.o, cond: w });
                                    failed.push((f, r, v.position));
                                }
                                continue;
                            }
                        }
                        if let Some(t) = &row.narr {
                            if !self.policy_allows(t, &c, Some((row, v))) {
                                if explains {
                                    self.reason(v.position, Reason::NarrativePolicyOff, Why::Narr { row: &row.o, text: t });
                                    failed.push((f, r, v.position));
                                }
                                continue;
                            }
                        }
                        applied_fields.insert((f, r));
                        if row.error {
                            self.error_row(row, v);
                            continue;
                        }
                        self.consume_compared(row.when.as_ref(), &c);
                        let value = if text_joined { JoinedOrVal::Joined(field_text_joined(self, ctx.seg, f)) } else { JoinedOrVal::Val(v) };
                        self.apply_row(row, ri, &Host::Node(host.clone()), app, instance, Some(value), &c);
                    }
                }
            }
        }
        // A value another row converted is not explained by the conditions
        // of the rows that did not apply to it: what it leaves out (ED.1 of
        // an ED value) is what the row that applied does not map.
        for (f, r, p) in failed {
            if applied_fields.contains(&(f, r)) && self.reasons.get(&p).is_some_and(|(why, _)| matches!(why, Reason::ConditionFalse | Reason::NarrativePolicyOff)) {
                self.reasons.remove(&p);
            }
        }
        if name.starts_with("OBX[") && self.view.segment_type(ctx.seg) == "OBX" {
            self.obx_value_type(ctx, map, &applied_fields);
        }
        // Rows the import left out, for the fields they would have read.
        for d in &map.dropped {
            let Some(f) = d.src else { continue };
            let Some(field) = self.view.field(ctx.seg, f) else { continue };
            for (r, v) in field.valued_reps().collect::<Vec<_>>() {
                let mut c = ctx.clone();
                c.field = Some((f, r));
                if d.when.as_ref().is_none_or(|w| holds(w, &self.facts(&c))) {
                    self.reason(v.position, dropped_reason(d).0, Why::Dropped(d));
                }
            }
        }
    }

    /// OBX-2 names the type of OBX-5, which the rows for OBX-5 test: it is
    /// part of how the value is read, not a value of its own. When no row
    /// takes OBX-5, that is said on OBX-5: the condition of the guide's row
    /// for its type that did not hold (an ED whose ED.4 names no encoding
    /// the row takes), or that the guide maps no value of that type (or
    /// none without one).
    fn obx_value_type(&mut self, ctx: &Ctx<'m>, map: &'s RowMap, applied: &std::collections::HashSet<(u32, usize)>) {
        let ty = self.view.field(ctx.seg, 2).and_then(|f| f.first_valued());
        if let Some(t) = ty {
            self.consumed.insert(t.position);
        }
        let type_name = ty.map(|t| self.text(t)).unwrap_or_default();
        let Some(field) = self.view.field(ctx.seg, 5) else { return };
        // The rows for OBX-5 values of this type.
        let for_type: Vec<&'s Row> = if type_name.is_empty() {
            Vec::new()
        } else {
            map.rows.iter().filter(|row| row.src == Some(5) && row.when.as_ref().is_some_and(|w| selects_obx_type(w, &type_name))).collect()
        };
        for (r, v) in field.valued_reps().filter(|(_, v)| v.is_valued()).collect::<Vec<_>>() {
            if applied.contains(&(5, r)) {
                continue;
            }
            let mut c = ctx.clone();
            c.field = Some((5, r));
            let failed = for_type.iter().find_map(|row| row.when.as_ref().filter(|w| !holds(w, &self.facts(&c))).map(|w| (row, w)));
            // In place of the conditions of the rows for other types.
            let why = match failed {
                Some((row, cond)) => (Reason::ConditionFalse, Why::Cond { row: &row.o, cond }),
                // The rows for the type hold: what kept them out (a
                // narrative condition) is already said.
                None if !for_type.is_empty() => continue,
                None if type_name.is_empty() => (Reason::FieldNotMappedByIg, Why::Static("OBX-2 gives no value type, and the guide maps OBX-5 by its type")),
                None => (Reason::FieldNotMappedByIg, Why::Text(format!("the guide maps no OBX-5 of value type {type_name}"))),
            };
            self.reasons.insert(v.position, why);
        }
    }

    /// A row writing a constant under a condition applies once even when
    /// its field is empty: that is how the guide writes data-absent
    /// reasons and defaults (`IF MSH-24 NOT VALUED`).
    fn constant_without_value(&mut self, row: &Row, ri: &RowInfo, host: &NodeRef, app: u32, ctx: &Ctx<'m>, f: u32) {
        // Only when the condition is about the field's absence: a default
        // for a part of the value (`telecom.use` "home" if PID-13.2 is not
        // valued) needs the value.
        let seg = self.view.segment_type(ctx.seg);
        if row.set.is_none() || !row.when.as_ref().is_some_and(|w| tests_absence(w, seg, f)) {
            return;
        }
        // The field holds no value; its first repetition sent (an HL7
        // null after an empty one, `~""`) stands for it.
        let at = self.view.field(ctx.seg, f).and_then(|fv| fv.valued_reps().next().or_else(|| fv.rep(1).map(|v| (1, v))));
        let mut c = ctx.clone();
        c.field = Some((f, at.map_or(1, |(n, _)| n)));
        if holds(row.when.as_ref().unwrap(), &self.facts(&c)) && row.narr.as_deref().is_none_or(|t| self.policy_allows(t, &c, None)) {
            if row.error {
                if let Some((_, v)) = at {
                    self.error_row(row, v);
                }
                return;
            }
            self.apply_row(row, ri, &Host::Node(host.clone()), app, 1, None, &c);
        }
    }

    fn error_row(&mut self, row: &Row, v: Val<'m>) {
        self.note(
            "guide_error_condition",
            Severity::Error,
            vec![("row", row.o.clone())],
            format!("The guide says a message meeting this condition cannot be converted ({}); the element is left out", row.o),
            Some(v.position),
        );
        self.reason(v.position, Reason::InvalidValue, format!("{}: the guide treats this as an error", row.o));
    }

    /// OBX-5 of a text type (ST, TX, FT) with several repetitions is one
    /// text, its lines the repetitions: the converter writes one
    /// valueString rather than the components the guide maps repetitions
    /// to (a v2 text split over repetitions is still one text).
    fn joins_text(&self, ctx: &Ctx<'m>, f: u32, row: &Row) -> bool {
        f == 5
            && self.view.segment_type(ctx.seg) == "OBX"
            && row.t.steps.last().is_some_and(|s| s.ty == "string")
            && row.set.is_none()
            && is_text_obx(self, ctx.seg)
    }

    fn apply_dt(&mut self, name: &str, host: Host, v: JoinedOrVal<'m>, ctx: &Ctx<'m>, host_repeats: bool) -> Vec<NodeRef> {
        let Some(map) = self.set.datatypes.get(name) else { return Vec::new() };
        let JoinedOrVal::Val(val) = v else { return Vec::new() };
        let info = self.info(name, map);
        let app = self.app();
        let dt = name.split('[').next().unwrap_or("").to_string();
        let mut c = ctx.clone();
        c.dts.push((dt, val));
        let mut instances: Vec<(u32, usize)> = Vec::new();
        for (k, row) in map.rows.iter().enumerate() {
            let ri = &info.rows[k];
            let part = row.src.map(|s| val.part(s));
            if let Some(w) = &row.when {
                if !holds(w, &self.facts(&c)) {
                    if let Some(p) = part.filter(|p| p.is_valued()) {
                        self.reason(p.position, Reason::ConditionFalse, Why::Cond { row: &row.o, cond: w });
                    }
                    continue;
                }
            }
            if let Some(t) = &row.narr {
                let allowed = match policy(t) {
                    Some(Policy::HostRepeats) => host_repeats,
                    _ => self.policy_allows(t, &c, part.map(|p| (row, p))),
                };
                if !allowed {
                    if let Some(p) = part.filter(|p| p.is_valued()) {
                        self.reason(p.position, Reason::NarrativePolicyOff, Why::Narr { row: &row.o, text: t });
                    }
                    continue;
                }
            }
            // Nothing to write: no instance is made for it (PL's facility
            // level for a PL without PL.4).
            let writes = match part {
                None => true,
                Some(p) if p.is_valued() => true,
                Some(_) => row.set.is_some() && row.when.is_some(),
            };
            if !writes {
                if let Some(p) = part.filter(|p| p.is_null()) {
                    self.reason(p.position, Reason::Hl7Null, Why::Static(NULL_NOTE));
                }
                continue;
            }
            // Which instance of the host the row writes to.
            let targets = self.dt_instances(&host, row.t.at, app, val.position, &mut instances);
            self.consume_compared(row.when.as_ref(), &c);
            if targets.is_empty() {
                if let Some(p) = part.filter(|p| p.is_valued()) {
                    self.reason(p.position, Reason::SingleValueTaken, format!("{}: the element it maps to holds one value", row.o));
                }
                continue;
            }
            match part {
                None => {
                    for t in targets {
                        self.apply_row(row, ri, &Host::Node(t), app, 1, None, &c);
                    }
                }
                Some(p) if !p.is_valued() => {
                    if row.set.is_some() && row.when.is_some() {
                        for t in targets {
                            self.apply_row(row, ri, &Host::Node(t), app, 1, None, &c);
                        }
                    } else if p.is_null() {
                        self.reason(p.position, Reason::Hl7Null, Why::Static(NULL_NOTE));
                    }
                }
                Some(p) => {
                    if row.error {
                        self.error_row(row, p);
                        continue;
                    }
                    for t in targets {
                        self.apply_row(row, ri, &Host::Node(t), app, 1, Some(JoinedOrVal::Val(p)), &c);
                    }
                }
            }
        }
        for d in &map.dropped {
            let Some(s) = d.src else { continue };
            let p = val.part(s);
            if p.is_valued() && d.when.as_ref().is_none_or(|w| holds(w, &self.facts(&c))) {
                self.reason(p.position, dropped_reason(d).0, Why::Dropped(d));
            }
        }
        if name == "ED[Attachment]" {
            self.encapsulated_data(&host, val, app, &mut instances);
        }
        // CX.4 naming a system FHIR can use gives the Identifier its system
        // (the guide's row for that has a condition no converter can
        // compute: "IN the identifier registry"); the assigner row applies
        // otherwise (see the HdIsOrganization policy).
        if name == "CX[Identifier]" {
            if let Some(system) = self.hd_system_of(val.part(4)) {
                for t in self.dt_instances(&host, None, app, val.position, &mut instances) {
                    let step = Step { e: "system".into(), i: None, ty: "uri".into(), rep: false, x: None, reference: None };
                    if let Ok(r) = self.ensure(&t, &step, None, app, None) {
                        let n = self.node_mut(&r);
                        if n.value.is_none() {
                            n.value = Some(PValue::Str(system.clone()));
                            n.src = Some(val.part(4).position);
                        }
                    }
                }
            }
        }
        self.finish_resources(&host, app, &instances, map);
        instances.iter().map(|(_, r)| NodeRef::root(*r)).collect()
    }

    /// ED.5, the encapsulated data, into the Attachment's data: the guide
    /// leaves "convert from A or Hex to base64" to the implementer. Base64
    /// is checked and written once, without line breaks; Hex and A (text)
    /// are encoded. Data needs its content type (R4's att-1): without one
    /// from ED.2 and ED.3, the Attachment says it is binary data
    /// (application/octet-stream).
    fn encapsulated_data(&mut self, host: &Host, ed: Val<'m>, app: u32, instances: &mut Vec<(u32, usize)>) {
        use base64::Engine as _;
        let data = ed.part(5);
        if !data.is_valued() {
            return;
        }
        let encoding = ed.part(4);
        let name = self.text(encoding);
        let encoded = match name.to_ascii_lowercase().as_str() {
            // HL7 escapes first: a payload whose characters include one of
            // the message's delimiters carries it escaped (\S\ for a '+'
            // component separator).
            "base64" => base64_payload(&self.text_whole(data)),
            "hex" => hex_bytes(&self.text_whole(data)).map(|b| base64::engine::general_purpose::STANDARD.encode(b)),
            "a" => {
                let text = self.text_whole(data);
                Ok(base64::engine::general_purpose::STANDARD.encode(text.as_bytes()))
            }
            _ => Err(format!("ED.4 names the encoding '{name}', which is none of A, Hex and Base64 (HL7 table 0299)")),
        };
        let encoded = match encoded {
            Ok(e) => e,
            Err(why) => {
                self.reason(data.position, Reason::InvalidValue, why);
                return;
            }
        };
        // Without a subtype (ED.3, which the contentType row reads), the
        // type of data alone may name a media type (TX: text/plain).
        let type_of_data = ed.part(2);
        let from_type = v2_media_type(&self.text(type_of_data), "");
        let mut written = false;
        for t in self.dt_instances(host, None, app, ed.position, instances) {
            if !self.node(&t).field("contentType").is_some_and(|f| !f.items.is_empty()) {
                let media = from_type.clone().unwrap_or_else(|| "application/octet-stream".into());
                self.set_child(&t, "contentType", "code", PValue::Str(media));
                if from_type.is_some() {
                    self.consumed.insert(type_of_data.position);
                }
            }
            let c = self.plain_child(&t, "data", false, "base64Binary");
            let n = self.node_mut(&c);
            if n.value.is_none() {
                n.value = Some(PValue::Str(encoded.clone()));
                n.src = Some(data.position);
                written = true;
            }
        }
        if written && encoding.is_valued() {
            self.consumed.insert(encoding.position);
        }
    }

    /// The instances of a data type map's host a row with `at` writes to.
    fn dt_instances(&mut self, host: &Host, at: Option<Index>, app: u32, origin: Position, made: &mut Vec<(u32, usize)>) -> Vec<NodeRef> {
        let numbers: Vec<u32> = match at {
            None => vec![1],
            Some(Index::Slot(n)) => vec![n],
            Some(Index::Range(a, b)) => (a..=b).collect(),
            Some(Index::Each) => vec![1],
        };
        let range = matches!(at, Some(Index::Range(..)));
        let mut out = Vec::new();
        for n in numbers {
            match host {
                Host::Node(r) => {
                    if n == 1 {
                        out.push(r.clone());
                    }
                }
                Host::Element { parent, step, key } => {
                    let k = if n == 1 { key.clone() } else { format!("{key}@{n}") };
                    if range && self.node(parent).keyed(&step.e, &k).is_none() {
                        continue;
                    }
                    if !step.rep && n > 1 {
                        continue;
                    }
                    let key = if step.rep { Some(k) } else { None };
                    if let Ok((fi, ii)) = self.node_mut(parent).child(&step.e, step.x.as_deref(), step.rep, &step.ty, key.as_deref()) {
                        let mut r = parent.clone();
                        r.path.push((fi as u32, ii as u32));
                        out.push(r);
                    }
                }
                Host::Resources { reference, ty } => {
                    let existing = made.iter().find(|(m, _)| *m == n).map(|(_, r)| *r);
                    if range && existing.is_none() {
                        continue;
                    }
                    let r = match existing {
                        Some(r) => r,
                        None => {
                            // The first instance is the one the Reference
                            // already points at, when it does.
                            let current = match self.node(reference).target {
                                Some(Target::Res(r)) if n == 1 => Some(r),
                                _ => None,
                            };
                            let r = match current {
                                Some(r) => {
                                    self.set_app_level(app, ty, 1, r);
                                    r
                                }
                                None => self.app_resource(app, ty, n, Some(Position::segment(origin.segment_index)), reference.res),
                            };
                            made.push((n, r));
                            r
                        }
                    };
                    out.push(NodeRef::root(r));
                }
            }
        }
        out
    }

    /// After a data type map made several resources from one value (PL's
    /// six Location levels): the Reference points at the most specific one
    /// made, and links between them skip the levels the value left empty.
    fn finish_resources(&mut self, host: &Host, app: u32, made: &[(u32, usize)], map: &RowMap) {
        let Host::Resources { reference, ty } = host else { return };
        let filled = |eng: &Self, r: usize| eng.resources[r].node.has_content();
        // The level each level is part of, as the map's rows declare it.
        let mut above: HashMap<u32, u32> = HashMap::new();
        for row in &map.rows {
            if let (Some(Index::Slot(a)), [step]) = (row.t.at, row.t.steps.as_slice()) {
                if let Some(RefTarget { t, n: Some(b) }) = &step.reference {
                    if t == ty {
                        above.insert(a, *b);
                    }
                }
            }
        }
        // A link to a level left empty goes on to the one above it.
        let levels: Vec<(u32, usize)> = self.app_levels(app, ty).to_vec();
        let index: HashMap<usize, u32> = levels.iter().map(|(n, r)| (*r, *n)).collect();
        for &(_, r) in made {
            let mut stack = vec![NodeRef::root(r)];
            while let Some(nr) = stack.pop() {
                let node = self.node(&nr);
                let mut children = Vec::new();
                for (fi, f) in node.fields.iter().enumerate() {
                    for ii in 0..f.items.len() {
                        let mut c = nr.clone();
                        c.path.push((fi as u32, ii as u32));
                        children.push(c);
                    }
                }
                if let Some(Target::Res(t)) = node.target {
                    if let Some(&level) = index.get(&t) {
                        if !filled(self, t) {
                            let mut next = above.get(&level).copied();
                            let mut found = None;
                            while let Some(l) = next {
                                match levels.iter().find(|(m, _)| *m == l) {
                                    Some((_, x)) if filled(self, *x) => {
                                        found = Some(*x);
                                        break;
                                    }
                                    _ => next = above.get(&l).copied(),
                                }
                            }
                            self.node_mut(&nr).target = found.map(Target::Res);
                        }
                    }
                }
                stack.extend(children);
            }
        }
        // The Reference: the most specific level made. PL's components
        // from the most specific: bed (3, level 1), room (2, level 2),
        // point of care (1, level 4), floor (8, level 3), building (7,
        // level 5), facility (4, level 6): the order its PL.10 rows choose
        // the location's identifier in.
        const PL_ORDER: [u32; 6] = [1, 2, 4, 3, 5, 6];
        let primary = PL_ORDER
            .iter()
            .chain(made.iter().map(|(n, _)| n))
            .find_map(|n| made.iter().find(|(m, r)| m == n && filled(self, *r)).map(|(_, r)| *r));
        if let Some(p) = primary {
            let node = self.node_mut(reference);
            if node.target.is_none() {
                node.target = Some(Target::Res(p));
            }
        }
    }

    // -----------------------------------------------------------------
    // One row
    // -----------------------------------------------------------------

    /// Apply one row at `host`: write its constant, its value through its
    /// data type map, or its value converted to the leaf's type.
    #[allow(clippy::too_many_arguments)]
    fn apply_row(&mut self, row: &Row, ri: &RowInfo, host: &Host, app: u32, rep: usize, value: Option<JoinedOrVal<'m>>, ctx: &Ctx<'m>) {
        let Host::Node(host) = host else { return };
        let src_pos = value.map(|v| self.input_position(v));
        let origin = src_pos.unwrap_or(Position::segment(ctx.seg as u32));
        // `$this`: the data type map fills the resource being built, or,
        // when it describes another resource (PID-21's mother), one of its
        // own linked to this one.
        if row.t.this {
            let (Some(dt), Some(JoinedOrVal::Val(v))) = (&row.dt, value) else { return };
            let dt_host = self.set.datatypes.get(dt).map(|m| m.host.clone()).unwrap_or_default();
            let here = self.node(host).ty.to_string();
            if dt_host == here || !host.path.is_empty() {
                self.apply_dt(dt, Host::Node(host.clone()), JoinedOrVal::Val(v), ctx, false);
            } else {
                let r = self.new_resource(&dt_host, Some(origin), false);
                self.apply_dt(dt, Host::Node(NodeRef::root(r)), JoinedOrVal::Val(v), ctx, false);
                if here == "Patient" && self.set.fhir.required.get(&dt_host).is_some_and(|req| req.iter().any(|e| e == "patient")) {
                    let step = Step { e: "patient".into(), i: None, ty: "Reference".into(), rep: false, x: None, reference: None };
                    if let Ok(p) = self.ensure(&NodeRef::root(r), &step, None, app, None) {
                        self.node_mut(&p).target = Some(Target::Res(host.res));
                    }
                }
            }
            return;
        }
        let steps = &row.t.steps;
        // The converter itself, as the agent of the transformation.
        if matches!(row.set.as_deref(), Some([Part::Var(Var::ConverterDevice)])) {
            let device = self.converter_device();
            if let Ok(r) = self.walk_ref_only(host, &row.t, ri, app, rep, origin) {
                self.node_mut(&r).target = Some(Target::Res(device));
            }
            return;
        }
        // The time of the conversion, an instant already.
        if matches!(row.set.as_deref(), Some([Part::Var(Var::Now)])) {
            let now = PValue::Str(self.now.clone());
            self.write_leaf(host, &row.t, ri, app, rep, now, None, origin, row);
            return;
        }
        // A row whose path ends in a Reference to a resource it names
        // (`partOf(Location[6])`) links to it; the value it reads only
        // says when.
        if row.set.is_none() && row.dt.is_none() && steps.last().is_some_and(|s| s.reference.is_some()) {
            let _ = self.walk(host, &row.t, ri, app, rep, origin, steps.len());
            return;
        }
        // A constant or a concatenation.
        if let Some(parts) = &row.set {
            let Some(mut text) = self.eval_parts(parts, ctx) else { return };
            // RP.3 + "/" + RP.4: the type of data and subtype, as a media type.
            if is_media_type_row(row) {
                if let Some((ty, sub)) = text.split_once('/') {
                    if let Some(media) = v2_media_type(ty, sub) {
                        text = media;
                    }
                }
            }
            let leaf_ty = if row.t.value { self.node(host).ty.to_string() } else { steps.last().map(|s| s.ty.clone()).unwrap_or_default() };
            // A value of the message built into a required code: checked as
            // a copied one is (see write_primitive).
            if let (Some(vs), Some(p)) = (&row.bind, src_pos) {
                if in_value_set(vs, &text) == Some(false) {
                    self.reason(p, Reason::InvalidValue, format!("'{text}' is not a code of {vs}, which FHIR requires here"));
                    return;
                }
            }
            match to_primitive(&leaf_ty, &text, &self.zones) {
                Ok(pv) => {
                    let pos = if parts.iter().any(|p| matches!(p, Part::Ref(_))) { src_pos } else { None };
                    let leaf = self.write_leaf(host, &row.t, ri, app, rep, pv, pos, origin, row);
                    // Every value the assignment read is in what it wrote
                    // (RP.4 in RP.3 + "/" + RP.4).
                    if leaf.is_some() {
                        for p in parts {
                            if let Part::Ref(r) = p {
                                if let Some(v) = self.facts(ctx).resolve(r).filter(|v| v.is_valued()) {
                                    self.consumed.insert(v.position);
                                }
                            }
                        }
                    }
                    // The whole message (embed_source) is a value of it
                    // with no one position: the resource holding it is kept
                    // without positions, as one only constants fill is.
                    if let Some(leaf) = leaf.filter(|_| parts.iter().any(|p| matches!(p, Part::Var(Var::SourceBase64)))) {
                        self.resources[leaf.res].holds_data = false;
                    }
                }
                Err(e) => {
                    if let Some(p) = src_pos {
                        self.reason(p, Reason::InvalidValue, format!("{}: {e}", row.o));
                    }
                }
            }
            return;
        }
        let Some(value) = value else { return };
        let leaf = steps.last();
        // A coded value sent to a CodeableConcept with no data type map
        // named (PD1-7 with its concept map) reads as a CWE.
        let implied = match (&row.dt, leaf.map(|s| s.ty.as_str())) {
            (None, Some("CodeableConcept")) if !row.t.value => Some("CWE[CodeableConcept]".to_string()),
            _ => None,
        };
        // A data type map.
        if let Some(dt) = row.dt.as_ref().or(implied.as_ref()) {
            let dt_map = &self.set.datatypes[dt];
            let primitive_host = is_primitive(&dt_map.host);
            let leaf_ty = if row.t.value || steps.is_empty() { self.node(host).ty.to_string() } else { leaf.map(|s| s.ty.clone()).unwrap_or_default() };
            if primitive_host && is_primitive(&leaf_ty) {
                // The map chooses the value (CWE[code]: CWE.1, or CWE.4
                // without it); the vocabulary translates it.
                let JoinedOrVal::Val(v) = value else { return };
                let mut c = ctx.clone();
                c.dts.push((dt.split('[').next().unwrap_or("").to_string(), v));
                let found = match dt.as_str() {
                    "XPN[string]" => self.person_name(v),
                    // The guide's HD[uri] gives the namespace ID first, a
                    // local name and no URI; a system comes from the
                    // universal ID (the "If system" policy's own test).
                    "HD[uri]" => self.hd_system_of(v).map(|s| (s, v.part(2).position)),
                    _ => self.eval_primitive_dt(dt, v, &c),
                };
                let Some((text, used)) = found else {
                    let why = dt_map.dropped.iter().find(|d| d.src.is_none()).map(dropped_reason);
                    let (reason, detail) = why.unwrap_or((Reason::FieldNotMappedByIg, format!("{dt} reads no part of the value that is sent")));
                    self.reason(v.position, reason, detail);
                    return;
                };
                self.write_primitive(host, row, ri, app, rep, &text, v, used, origin);
                return;
            }
            // Coded values into a Coding translate as a whole.
            if row.vocab.is_some() && leaf_ty == "Coding" {
                if let JoinedOrVal::Val(v) = value {
                    if self.write_coding(host, row, ri, app, rep, v, origin) {
                        return;
                    }
                }
            }
            let target = match self.host_for(host, &row.t, ri, app, rep, origin, dt_map) {
                Ok(t) => t,
                Err(e) => {
                    if let Some(p) = src_pos {
                        self.reason(p, Reason::SingleValueTaken, format!("{}: {e}", row.o));
                    }
                    return;
                }
            };
            let repeats = leaf.is_some_and(|s| s.rep);
            let made = self.apply_dt(dt, target.clone(), value, ctx, repeats);
            if let (Some(vocab), JoinedOrVal::Val(v)) = (&row.vocab, value) {
                let nodes = match &target {
                    Host::Node(n) => vec![n.clone()],
                    Host::Element { parent, step, key } => {
                        let key = if step.rep { Some(key.as_str()) } else { None };
                        match self.node_mut(parent).child(&step.e, step.x.as_deref(), step.rep, &step.ty, key) {
                            Ok((fi, ii)) => {
                                let mut r = parent.clone();
                                r.path.push((fi as u32, ii as u32));
                                vec![r]
                            }
                            Err(_) => vec![],
                        }
                    }
                    Host::Resources { .. } => made,
                };
                for n in nodes {
                    self.translate_codings(&n, vocab, v, dt);
                }
            }
            return;
        }
        // The value itself, converted to the leaf's type.
        match value {
            JoinedOrVal::Joined(i) => {
                let (text, pos) = self.joined[i].clone();
                if let Ok(pv) = to_primitive(leaf.map(|s| s.ty.as_str()).unwrap_or("string"), &text, &self.zones) {
                    self.write_leaf(host, &row.t, ri, app, rep, pv, Some(pos), origin, row);
                }
            }
            JoinedOrVal::Val(v) => {
                if row.vocab.is_some() && leaf.is_some_and(|s| s.ty == "Coding") {
                    self.write_coding(host, row, ri, app, rep, v, origin);
                    return;
                }
                let mut text = self.text_noted(v);
                // ED.3 is a subtype: with ED.2's type of data, a media type.
                if is_media_type_row(row) {
                    let type_of_data = ctx.dts.last().filter(|(dt, _)| dt == "ED").map(|(_, ed)| ed.part(2));
                    let ty = type_of_data.map(|t| self.text(t)).unwrap_or_default();
                    if let Some(media) = v2_media_type(&ty, &text) {
                        text = media;
                        if let Some(t) = type_of_data.filter(|t| t.is_valued()) {
                            self.consumed.insert(t.position);
                        }
                    }
                }
                self.write_primitive(host, row, ri, app, rep, &text, v, v.first().position, origin);
            }
        }
    }

    /// Write a primitive from the message: translated when the row has a
    /// concept map, checked when it copies into a required binding.
    #[allow(clippy::too_many_arguments)]
    fn write_primitive(&mut self, host: &NodeRef, row: &Row, ri: &RowInfo, app: u32, rep: usize, text: &str, v: Val<'m>, used: Position, origin: Position) {
        let leaf_ty = if row.t.value || row.t.steps.is_empty() { self.node(host).ty.to_string() } else { row.t.steps.last().map(|s| s.ty.clone()).unwrap_or_default() };
        let mut text = text.to_string();
        let mut pos = used;
        let mut translated = None;
        if let Some(vocab) = &row.vocab {
            let system = self.coded_system(v, used);
            match self.vocab(vocab).lookup(&system, &text) {
                Lookup::Found(codings) => {
                    text = codings[0].c.clone();
                    translated = Some(codings[0].clone());
                    // The code was read with its system and display.
                    pos = if v.position.component == 0 { v.position } else { used };
                }
                Lookup::Error => {
                    self.note(
                        "guide_error_code",
                        Severity::Error,
                        vec![("code", text.clone()), ("map", vocab.clone())],
                        format!("The guide says a message with code '{text}' ({vocab}) cannot be converted; the element is left out"),
                        Some(used),
                    );
                    self.reason(used, Reason::VocabMiss, format!("{vocab}: the guide treats '{text}' as an error"));
                    return;
                }
                Lookup::Miss => {
                    if leaf_ty != "string" {
                        self.reason(used, Reason::VocabMiss, format!("'{text}' has no translation in the guide's {vocab} map"));
                        return;
                    }
                }
            }
        }
        // A coding system name becomes its URI.
        let is_system = row.t.steps.last().is_some_and(|s| s.e == "system") && leaf_ty == "uri";
        if is_system && row.vocab.is_none() {
            match system_uri(self.set, &text) {
                Some(uri) => text = uri,
                None => {
                    if self.unknown_systems.insert(text.clone()) {
                        self.note(
                            "coding_system_unknown",
                            Severity::Info,
                            vec![("system", text.clone())],
                            format!("The coding system '{text}' has no known FHIR URI; codes from it are written without a system"),
                            Some(used),
                        );
                    }
                    self.reason(used, Reason::VocabMiss, format!("the coding system '{text}' has no known FHIR URI"));
                    return;
                }
            }
        }
        match to_primitive(&leaf_ty, &text, &self.zones) {
            Ok(pv) => {
                if let (Some(vs), PValue::Str(code)) = (&row.bind, &pv) {
                    if in_value_set(vs, code) == Some(false) {
                        self.reason(used, Reason::InvalidValue, format!("'{code}' is not a code of {vs}, which FHIR requires here"));
                        return;
                    }
                }
                let leaf = self.write_leaf(host, &row.t, ri, app, rep, pv, Some(pos), origin, row);
                // A code translated into a Coding takes the concept map's
                // system and display with it ("use Code System and
                // Display"), unless the row's map gives them.
                if let (Some(mut leaf), Some(c)) = (leaf, translated) {
                    if row.t.steps.last().is_some_and(|s| s.e == "code") && leaf.path.pop().is_some() && &*self.node(&leaf).ty == "Coding" {
                        for (name, ty, value) in [("system", "uri", c.s), ("display", "string", c.d)] {
                            if let Some(value) = value {
                                let child = self.plain_child(&leaf, name, false, ty);
                                let n = self.node_mut(&child);
                                if n.value.is_none() {
                                    n.value = Some(PValue::Str(value));
                                }
                            }
                        }
                    }
                }
            }
            Err(e) => self.reason(used, Reason::InvalidValue, format!("{}: {e}", row.o)),
        }
    }

    /// The coding system sent with a code read from `used`: the component
    /// two after it in a CWE-like value (CWE.3 for CWE.1).
    fn coded_system(&self, v: Val<'m>, used: Position) -> String {
        if v.position.component != 0 || used.component == 0 {
            return String::new();
        }
        self.text(v.part(used.component as u32 + 2))
    }

    /// A coded value into a Coding: the concept map's coding when it has
    /// one. False when it has none, for the data type map to write the
    /// code as sent.
    #[allow(clippy::too_many_arguments)]
    fn write_coding(&mut self, host: &NodeRef, row: &Row, ri: &RowInfo, app: u32, rep: usize, v: Val<'m>, origin: Position) -> bool {
        let Some(vocab) = &row.vocab else { return false };
        let code = self.text(v.part(1));
        let system = self.text(v.part(3));
        match self.vocab(vocab).lookup(&system, &code) {
            Lookup::Found(codings) => {
                let c = codings[0].clone();
                let Ok(node) = self.walk(host, &row.t, ri, app, rep, origin, row.t.steps.len()) else { return true };
                self.write_coding_parts(&node, &c, v.position);
                true
            }
            Lookup::Error => {
                self.reason(v.position, Reason::VocabMiss, format!("{vocab}: the guide treats '{code}' as an error"));
                true
            }
            Lookup::Miss => {
                if row.dt.is_none() {
                    if code.is_empty() {
                        return true;
                    }
                    if let Ok(node) = self.walk(host, &row.t, ri, app, rep, origin, row.t.steps.len()) {
                        let c = super::model::Coding { c: code, s: system_uri(self.set, &system), d: None };
                        self.write_coding_parts(&node, &c, v.part(1).position);
                    }
                    return true;
                }
                false
            }
        }
    }

    fn write_coding_parts(&mut self, coding: &NodeRef, c: &super::model::Coding, src: Position) {
        for (name, ty, value) in [("system", "uri", c.s.clone()), ("code", "code", Some(c.c.clone())), ("display", "string", c.d.clone())] {
            if let Some(value) = value {
                let child = self.plain_child(coding, name, false, ty);
                let n = self.node_mut(&child);
                n.value = Some(PValue::Str(value));
                n.src = Some(src);
            }
        }
    }

    /// After a CWE-like value went into a CodeableConcept: each coding whose
    /// code the concept map translates becomes the translation.
    fn translate_codings(&mut self, cc: &NodeRef, vocab: &str, v: Val<'m>, dt: &str) {
        let coded = matches!(dt.split('[').next(), Some("CWE" | "CE" | "CNE" | "CF"));
        let triplets: &[(u32, u32)] = if coded { &[(1, 3), (4, 6), (10, 12)] } else { &[(1, 0)] };
        for &(code_c, sys_c) in triplets {
            let code = if coded { self.text(v.part(code_c)) } else { self.text(v) };
            if code.is_empty() {
                continue;
            }
            let system = if sys_c > 0 { self.text(v.part(sys_c)) } else { String::new() };
            let found = match self.vocab(vocab).lookup(&system, &code) {
                Lookup::Found(c) => c.to_vec(),
                Lookup::Miss if system.is_empty() && (coded || matches!(dt.split('[').next(), Some("ID" | "IS"))) => {
                    // Kept as sent, a code with no system: said once.
                    if self.untranslated.insert((vocab.to_string(), code.clone())) {
                        let at = if coded { v.part(code_c) } else { v }.first().position;
                        self.note(
                            "vocab_miss",
                            Severity::Info,
                            vec![("code", code.clone()), ("map", vocab.to_string())],
                            format!("'{code}' has no translation in the guide's {vocab} map and the message names no coding system for it: it is kept as sent, without a system"),
                            Some(at),
                        );
                    }
                    continue;
                }
                _ => continue,
            };
            // The coding written from this triplet: the one whose code was
            // read from the triplet's own position. The primary and an
            // alternate triplet can carry the same code in two systems
            // (`H^Local high^99LOCAL^H^High^HL70078`): a code alone does
            // not tell them apart.
            let code_at = if coded { v.part(code_c) } else { v.part(1) }.first().position;
            let node = self.node(cc);
            let Some(fi) = node.fields.iter().position(|f| &*f.name == "coding") else { continue };
            let Some(ii) = node.fields[fi].items.iter().position(|i| i.node.field("code").and_then(|f| f.items.first()).and_then(|c| c.node.src) == Some(code_at)) else {
                continue;
            };
            let mut r = cc.clone();
            r.path.push((fi as u32, ii as u32));
            let pos = code_at;
            // The code was looked up with its text and system: they are
            // in the translation.
            if coded {
                for c in [code_c + 1, sys_c] {
                    let p = v.part(c);
                    if p.is_valued() {
                        self.consumed.insert(p.position);
                    }
                }
            }
            let n = self.node_mut(&r);
            n.fields.retain(|f| !matches!(&*f.name, "system" | "code" | "display" | "version"));
            self.write_coding_parts(&r, &found[0], pos);
            for extra in &found[1..] {
                let c = self.plain_child(cc, "coding", true, "Coding");
                self.write_coding_parts(&c, extra, pos);
            }
        }
    }

    /// A person's name as one text (PID-6, the mother's maiden name, into
    /// an extension's valueString): the guide's row says only "concatenate
    /// according to XPN.11"; the parts go in reading order, prefix, given
    /// names, family name, suffix.
    fn person_name(&mut self, v: Val<'m>) -> Option<(String, Position)> {
        let parts: Vec<String> = [5, 2, 3, 1, 4].iter().map(|&c| self.text(v.part(c))).filter(|t| !t.is_empty()).collect();
        (!parts.is_empty()).then(|| (parts.join(" "), v.position))
    }

    /// The primitive a data type map whose host is a primitive gives (the
    /// first `$value` row that applies), and where it was read.
    fn eval_primitive_dt(&mut self, name: &str, v: Val<'m>, ctx: &Ctx<'m>) -> Option<(String, Position)> {
        let map = self.set.datatypes.get(name)?;
        for row in &map.rows {
            if !row.t.value && !row.t.steps.is_empty() {
                continue;
            }
            if let Some(w) = &row.when {
                if !holds(w, &self.facts(ctx)) {
                    continue;
                }
            }
            if let Some(t) = &row.narr {
                let part = row.src.map(|s| v.part(s));
                if !self.policy_allows(t, ctx, part.map(|p| (row, p))) {
                    if let Some(p) = part.filter(|p| p.is_valued()) {
                        self.reason(p.position, Reason::NarrativePolicyOff, Why::Narr { row: &row.o, text: t });
                    }
                    continue;
                }
            }
            if let Some(parts) = &row.set {
                if let Some(text) = self.eval_parts(parts, ctx) {
                    return Some((text, v.position));
                }
                continue;
            }
            let Some(s) = row.src else { continue };
            let p = v.part(s);
            if !p.is_valued() {
                continue;
            }
            if let Some(inner) = &row.dt {
                let mut c = ctx.clone();
                c.dts.push((inner.split('[').next().unwrap_or("").to_string(), p));
                if let Some(found) = self.eval_primitive_dt(inner, p, &c) {
                    return Some(found);
                }
                continue;
            }
            return Some((self.text_noted(p), p.first().position));
        }
        None
    }

    /// The text of an assignment: constants and values concatenated. A
    /// value the message does not have takes the separator before it (the
    /// one after it, at the start) with it: `MSG.1+"^"+MSG.2+"^"+MSG.3`
    /// is `ADT^A04` without MSH-9.3, not `ADT^A04^`.
    fn eval_parts(&mut self, parts: &[Part], ctx: &Ctx<'m>) -> Option<String> {
        let is_separator = |p: Option<&Part>| matches!(p, Some(Part::Lit(l)) if !l.is_empty() && l.len() <= 3 && !l.chars().any(char::is_alphanumeric));
        let mut skip = vec![false; parts.len()];
        let mut texts: Vec<Option<String>> = vec![None; parts.len()];
        for (i, p) in parts.iter().enumerate() {
            if let Part::Ref(r) = p {
                texts[i] = self.facts(ctx).text(r);
                if texts[i].is_none() {
                    if i > 0 && is_separator(parts.get(i - 1)) && !skip[i - 1] {
                        skip[i - 1] = true;
                    } else if is_separator(parts.get(i + 1)) {
                        skip[i + 1] = true;
                    }
                }
            }
        }
        let mut out = String::new();
        let mut refs = 0;
        let mut valued = 0;
        for (i, p) in parts.iter().enumerate() {
            if skip[i] {
                continue;
            }
            match p {
                Part::Lit(s) => out.push_str(s),
                Part::Ref(_) => {
                    refs += 1;
                    if let Some(t) = &texts[i] {
                        valued += 1;
                        out.push_str(t);
                    }
                }
                Part::Var(Var::Now) => out.push_str(&self.now),
                Part::Var(Var::IgPolicy) => out.push_str(&format!(
                    "http://hl7.org/fhir/uv/v2mappings/ImplementationGuide/{}|{}",
                    self.set.source.package, self.set.source.version
                )),
                Part::Var(Var::SourceBase64) => {
                    use base64::Engine as _;
                    out.push_str(&base64::engine::general_purpose::STANDARD.encode(&self.view.msg.raw));
                }
                Part::Var(Var::ConverterDevice | Var::CodingSystemUri) => return None,
            }
        }
        if refs > 0 && valued == 0 {
            return None;
        }
        let t = out.trim().to_string();
        (!t.is_empty()).then_some(t)
    }

    // -----------------------------------------------------------------
    // Paths
    // -----------------------------------------------------------------

    fn step_key(&self, ri: &RowInfo, i: usize, step: &Step, app: u32, rep: usize) -> Option<String> {
        let target = step.reference.as_ref().map(|r| format!("({}{})", r.t, r.n.map(|n| n.to_string()).unwrap_or_default())).unwrap_or_default();
        let split = if ri.split == Some(i) { format!("#{rep}") } else { String::new() };
        match ri.kinds.get(i).copied().unwrap_or(Kind::Shared) {
            Kind::Single | Kind::Fresh => None,
            Kind::Slot(n) => Some(format!("{app}|{n}{target}{split}")),
            Kind::Each => Some(format!("{app}|e{rep}{target}")),
            Kind::Range(a, _) => Some(format!("{app}|{a}{target}")),
            Kind::Shared => Some(format!("{app}|_{target}{split}")),
        }
    }

    /// The child for `step` under `at` (made when missing), and, for a
    /// Reference to a resource, that resource's root.
    fn ensure(&mut self, at: &NodeRef, step: &Step, key: Option<String>, app: u32, origin: Option<Position>) -> Result<NodeRef, Refused> {
        let (fi, ii) = self.node_mut(at).child(&step.e, step.x.as_deref(), step.rep, &step.ty, key.as_deref())?;
        let mut r = at.clone();
        r.path.push((fi as u32, ii as u32));
        if let Some(target) = &step.reference {
            let existing = match self.node(&r).target {
                Some(Target::Res(x)) => Some(x),
                _ => None,
            };
            let res = match existing {
                Some(x) => x,
                None => {
                    let x = match target.n {
                        Some(n) => self.app_resource(app, &target.t, n, origin, at.res),
                        None => {
                            let x = self.new_resource(&target.t, origin, true);
                            self.resources[x].parent = Some(at.res);
                            x
                        }
                    };
                    self.node_mut(&r).target = Some(Target::Res(x));
                    x
                }
            };
            return Ok(NodeRef::root(res));
        }
        Ok(r)
    }

    /// Walk the first `upto` steps of a path from `host`, making what is
    /// missing.
    #[allow(clippy::too_many_arguments)]
    fn walk(&mut self, host: &NodeRef, path: &Path, ri: &RowInfo, app: u32, rep: usize, origin: Position, upto: usize) -> Result<NodeRef, Refused> {
        let mut at = host.clone();
        for (i, step) in path.steps.iter().enumerate().take(upto) {
            let key = self.step_key(ri, i, step, app, rep);
            at = self.ensure(&at, step, key, app, Some(Position::segment(origin.segment_index)))?;
        }
        Ok(at)
    }

    /// Walk a path ending in a Reference, without making its target.
    fn walk_ref_only(&mut self, host: &NodeRef, path: &Path, ri: &RowInfo, app: u32, rep: usize, origin: Position) -> Result<NodeRef, Refused> {
        let n = path.steps.len();
        let at = self.walk(host, path, ri, app, rep, origin, n - 1)?;
        let mut last = path.steps[n - 1].clone();
        last.reference = None;
        let key = self.step_key(ri, n - 1, &path.steps[n - 1], app, rep);
        self.ensure(&at, &last, key, app, None)
    }

    /// Where a row's data type map applies.
    #[allow(clippy::too_many_arguments)]
    fn host_for(&mut self, host: &NodeRef, path: &Path, ri: &RowInfo, app: u32, rep: usize, origin: Position, dt: &RowMap) -> Result<Host, Refused> {
        let steps = &path.steps;
        if path.value || steps.is_empty() {
            return Ok(Host::Node(host.clone()));
        }
        let n = steps.len();
        let parent = self.walk(host, path, ri, app, rep, origin, n - 1)?;
        let last = &steps[n - 1];
        if let Some(target) = &last.reference {
            let mut plain = last.clone();
            plain.reference = None;
            let key = self.step_key(ri, n - 1, last, app, rep);
            let reference = self.ensure(&parent, &plain, key, app, None)?;
            // A Reference that holds one resource, already filled by an
            // earlier repetition of the field.
            if !last.rep {
                if let Some(Target::Res(t)) = self.node(&reference).target {
                    if filled_by_another_repetition(&self.resources[t].node, origin) {
                        return Err(Refused::Taken);
                    }
                }
            }
            let ty = target.t.clone();
            let _ = dt;
            if target.n.is_some() {
                // A numbered resource of this application.
                let r = self.app_resource(app, &ty, target.n.unwrap_or(1), Some(Position::segment(origin.segment_index)), reference.res);
                self.node_mut(&reference).target = Some(Target::Res(r));
                return Ok(Host::Node(NodeRef::root(r)));
            }
            return Ok(Host::Resources { reference, ty });
        }
        let key = match self.step_key(ri, n - 1, last, app, rep) {
            Some(k) => k,
            // One value, one fresh instance of the element.
            None => format!("{}|v{}", self.app(), rep),
        };
        if last.rep {
            Ok(Host::Element { parent, step: last.clone(), key })
        } else {
            let r = self.ensure(&parent, last, None, app, Some(origin))?;
            // An element that holds one value (Patient.contact.name) takes
            // the field's first repetition; a second one merged into it
            // would mix two names.
            if filled_by_another_repetition(self.node(&r), origin) {
                return Err(Refused::Taken);
            }
            Ok(Host::Node(r))
        }
    }

    /// Write a primitive at the end of a row's path. A single-valued
    /// element that already holds another value keeps it.
    #[allow(clippy::too_many_arguments)]
    fn write_leaf(&mut self, host: &NodeRef, path: &Path, ri: &RowInfo, app: u32, rep: usize, v: PValue, src: Option<Position>, origin: Position, row: &Row) -> Option<NodeRef> {
        let node = if path.value || path.steps.is_empty() {
            host.clone()
        } else {
            match self.walk(host, path, ri, app, rep, origin, path.steps.len()) {
                Ok(n) => n,
                Err(e) => {
                    if let Some(p) = src {
                        self.reason(p, Reason::SingleValueTaken, format!("{}: {e}", row.o));
                    }
                    return None;
                }
            }
        };
        let n = self.node_mut(&node);
        match &n.value {
            Some(existing) if *existing != v => {
                let existing = existing.as_text();
                if let Some(p) = src {
                    self.reason(p, Reason::SingleValueTaken, format!("{}: the element already holds '{existing}'", row.o));
                }
                None
            }
            // The same value again, from another place of the message: the
            // element keeps the place it was first read from, and the
            // second one is in it too.
            Some(_) => {
                if let (Some(first), Some(again)) = (n.src, src) {
                    if first != again {
                        self.consumed.insert(again);
                    }
                } else if n.src.is_none() {
                    n.src = src;
                }
                Some(node)
            }
            None => {
                n.value = Some(v);
                n.src = src;
                Some(node)
            }
        }
    }

    // -----------------------------------------------------------------
    // References asked for by message rows
    // -----------------------------------------------------------------

    /// Link each Reference the message rows ask for to its resource. The
    /// link is kept only while the target survives (see `post`).
    pub fn link(&mut self) {
        let pending = std::mem::take(&mut self.pending);
        for p in &pending {
            let r = p.row;
            let Some(res) = self.find(p.scope, &r.res) else {
                continue;
            };
            let origin = Position::segment(p.segment as u32);
            let app = match (p.via_app, p.via_first, r.path.steps.first()) {
                (Some(a), Some(first), Some(s)) if s.e == first => a,
                _ => self.app(),
            };
            let info = plain_kinds(&r.path);
            match &r.val {
                super::model::RefValue::Id(k) => {
                    let target = if k.t == "Bundle" { Some(Target::Bundle) } else { self.find(p.scope, k).map(Target::Res) };
                    let Some(target) = target else {
                        // The segment map linked one already (Encounter.diagnosis
                        // to the Condition its path made): nothing is missing.
                        let n = r.path.steps.len();
                        if links_to(&self.resources, &self.resources[res].node, &r.path.steps[..n.saturating_sub(1)], &k.t) {
                            continue;
                        }
                        let pair = (Self::key_text(&r.res), Self::key_text(k));
                        if !self.missing_links.insert(pair) {
                            continue;
                        }
                        self.note(
                            "reference_target_missing",
                            Severity::Info,
                            vec![("from", Self::key_text(&r.res)), ("to", Self::key_text(k))],
                            format!("{} is not linked to {}: the message made no {}", Self::key_text(&r.res), Self::key_text(k), k.t),
                            Some(origin),
                        );
                        continue;
                    };
                    if target == Target::Res(res) {
                        continue;
                    }
                    // The path ends with `.reference`: the link goes on the
                    // Reference before it.
                    let n = r.path.steps.len();
                    let Ok(node) = self.walk(&NodeRef::root(res), &r.path, &info, app, 1, origin, n.saturating_sub(1)) else { continue };
                    let node_ref = self.node_mut(&node);
                    match node_ref.target {
                        Some(t) if t != target => {
                            // Already linked elsewhere: a new instance.
                            let new_app = self.app();
                            if let Ok(node) = self.walk(&NodeRef::root(res), &r.path, &plain_kinds(&r.path), new_app, 1, origin, n.saturating_sub(1)) {
                                self.node_mut(&node).target = Some(target);
                            }
                        }
                        _ => node_ref.target = Some(target),
                    }
                }
                super::model::RefValue::Lit(text) => {
                    let leaf = r.path.steps.last().map(|s| s.ty.clone()).unwrap_or_default();
                    if let Ok(pv) = to_primitive(&leaf, text, &self.zones) {
                        if let Ok(node) = self.walk(&NodeRef::root(res), &r.path, &info, app, 1, origin, r.path.steps.len()) {
                            let n = self.node_mut(&node);
                            if n.value.is_none() {
                                n.value = Some(pv);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A row writing an Attachment's contentType, which R4 binds to the
/// media types (BCP 13).
fn is_media_type_row(row: &Row) -> bool {
    row.bind.as_deref().is_some_and(|vs| vs.split('|').next() == Some("http://hl7.org/fhir/ValueSet/mimetypes"))
}

/// Base64 data as sent, checked and without the white space a sender may
/// break it with; missing padding is added.
fn base64_payload(raw: &str) -> Result<String, String> {
    let mut out: String = if raw.bytes().any(|b| b.is_ascii_whitespace()) { raw.chars().filter(|c| !c.is_ascii_whitespace()).collect() } else { raw.to_string() };
    let body = out.trim_end_matches('=');
    let padding = out.len() - body.len();
    let alphabet = |b: u8| b.is_ascii_alphanumeric() || b == b'+' || b == b'/';
    if let Some(at) = body.bytes().position(|b| !alphabet(b)) {
        return Err(format!("ED.5 is not base64 (character {} at {at})", body[at..].chars().next().unwrap_or('?').escape_default()));
    }
    if padding > 2 || body.len() % 4 == 1 || (padding > 0 && !out.len().is_multiple_of(4)) {
        return Err("ED.5 is not base64 (its length is not that of whole groups of four characters)".into());
    }
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    Ok(out)
}

/// Hexadecimal data as sent (pairs of digits), as bytes.
fn hex_bytes(raw: &str) -> Result<Vec<u8>, String> {
    let digits: Vec<u8> = raw.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !digits.len().is_multiple_of(2) {
        return Err("ED.5 is not hexadecimal data (an odd number of digits)".into());
    }
    digits
        .chunks(2)
        .map(|p| std::str::from_utf8(p).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or_else(|| "ED.5 is not hexadecimal data".to_string()))
        .collect()
}

/// A row writing only constants: it reads nothing of its source's value.
fn constant_only(row: &Row) -> bool {
    row.dt.is_none() && row.set.as_ref().is_some_and(|parts| !parts.iter().any(|p| matches!(p, Part::Ref(_))))
}

/// A value that is one simple value, with no components.
fn single_leaf(v: Val) -> bool {
    let mut leaves = Vec::new();
    v.valued_leaves(&mut leaves);
    leaves.len() <= 1
}

/// Whether the elements at `steps` below `node` (every instance of a
/// repeating one) hold a Reference to a resource of type `ty`.
fn links_to(resources: &[Resource], node: &Node, steps: &[Step], ty: &str) -> bool {
    match steps.split_first() {
        None => matches!(node.target, Some(Target::Res(t)) if &*resources[t].node.ty == ty),
        Some((step, rest)) => node.field(&step.e).is_some_and(|f| f.items.iter().any(|i| links_to(resources, &i.node, rest, ty))),
    }
}

/// Whether `node` holds a value of another repetition of the field `at`
/// is in: an element holding one value that an earlier repetition filled.
/// Other fields filling it (OBX-6's units beside OBX-5's value) do not
/// count.
fn filled_by_another_repetition(node: &Node, at: Position) -> bool {
    if at.field == 0 {
        return false;
    }
    let mut found = false;
    node.walk(&mut |n| {
        if let Some(p) = n.src {
            found |= p.segment_index == at.segment_index && p.field == at.field && p.repetition != at.repetition && p.repetition != 0;
        }
    });
    found
}

/// Whether a message row makes its resource rather than adding to one
/// made around it: its References give the resource the link by which it
/// is about someone or something (subject, patient, beneficiary, target),
/// which the guide writes where a resource is born. Rows adding to a
/// resource (PD1, NK1 or PV1 to Patient[1], NTE to its Observation) give
/// none.
fn makes_resource(row: &MessageRow) -> bool {
    const LINKS: &[&str] = &["subject", "patient", "beneficiary", "target"];
    row.refs.iter().any(|r| r.res == row.res && r.path.steps.first().is_some_and(|s| LINKS.contains(&s.e.as_str())))
}

/// Whether a condition requires field `f` of `seg` to be absent: a
/// conjunct `NOT <seg>-<f> VALUED`.
fn tests_absence(c: &Cond, seg: &str, f: u32) -> bool {
    match c {
        Cond::And(cs) => cs.iter().any(|c| tests_absence(c, seg, f)),
        Cond::Not(inner) => matches!(&**inner, Cond::Valued(super::model::Operand::Ref(r))
            if r.seg.as_deref() == Some(seg) && r.f == Some(f) && r.c.is_none()),
        _ => false,
    }
}

const NULL_NOTE: &str = "the HL7 null \"\": nothing to convert";

/// Whether a condition picks OBX-5 values of value type `ty` (`OBX-2
/// EQUALS "ED"`, `OBX-2 IN ("DT", "DTM", "TS")`), outside a negation.
fn selects_obx_type(c: &Cond, ty: &str) -> bool {
    let is_obx2 = |o: &super::model::Operand| matches!(o, super::model::Operand::Ref(r) if r.seg.as_deref() == Some("OBX") && r.f == Some(2) && r.c.is_none());
    let lit = |o: &super::model::Operand| matches!(o, super::model::Operand::Lit(l) if l == ty);
    match c {
        Cond::And(cs) | Cond::Or(cs) => cs.iter().any(|c| selects_obx_type(c, ty)),
        Cond::Eq(a, b) => is_obx2(a) && lit(b) || is_obx2(b) && lit(a),
        Cond::In { of, vals } => is_obx2(of) && vals.iter().any(|v| v == ty),
        _ => false,
    }
}

const PROVENANCE_OFF: &str = "the guide maps it to a Provenance, and the conversion was asked for no Provenance";

fn dropped_reason(d: &super::model::DroppedRow) -> (Reason, String) {
    use super::model::DropReason::*;
    let detail = d.detail.clone().unwrap_or_default();
    match d.why {
        ExtensionUndefined => (Reason::IgExtensionUndefined, format!("{}: the guide maps it to an extension it does not define ({detail})", d.o)),
        Override => (Reason::DroppedByQuality, format!("{}: {detail}", d.o)),
        why => (Reason::DroppedByQuality, format!("{}: the guide's row cannot be used ({}: {detail})", d.o, format!("{why:?}").to_lowercase())),
    }
}

/// A value read for a row: one value of the message, or several text
/// repetitions joined into one (by its index in `Engine::joined`).
#[derive(Clone, Copy)]
enum JoinedOrVal<'m> {
    Val(Val<'m>),
    Joined(usize),
}

fn is_text_obx(eng: &Engine, seg: usize) -> bool {
    let first = eng.view.field(seg, 2).and_then(|f| f.first_valued());
    let t = first.map(|v| eng.text(v)).unwrap_or_default();
    matches!(t.as_str(), "ST" | "TX" | "FT")
}

/// The text of every repetition of a field, one per line, kept by the
/// engine; returns its index.
fn field_text_joined(eng: &mut Engine<'_, '_>, seg: usize, f: u32) -> usize {
    let field = eng.view.field(seg, f).expect("the field was read");
    let reps: Vec<Val> = field.valued_reps().filter(|(_, v)| v.is_valued()).map(|(_, v)| v).collect();
    let text = reps.iter().map(|v| eng.text_noted(*v)).collect::<Vec<_>>().join("\n");
    let pos = Position::field(seg as u32, f as u16, 0);
    eng.joined.push((text, pos));
    eng.joined.len() - 1
}

/// Condition facts as seen from a segment (and data type values).
struct EngineFacts<'a, 'm, 's> {
    eng: &'a Engine<'m, 's>,
    ctx: &'a Ctx<'m>,
}

impl<'m> EngineFacts<'_, 'm, '_> {
    fn segment(&self, seg: &str) -> Option<usize> {
        if self.eng.view.segment_type(self.ctx.seg) == seg {
            return Some(self.ctx.seg);
        }
        self.eng.matched.find_segment(self.ctx.scope, |i| self.eng.view.segment_type(i) == seg)
    }

    fn resolve(&self, r: &SrcRef) -> Option<Val<'m>> {
        let mut v = if let Some(dt) = &r.dt {
            let (_, v) = self.ctx.dts.iter().rev().find(|(t, _)| t == dt).or(self.ctx.dts.last())?;
            *v
        } else {
            let seg = self.segment(r.seg.as_deref()?)?;
            let f = r.f?;
            let field = self.eng.view.field(seg, f)?;
            let rep = match self.ctx.field {
                Some((cf, rep)) if cf == f && seg == self.ctx.seg => rep,
                _ => {
                    // In an `[each]` instance, a field that repeats is read
                    // at the instance's value (the k-th repetition holding
                    // one, as instances are numbered), else at its first.
                    let at_instance = self.ctx.instance.filter(|_| seg == self.ctx.seg).and_then(|k| field.nth_valued(k));
                    at_instance.or_else(|| field.nth_valued(1)).map(|(n, _)| n).unwrap_or(1)
                }
            };
            field.rep(rep)?
        };
        if let Some(c) = r.c {
            v = v.part(c);
        }
        if let Some(s) = r.s {
            v = v.part(s);
        }
        Some(v)
    }
}

impl Facts for EngineFacts<'_, '_, '_> {
    fn text(&self, r: &SrcRef) -> Option<String> {
        let v = self.resolve(r)?;
        let t = self.eng.text(v);
        (!t.is_empty()).then_some(t)
    }

    fn valued(&self, r: &SrcRef) -> bool {
        self.resolve(r).is_some_and(|v| v.is_valued())
    }

    fn count(&self, r: &SrcRef) -> usize {
        let Some(seg) = r.seg.as_deref().and_then(|s| self.segment(s)) else { return 0 };
        let Some(field) = r.f.and_then(|f| self.eng.view.field(seg, f)) else { return 0 };
        let n = field.count();
        // A text OBX-5 is one value however many lines it has.
        if r.f == Some(5) && self.eng.view.segment_type(seg) == "OBX" && is_text_obx(self.eng, seg) {
            return n.min(1);
        }
        n
    }

    fn segment_present(&self, seg: &str) -> bool {
        self.segment(seg).is_some()
    }
}
