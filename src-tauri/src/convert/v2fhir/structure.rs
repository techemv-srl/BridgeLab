//! Matching the segments of a message to the guide's structure for it.
//!
//! The guide's structure is the v2.9 one with deprecated segments kept, a
//! superset of what v2.3 to v2.8 send, so a forward, greedy match is
//! almost always enough: each segment goes to the first place at or after
//! the current one that takes it, entering a group where the segment can
//! start it and opening a new occurrence of a repeating group when its
//! first segment comes again. An optional group is not entered when the
//! message does not send the segments it requires after that one: an OBX
//! after an ORC is no ORDER_DOCUMENT without the TXA it requires.
//!
//! Two rules keep a stray segment from derailing the rest:
//!
//! - A segment is not matched to an optional place further on if that
//!   means passing a required one whose segment the message still has to
//!   send in the occurrence being matched: a PRT after PD1 in ADT_A09 does
//!   not jump past PV1 into the OBSERVATION group, which would leave PV1
//!   and everything after it without a place. The occurrence of a
//!   repeating group ends where a segment that can only start a new one
//!   comes: an order whose OBR never came (the message sent it before the
//!   ORC) does not wait for the next order's OBR.
//! - A segment the match has passed (DG1 sent before AL1, NK1 after PV1,
//!   EVN after PID), could not place, or would only reach by passing a
//!   required one goes to its place in the structure when that place is
//!   clear: the one place the structure has for it (or, when passing was
//!   refused, the place the match was heading for), in the occurrence
//!   being matched or in a new one the segment starts. A segment starts an
//!   occurrence only as its first item: a PD1 does not start a PATIENT
//!   group, whose PID comes first. The match itself stays where it was,
//!   and the segment is marked out of order for the report (and converted
//!   after the segments in order, so that what it adds to is there).
//!
//! A segment with no place at all (a Z segment, one with several possible
//! places) stays where the match is and is reported.
//!
//! Matching also lays out the *scopes* resource keys live in: one per
//! occurrence of a repeating group, and one per occurrence of a repeating
//! segment (each OBX of ADT_A01's OBSERVATION group is its own
//! Observation). A segment that does not repeat, in a group that does not
//! either, belongs to the scope around it.

use std::collections::{HashMap, HashSet};

use crate::convert::v2fhir::model::{GroupNode, Node, SegmentNode};

pub(crate) type ScopeId = usize;

#[derive(Debug)]
pub(crate) struct Scope {
    pub parent: Option<ScopeId>,
    /// The message segments (indexes) of this scope, in message order:
    /// those directly in it, and the occurrences of repeating segments
    /// whose own scopes are its children (so that a condition on `ORC-2`
    /// finds the ORC of its order group).
    pub segments: Vec<usize>,
}

/// Where one segment of the message went.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SegMatch<'s> {
    /// The structure node it matched; None for a segment with no place.
    pub node: Option<&'s SegmentNode>,
    pub scope: ScopeId,
    /// Placed at its one place in the structure after the match had gone
    /// past it (or could not reach it): the message has it out of order.
    pub out_of_order: bool,
}

#[derive(Debug)]
pub(crate) struct Matched<'s> {
    pub scopes: Vec<Scope>,
    pub segments: Vec<SegMatch<'s>>,
}

impl Matched<'_> {
    /// The scope and its ancestors, innermost first.
    pub fn chain(&self, scope: ScopeId) -> impl Iterator<Item = ScopeId> + '_ {
        std::iter::successors(Some(scope), move |s| self.scopes[*s].parent)
    }

    /// The occurrence of segment `seg` a value in `scope` refers to: the
    /// first one in the nearest scope (itself, then outwards) that has one.
    pub fn find_segment(&self, scope: ScopeId, is_wanted: impl Fn(usize) -> bool) -> Option<usize> {
        self.chain(scope).find_map(|s| self.scopes[s].segments.iter().copied().find(|i| is_wanted(*i)))
    }
}

/// The groups each segment node of a structure is in, outermost first: what
/// the report names to say where a segment stands.
pub(crate) fn groups_of(structure: &[Node]) -> HashMap<*const SegmentNode, Vec<&str>> {
    fn walk<'s>(nodes: &'s [Node], path: &mut Vec<&'s str>, out: &mut HashMap<*const SegmentNode, Vec<&'s str>>) {
        for n in nodes {
            match n {
                Node::Segment(s) => {
                    out.insert(s as *const _, path.clone());
                }
                Node::Group(g) => {
                    path.push(&g.group);
                    walk(&g.items, path, out);
                    path.pop();
                }
            }
        }
    }
    let mut out = HashMap::new();
    walk(structure, &mut Vec::new(), &mut out);
    out
}

/// Whether the structure has a place for segment `seg` anywhere.
pub(crate) fn has_segment(nodes: &[Node], seg: &str) -> bool {
    nodes.iter().any(|n| match n {
        Node::Segment(s) => s.seg == seg,
        Node::Group(g) => has_segment(&g.items, seg),
    })
}

struct Frame<'s> {
    /// The group this frame matches the items of; None for the message.
    group: Option<&'s GroupNode>,
    items: &'s [Node],
    /// The item last matched, and how many times in a row.
    idx: usize,
    count: usize,
    scope: ScopeId,
}

/// A place of a segment: the groups on the way, outermost first, and the
/// segment node.
type Place<'s> = (Vec<&'s GroupNode>, &'s SegmentNode);

struct Matcher<'s, 't> {
    /// The message's segment types, in order.
    types: &'t [&'t str],
    frames: Vec<Frame<'s>>,
    scopes: Vec<Scope>,
    first: HashMap<*const GroupNode, Vec<&'s str>>,
    /// The last position of each segment type in the message.
    last: HashMap<&'s str, usize>,
    /// Segment nodes that do not repeat, by the scope they were matched
    /// in: such a place holds one segment.
    filled: HashSet<(*const SegmentNode, ScopeId)>,
    /// Groups entered, by the scope of the occurrence they are in (a group
    /// that does not repeat shares its parent's): where a segment of the
    /// group can join without starting it.
    entered: HashSet<(*const GroupNode, ScopeId)>,
    /// Where each segment id has places in the structure.
    places: HashMap<&'s str, Vec<Place<'s>>>,
}

/// What looking for a place in one frame found.
enum Found<'s> {
    Here(SegMatch<'s>),
    /// Nothing in this frame; an outer one may have it.
    NotHere,
    /// The only place further on, item `.1` of frame `.0`, passes a
    /// required segment the message still has to send: the segment is out
    /// of place.
    Blocked(usize, usize),
}

/// Match `segment_types` (the message's segments in order) to `structure`.
pub(crate) fn match_segments<'s>(structure: &'s [Node], segment_types: &[&str]) -> Matched<'s> {
    let mut places: HashMap<&'s str, Vec<Place<'s>>> = HashMap::new();
    fn walk<'s>(nodes: &'s [Node], path: &mut Vec<&'s GroupNode>, out: &mut HashMap<&'s str, Vec<Place<'s>>>) {
        for n in nodes {
            match n {
                Node::Segment(s) => out.entry(s.seg.as_str()).or_default().push((path.clone(), s)),
                Node::Group(g) => {
                    path.push(g);
                    walk(&g.items, path, out);
                    path.pop();
                }
            }
        }
    }
    walk(structure, &mut Vec::new(), &mut places);
    let mut last: HashMap<&'s str, usize> = HashMap::new();
    for (i, t) in segment_types.iter().enumerate() {
        // Keyed by the structure's own spelling: a type the structure does
        // not have is never a required segment's.
        if let Some((k, _)) = places.get_key_value::<str>(t) {
            last.insert(*k, i);
        }
    }
    let mut m = Matcher {
        types: segment_types,
        frames: vec![Frame { group: None, items: structure, idx: 0, count: 0, scope: 0 }],
        scopes: vec![Scope { parent: None, segments: Vec::new() }],
        first: HashMap::new(),
        last,
        filled: HashSet::new(),
        entered: HashSet::new(),
        places,
    };
    let mut out = Vec::with_capacity(segment_types.len());
    for (i, seg) in segment_types.iter().enumerate() {
        let found = m.place(seg, i);
        out.push(found);
    }
    Matched { scopes: m.scopes, segments: out }
}

fn is_opt(n: &Node) -> bool {
    match n {
        Node::Segment(s) => s.opt,
        Node::Group(g) => g.opt,
    }
}

impl<'s> Matcher<'s, '_> {
    fn new_scope(&mut self, parent: ScopeId) -> ScopeId {
        self.scopes.push(Scope { parent: Some(parent), segments: Vec::new() });
        self.scopes.len() - 1
    }

    /// The segments a group can start with: those of its items up to the
    /// first that must be there.
    fn first_set(&mut self, group: &'s GroupNode) -> Vec<&'s str> {
        if let Some(set) = self.first.get(&(group as *const _)) {
            return set.clone();
        }
        let mut set = Vec::new();
        for item in &group.items {
            let (opt, starts) = match item {
                Node::Segment(s) => (s.opt, vec![s.seg.as_str()]),
                Node::Group(g) => (g.opt, self.first_set(g)),
            };
            set.extend(starts);
            if !opt {
                break;
            }
        }
        self.first.insert(group as *const _, set.clone());
        set
    }

    /// Whether the message still has to send a segment that starts `node`
    /// (a required item of frame `depth`) after the one at `index`, in the
    /// occurrence being matched. The occurrence of a repeating group around
    /// the frame ends at the first segment that starts such a group and is
    /// not one of `node`'s: an order (ORC, OBR) that comes first starts
    /// the next order, so an OBR after it is that order's, not this one's.
    fn still_to_come(&mut self, node: &'s Node, depth: usize, index: usize) -> bool {
        let anchors = match node {
            Node::Segment(s) => vec![s.seg.as_str()],
            Node::Group(g) => self.first_set(g),
        };
        if !anchors.iter().any(|a| self.last.get(a).is_some_and(|&l| l > index)) {
            return false;
        }
        let around: Vec<&'s GroupNode> = self.frames[..=depth].iter().filter_map(|f| f.group).filter(|g| g.rep).collect();
        let mut starters: Vec<&'s str> = Vec::new();
        for g in around {
            starters.extend(self.first_set(g).into_iter().filter(|s| !anchors.contains(s)));
        }
        for t in &self.types[index + 1..] {
            if anchors.contains(t) {
                return true;
            }
            if starters.contains(t) {
                return false;
            }
        }
        false
    }

    /// Whether the message, after the segment at `index`, still sends
    /// the segments group `g` requires besides the one `seg` starts it
    /// with: an OBX after an ORC is no ORDER_DOCUMENT (OBX PRT TXA)
    /// without a TXA to come.
    fn completes(&mut self, g: &'s GroupNode, seg: &str, index: usize) -> bool {
        let mut entered = false;
        for item in &g.items {
            let anchors = match item {
                Node::Segment(s) => vec![s.seg.as_str()],
                Node::Group(x) => self.first_set(x),
            };
            if !entered {
                entered = anchors.contains(&seg);
                if entered {
                    continue;
                }
            }
            if entered && !is_opt(item) && !anchors.iter().any(|a| self.last.get(a).is_some_and(|&l| l > index)) {
                return false;
            }
        }
        true
    }

    fn place(&mut self, seg: &str, index: usize) -> SegMatch<'s> {
        // From the innermost frame outwards: the first that takes the
        // segment at or after its current item.
        let mut blocked = None;
        for depth in (0..self.frames.len()).rev() {
            match self.find_in(depth, seg, index) {
                Found::Here(m) => return m,
                Found::NotHere => continue,
                Found::Blocked(d, i) => {
                    blocked = Some((d, i));
                    break;
                }
            }
        }
        let placed = match blocked {
            // The place it was heading for, without passing the required
            // segment: the match stays before it.
            Some((d, i)) => self.blocked_place(seg, index, d, i),
            None => self.out_of_order(seg, index),
        };
        if let Some(m) = placed {
            return m;
        }
        // No place: it stays with the segments around it.
        let scope = self.frames.last().map(|f| f.scope).unwrap_or(0);
        self.scopes[scope].segments.push(index);
        SegMatch { node: None, scope, out_of_order: false }
    }

    /// Try the items of frame `depth` from its current one on; on success
    /// the frames above it are gone and the segment is matched.
    fn find_in(&mut self, depth: usize, seg: &str, index: usize) -> Found<'s> {
        let (items, idx, count) = {
            let f = &self.frames[depth];
            (f.items, f.idx, f.count)
        };
        // Required items passed over on the way to a candidate.
        let mut passed: Vec<&'s Node> = Vec::new();
        for (i, item) in items.iter().enumerate().skip(idx) {
            let again = i == idx && count > 0;
            let takes = match item {
                Node::Segment(s) => s.seg == seg && (!again || s.rep),
                Node::Group(g) => (!again || g.rep) && self.first_set(g).contains(&seg) && (!g.opt || self.completes(g, seg, index)),
            };
            if takes && is_opt(item) {
                let mut blocked = false;
                for p in &passed {
                    blocked |= self.still_to_come(p, depth, index);
                }
                if blocked {
                    return Found::Blocked(depth, i);
                }
            }
            match item {
                Node::Segment(s) if takes => {
                    self.frames.truncate(depth + 1);
                    let f = &mut self.frames[depth];
                    f.count = if again { count + 1 } else { 1 };
                    f.idx = i;
                    let parent = f.scope;
                    let scope = if s.rep { self.new_scope(parent) } else { parent };
                    if scope != parent {
                        self.scopes[parent].segments.push(index);
                    }
                    self.scopes[scope].segments.push(index);
                    if !s.rep {
                        self.filled.insert((s as *const _, scope));
                    }
                    return Found::Here(SegMatch { node: Some(s), scope, out_of_order: false });
                }
                Node::Group(g) if takes => {
                    self.frames.truncate(depth + 1);
                    let f = &mut self.frames[depth];
                    f.count = if again { count + 1 } else { 1 };
                    f.idx = i;
                    let parent = f.scope;
                    let scope = if g.rep { self.new_scope(parent) } else { parent };
                    self.entered.insert((g as *const _, scope));
                    self.frames.push(Frame { group: Some(g), items: &g.items, idx: 0, count: 0, scope });
                    let inner = self.frames.len() - 1;
                    return self.find_in(inner, seg, index);
                }
                _ => {}
            }
            if !again && !is_opt(item) {
                passed.push(item);
            }
        }
        Found::NotHere
    }

    /// A segment the match cannot take where it is, placed at its one
    /// place in the structure, if it has one (see [`Matcher::place_at`]).
    fn out_of_order(&mut self, seg: &str, index: usize) -> Option<SegMatch<'s>> {
        let [(groups, node)] = self.places.get(seg)?.as_slice() else { return None };
        let (groups, node) = (groups.clone(), *node);
        self.place_at(&groups, node, index)
    }

    /// A segment the match would only reach by passing a required one
    /// still to come, placed where it was heading (item `item` of frame
    /// `depth`, or in it), the match staying before the required one.
    fn blocked_place(&mut self, seg: &str, index: usize, depth: usize, item: usize) -> Option<SegMatch<'s>> {
        let open: Vec<&'s GroupNode> = self.frames[1..=depth].iter().filter_map(|f| f.group).collect();
        let target = &self.frames[depth].items[item];
        let candidates: Vec<Place<'s>> = self
            .places
            .get(seg)?
            .iter()
            .filter(|(groups, node)| {
                groups.len() >= open.len()
                    && groups.iter().zip(&open).all(|(a, b)| std::ptr::eq(*a, *b))
                    && match target {
                        Node::Segment(s) => groups.len() == open.len() && std::ptr::eq(*node, s),
                        Node::Group(g) => groups.get(open.len()).is_some_and(|x| std::ptr::eq(*x, g)),
                    }
            })
            .cloned()
            .collect();
        candidates.into_iter().find_map(|(groups, node)| self.place_at(&groups, node, index))
    }

    /// Place a segment at `node` (inside `groups`), out of the match's
    /// order, if the occurrence it belongs to is clear: each group on the
    /// way is the occurrence being matched (a repeating group's open one,
    /// or one entered in it), or a new one the segment starts, as its
    /// first item, and so is every group inside a new one. The match
    /// stays where it was.
    fn place_at(&mut self, groups: &[&'s GroupNode], node: &'s SegmentNode, index: usize) -> Option<SegMatch<'s>> {
        // Check first: from which group on the segment starts occurrences,
        // and the scope of the occurrence it joins before that.
        let mut scope = 0;
        let mut fresh = None;
        for (k, g) in groups.iter().enumerate() {
            if fresh.is_none() {
                if g.rep {
                    if let Some(s) = self.frames.iter().find(|f| f.group.is_some_and(|x| std::ptr::eq(x, *g))).map(|f| f.scope) {
                        scope = s;
                        continue;
                    }
                } else if self.entered.contains(&(*g as *const _, scope)) {
                    continue;
                }
                fresh = Some(k);
            }
            let first = g.items.first();
            let starts = match groups.get(k + 1) {
                Some(inner) => matches!(first, Some(Node::Group(x)) if std::ptr::eq(x, *inner)),
                None => matches!(first, Some(Node::Segment(x)) if std::ptr::eq(x, node)),
            };
            if !starts {
                return None;
            }
        }
        if fresh.is_none() && !node.rep && self.filled.contains(&(node as *const _, scope)) {
            return None;
        }
        // Then the occurrences the segment starts.
        for g in &groups[fresh.unwrap_or(groups.len())..] {
            if g.rep {
                scope = self.new_scope(scope);
            }
            self.entered.insert((*g as *const _, scope));
        }
        let own = if node.rep { self.new_scope(scope) } else { scope };
        if own != scope {
            self.scopes[scope].segments.push(index);
        }
        self.scopes[own].segments.push(index);
        if !node.rep {
            self.filled.insert((node as *const _, own));
        }
        Some(SegMatch { node: Some(node), scope: own, out_of_order: true })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::v2fhir::data::mappings;

    fn run<'s>(structure: &'s [Node], segs: &str) -> (Matched<'s>, Vec<&'s str>) {
        let types: Vec<&str> = segs.split(' ').collect();
        let m = match_segments(structure, &types);
        let nodes = m.segments.iter().map(|s| s.node.map(|n| n.seg.as_str()).unwrap_or("-")).collect();
        (m, nodes)
    }

    #[test]
    fn oru_groups_nest_and_repeat() {
        let oru = &mappings().messages["ORU_R01"].structure;
        let (m, nodes) = run(oru, "MSH PID PV1 ORC OBR NTE OBX NTE OBX OBR OBX ZXY OBX");
        assert_eq!(nodes, ["MSH", "PID", "PV1", "ORC", "OBR", "NTE", "OBX", "NTE", "OBX", "OBR", "OBX", "-", "OBX"]);
        let s = &m.segments;
        // PID and PV1 share the PATIENT_RESULT occurrence; the order group
        // is inside it; each OBX has its own OBSERVATION occurrence, inside
        // its order's.
        assert_eq!(s[1].scope, s[2].scope);
        assert_ne!(s[1].scope, 0);
        assert_eq!(s[3].scope, s[4].scope, "ORC and OBR: one order");
        assert_eq!(m.scopes[s[4].scope].parent, Some(s[1].scope));
        assert_ne!(s[6].scope, s[8].scope);
        assert_eq!(m.scopes[s[6].scope].parent, Some(s[4].scope));
        assert_eq!(m.scopes[s[8].scope].parent, Some(s[4].scope));
        // The second OBR opens a new order in the same patient result.
        assert_ne!(s[9].scope, s[4].scope);
        assert_eq!(m.scopes[s[9].scope].parent, Some(s[1].scope));
        // The Z segment stays in the observation before it.
        assert_eq!(s[11].scope, s[10].scope);
        // From the OBX, the ORC of its order and the PV1 of its patient.
        let types = ["MSH", "PID", "PV1", "ORC", "OBR", "NTE", "OBX", "NTE", "OBX", "OBR", "OBX", "ZXY", "OBX"];
        assert_eq!(m.find_segment(s[6].scope, |i| types[i] == "ORC"), Some(3));
        assert_eq!(m.find_segment(s[6].scope, |i| types[i] == "PV1"), Some(2));
        assert_eq!(m.find_segment(s[10].scope, |i| types[i] == "ORC"), None);
    }

    #[test]
    fn v2_3_oru_without_orc_and_patient_result_repeats() {
        let oru = &mappings().messages["ORU_R01"].structure;
        let (m, nodes) = run(oru, "MSH PID OBR OBX OBX PID OBR OBX");
        assert!(nodes.iter().all(|n| *n != "-"), "{nodes:?}");
        assert_ne!(m.segments[1].scope, m.segments[5].scope, "a new patient result");
    }

    #[test]
    fn adt_repeating_segments_get_their_own_scope_and_out_of_order_ones_their_place() {
        let adt = &mappings().messages["ADT_A01"].structure;
        let (m, nodes) = run(adt, "MSH EVN PID NK1 NK1 PV1 OBX OBX AL1 AL1 DG1 ZPI PD1");
        assert_eq!(nodes, ["MSH", "EVN", "PID", "NK1", "NK1", "PV1", "OBX", "OBX", "AL1", "AL1", "DG1", "-", "PD1"]);
        let s = &m.segments;
        assert_eq!(s[0].scope, 0);
        assert_eq!(s[2].scope, 0, "PID in the root");
        assert_ne!(s[3].scope, s[4].scope, "each NK1 its own");
        assert_ne!(s[6].scope, s[7].scope, "each OBX its own");
        assert_ne!(s[8].scope, s[9].scope);
        assert_eq!(s[5].scope, 0);
        // PD1 after DG1: at its one place, in the root, marked.
        assert!(s[12].out_of_order && s[12].scope == 0);
        assert!(!s[10].out_of_order && !s[11].out_of_order);
        // A second PD1 has no place left.
        let (_, nodes) = run(adt, "MSH EVN PID PD1 PV1 PD1");
        assert_eq!(nodes, ["MSH", "EVN", "PID", "PD1", "PV1", "-"]);
    }

    /// Segments sent before or after where the structure has them keep
    /// their place; the match goes on from where it was.
    #[test]
    fn out_of_order_segments_go_to_their_one_place() {
        let adt = &mappings().messages["ADT_A01"].structure;
        for (segs, expected) in [
            ("MSH EVN PID PV1 NK1", "MSH EVN PID PV1 NK1"),
            ("MSH EVN PID PV1 DG1 AL1", "MSH EVN PID PV1 DG1 AL1"),
            ("MSH EVN PID PV1 IN1 DG1 AL1", "MSH EVN PID PV1 IN1 DG1 AL1"),
            ("MSH EVN PID OBX PV1 PV2", "MSH EVN PID OBX PV1 PV2"),
            ("MSH PID EVN PV1", "MSH PID EVN PV1"),
            ("MSH EVN PID PV1 ROL PV2", "MSH EVN PID PV1 ROL PV2"),
        ] {
            let (m, nodes) = run(adt, segs);
            assert_eq!(nodes.join(" "), expected, "{segs}");
            let late: Vec<bool> = m.segments.iter().map(|s| s.out_of_order).collect();
            assert!(late.iter().any(|l| *l), "{segs}: {late:?}");
        }
        // OBX before PV1: the OBX gets its own OBSERVATION occurrence, and
        // PV1 is still matched in the root.
        let (m, _) = run(adt, "MSH EVN PID OBX PV1");
        assert!(m.segments[3].out_of_order && m.segments[3].scope != 0);
        assert!(!m.segments[4].out_of_order && m.segments[4].scope == 0);
        // In an ORU, a PV1 after the order belongs to the patient result
        // being matched.
        let oru = &mappings().messages["ORU_R01"].structure;
        let (m, nodes) = run(oru, "MSH PID OBR OBX PV1 PID OBR OBX");
        assert_eq!(nodes.join(" "), "MSH PID OBR OBX PV1 PID OBR OBX");
        assert!(m.segments[4].out_of_order);
        assert_eq!(m.segments[4].scope, m.segments[1].scope, "the first patient's");
        // A segment with several places (ROL, NTE) has none to go back to.
        let (_, nodes) = run(adt, "MSH EVN PID PV1 ROL AL1 ROL");
        assert_eq!(nodes.last(), Some(&"-"));
    }

    /// The segment order of every catalogue version from 2.3 to 2.7 fits
    /// the guide's structures: each segment of each shipped structure (and
    /// of ADT_A03, converted with ADT_A01's rows in its own order), sent
    /// once and sent twice where it repeats, has its place, in order. The
    /// differences the converter lives with are listed with why.
    #[test]
    fn catalogue_versions_fit_the_guides_structures() {
        use crate::parser::hl7::schema::{self, Hl7Version, MessageElement};
        fn flatten(elements: &[MessageElement], twice: bool, out: &mut Vec<String>) {
            for e in elements {
                let times = match e {
                    MessageElement::Segment { repeats, .. } | MessageElement::Group { repeats, .. } | MessageElement::Choice { repeats, .. } => {
                        if *repeats && twice { 2 } else { 1 }
                    }
                };
                for _ in 0..times {
                    match e {
                        MessageElement::Segment { code, .. } => out.push(code.clone()),
                        MessageElement::Group { elements, .. } => flatten(elements, twice, out),
                        MessageElement::Choice { segments, .. } => out.extend(segments.first().cloned()),
                    }
                }
            }
        }
        // (version, structure, segment): accepted, and why.
        const ACCEPTED: &[(&str, &str, &str, &str)] = &[
            // The patient's NTE after NK1 (v2.3.1, v2.4): the guide orders
            // them the other way; it maps nothing from that NTE either way.
            ("2.3.1", "ORU_R01", "NTE", "patient NTE after NK1; mapped by nothing"),
            ("2.4", "ORU_R01", "NTE", "patient NTE after NK1; mapped by nothing"),
            // ROL in ORDER_OBSERVATION (v2.6), which v2.7 replaced with PRT:
            // the guide's structure has PRT only.
            ("2.6", "ORU_R01", "ROL", "replaced by PRT, which the guide has"),
            // The v2.3 catalogue lists DRG twice in ADT_A06, the first time
            // before OBX: the second has no place left, and OBX, AL1 and
            // DG1 after the first are converted at their places, out of
            // order.
            ("2.3", "ADT_A06", "DRG", "listed twice by the v2.3 catalogue"),
            ("2.3", "ADT_A06", "OBX", "after the catalogue's first DRG; converted at its place"),
            ("2.3", "ADT_A06", "AL1", "after the catalogue's first DRG; converted at its place"),
            ("2.3", "ADT_A06", "DG1", "after the catalogue's first DRG; converted at its place"),
        ];
        let set = mappings();
        let mut problems = Vec::new();
        for v in [Hl7Version::V2_3, Hl7Version::V2_3_1, Hl7Version::V2_4, Hl7Version::V2_5, Hl7Version::V2_5_1, Hl7Version::V2_6, Hl7Version::V2_7] {
            let catalogue = schema::cached(v);
            let mut pairs: Vec<(&str, &[Node])> = set.messages.iter().map(|(k, m)| (k.as_str(), m.structure.as_slice())).collect();
            pairs.push(("ADT_A03", crate::convert::v2fhir::data::event_structure("ADT^A03").expect("A03 has its own order")));
            for (name, structure) in pairs {
                let Some(m) = catalogue.message(name) else { continue };
                for twice in [false, true] {
                    let mut seq = Vec::new();
                    flatten(&m.elements, twice, &mut seq);
                    let types: Vec<&str> = seq.iter().map(String::as_str).collect();
                    let matched = match_segments(structure, &types);
                    for (s, t) in matched.segments.iter().zip(&types) {
                        let out = s.node.is_none() || s.out_of_order;
                        // Segments the guide's structures do not have at all
                        // (UAC, CTD, CTI, FT1, DSC…) are reported, not lost.
                        let known = has_segment(structure, t);
                        if out && known && !ACCEPTED.iter().any(|(av, an, at, _)| *av == v.as_str() && *an == name && at == t) {
                            problems.push(format!("{} {name}{}: {t}", v.as_str(), if twice { " (twice)" } else { "" }));
                        }
                    }
                }
            }
        }
        problems.dedup();
        assert!(problems.is_empty(), "segments without their place:\n{}", problems.join("\n"));
    }

    /// The groups of the place each segment matched, innermost last ("-"
    /// for none), and whether it is out of order.
    fn placed<'s>(structure: &'s [Node], segs: &str) -> (Matched<'s>, Vec<String>) {
        let (m, _) = run(structure, segs);
        let groups = groups_of(structure);
        let names = m
            .segments
            .iter()
            .map(|s| match s.node {
                None => "-".to_string(),
                Some(n) => {
                    let g = groups[&(n as *const _)].last().copied().unwrap_or("top");
                    format!("{}@{g}{}", n.seg, if s.out_of_order { "!" } else { "" })
                }
            })
            .collect();
        (m, names)
    }

    /// A segment sent before the one its group starts with starts no
    /// occurrence of it: a PD1 or a PV1 before an ORU's PID would open a
    /// patient result of its own, without the patient, and the PID another.
    #[test]
    fn a_segment_starts_a_group_only_as_its_first_item() {
        let oru = &mappings().messages["ORU_R01"].structure;
        let (m, names) = placed(oru, "MSH PD1 PID OBR OBX");
        assert_eq!(names, ["MSH@top", "-", "PID@PATIENT", "OBR@ORDER_OBSERVATION", "OBX@OBSERVATION"]);
        assert_eq!(m.scopes.iter().filter(|s| s.parent == Some(0)).count(), 1, "one patient result");
        let (_, names) = placed(oru, "MSH PV1 PID OBR OBX");
        assert_eq!(names[1], "-");
        // PV2 without its PV1: the VISIT group is not started by it.
        let (_, names) = placed(oru, "MSH PID PV2 OBR OBX");
        assert_eq!(names[2], "-");
        // A PV1 after the order still joins the patient result being matched,
        // whose PATIENT group its PID started.
        let (m, names) = placed(oru, "MSH PID OBR OBX PV1");
        assert_eq!(names[4], "PV1@VISIT!");
        assert_eq!(m.segments[4].scope, m.segments[1].scope);
        // An NK1 before the PID of an ADT starts a NEXT_OF_KIN group of its
        // own: its place is clear.
        let adt = &mappings().messages["ADT_A01"].structure;
        let (_, names) = placed(adt, "MSH EVN NK1 PID PV1");
        assert_eq!(names, ["MSH@top", "EVN@top", "NK1@NEXT_OF_KIN!", "PID@top", "PV1@top"]);
    }

    /// An order whose OBR came before its ORC: the required OBR the ORC's
    /// order still lacks is not the next order's, so its results take their
    /// place whether or not another order follows.
    #[test]
    fn an_order_ends_where_the_next_one_starts() {
        let oru = &mappings().messages["ORU_R01"].structure;
        let swapped = "MSH PID PV1 OBR ORC OBX OBX";
        let (_, alone) = placed(oru, swapped);
        assert_eq!(&alone[3..], ["OBR@ORDER_OBSERVATION", "ORC@COMMON_ORDER", "OBX@OBSERVATION", "OBX@OBSERVATION"]);
        let (m, names) = placed(oru, &format!("{swapped} ORC OBR OBX"));
        assert_eq!(&names[..7], alone.as_slice());
        assert_eq!(&names[7..], ["ORC@COMMON_ORDER", "OBR@ORDER_OBSERVATION", "OBX@OBSERVATION"]);
        // The next order is an order of its own.
        assert_ne!(m.segments[7].scope, m.segments[4].scope);
        assert_eq!(m.segments[7].scope, m.segments[8].scope);
    }

    /// A segment that would pass a required one still to come goes where
    /// the match was heading, out of order, and the required one keeps its
    /// place: an NTE between ORC and OBR leaves them one order.
    #[test]
    fn a_segment_that_cannot_pass_goes_where_it_was_heading() {
        let oru = &mappings().messages["ORU_R01"].structure;
        let (m, names) = placed(oru, "MSH PID ORC NTE OBR OBX");
        assert_eq!(&names[2..], ["ORC@COMMON_ORDER", "NTE@ORDER_OBSERVATION!", "OBR@ORDER_OBSERVATION", "OBX@OBSERVATION"]);
        let s = &m.segments;
        assert_eq!(s[2].scope, s[4].scope, "ORC and OBR: one order");
        assert_eq!(m.scopes[s[3].scope].parent, Some(s[4].scope), "the NTE is in it");
        // Results sent between an ORC and the OBR after it, when another
        // order follows: kept, in that order.
        let (m, names) = placed(oru, "MSH PID OBR ORC OBX OBX OBR OBX");
        assert!(names.iter().all(|n| n != "-"), "{names:?}");
        assert_eq!(names[5], "OBX@OBSERVATION!");
        assert_eq!(m.scopes[m.segments[5].scope].parent, Some(m.segments[3].scope));
    }

    /// An optional group is not entered when the message does not send what
    /// it requires after its first segment: an OBX after an ORC is a result,
    /// not an order document, unless a TXA follows.
    #[test]
    fn an_optional_group_is_entered_only_when_its_required_segments_come() {
        let oru = &mappings().messages["ORU_R01"].structure;
        let (_, names) = placed(oru, "MSH PID ORC OBX OBR");
        assert_eq!(names[3], "OBX@OBSERVATION!");
        let (_, names) = placed(oru, "MSH PID ORC OBX TXA OBR OBX");
        assert_eq!(&names[3..], ["OBX@ORDER_DOCUMENT", "TXA@ORDER_DOCUMENT", "OBR@ORDER_OBSERVATION", "OBX@OBSERVATION"]);
    }

    /// A stray segment does not jump past a required one the message still
    /// has to send: PRT after PD1 in ADT_A09 (whose guide structure has no
    /// PRT there) would otherwise reach the OBSERVATION group and leave PV1
    /// without a place.
    #[test]
    fn a_stray_segment_does_not_skip_a_required_one_still_to_come() {
        let a09 = &mappings().messages["ADT_A09"].structure;
        let (_, nodes) = run(a09, "MSH EVN PID PD1 PRT PV1 PV2 OBX");
        assert_eq!(nodes, ["MSH", "EVN", "PID", "PD1", "-", "PV1", "PV2", "OBX"]);
        // Without PV1 to come, the OBSERVATION group is where it goes.
        let (_, nodes) = run(a09, "MSH EVN PID PD1 PRT");
        assert_eq!(nodes, ["MSH", "EVN", "PID", "PD1", "PRT"]);
        // ADT_A17: the first patient's PRT keeps both patients whole.
        let a17 = &mappings().messages["ADT_A17"].structure;
        let (m, nodes) = run(a17, "MSH EVN PID PD1 PRT PV1 OBX PID PV1 OBX");
        assert_eq!(nodes, ["MSH", "EVN", "PID", "PD1", "-", "PV1", "OBX", "PID", "PV1", "OBX"]);
        assert!(m.segments.iter().all(|s| !s.out_of_order));
        // A message missing a required segment still matches what follows.
        let adt = &mappings().messages["ADT_A01"].structure;
        let (_, nodes) = run(adt, "MSH PID PV1 OBX");
        assert_eq!(nodes, ["MSH", "PID", "PV1", "OBX"]);
    }
}
