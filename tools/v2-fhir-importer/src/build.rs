//! Putting the shipped set together: the maps the shipped messages reach,
//! BridgeLab's own tables, and the R4 facts the converter needs.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, Result};

use crate::compile::{Cat, Compiled, Note};
use crate::model::*;
use crate::overrides::{Applied, Overrides};
use crate::r4::R4;

/// The maps that ship, by kind.
#[derive(Debug, Default, Clone)]
pub struct Scope {
    pub messages: BTreeSet<String>,
    pub segments: BTreeSet<String>,
    pub datatypes: BTreeSet<String>,
    pub vocab: BTreeSet<String>,
}

impl Scope {
    pub fn contains(&self, kind: MapKind, name: &str) -> bool {
        match kind {
            MapKind::Message => self.messages.contains(name),
            MapKind::Segment => self.segments.contains(name),
            MapKind::Datatype => self.datatypes.contains(name),
            MapKind::Vocab => self.vocab.contains(name),
        }
    }
}

/// Every map the messages reach through shipped rows. A dropped row
/// reaches nothing: its maps ship only if a shipped row needs them too.
pub fn closure(compiled: &Compiled, messages: &[String]) -> Result<Scope> {
    let mut scope = Scope::default();
    for m in messages {
        if let Some(e) = compiled.failed_messages.get(m) {
            bail!("message map {m} cannot be compiled: {e}");
        }
        let Some(map) = compiled.messages.get(m) else { bail!("no message map {m}") };
        scope.messages.insert(m.clone());
        fn walk(nodes: &[Node], out: &mut BTreeSet<String>) {
            for n in nodes {
                match n {
                    Node::Segment(s) => out.extend(s.rows.iter().map(|r| r.map.clone())),
                    Node::Group(g) => walk(&g.items, out),
                }
            }
        }
        walk(&map.structure, &mut scope.segments);
    }
    let mut pending: Vec<String> = Vec::new();
    for s in &scope.segments {
        let map = &compiled.segments[s];
        for r in &map.rows {
            pending.extend(r.dt.iter().cloned());
            scope.vocab.extend(r.vocab.iter().cloned());
        }
    }
    while let Some(dt) = pending.pop() {
        if !scope.datatypes.insert(dt.clone()) {
            continue;
        }
        for r in &compiled.datatypes[&dt].rows {
            pending.extend(r.dt.iter().cloned());
            scope.vocab.extend(r.vocab.iter().cloned());
        }
    }
    Ok(scope)
}

/// Add the translations `[[vocab_add]]` asks for. One that the guide now
/// has fails the import: the override is no longer needed.
pub fn add_vocab(compiled: &mut Compiled, overrides: &Overrides) -> Result<Vec<Applied>> {
    let mut applied = Vec::new();
    for (file, add) in &overrides.vocab_adds {
        let Some(map) = compiled.vocab.get_mut(&add.map) else {
            bail!("{file}: no concept map {}", add.map);
        };
        let mut keys = Vec::new();
        for c in &add.codes {
            let key = format!("{}|{}", c.system, c.v2);
            if map.codes.contains_key(&key) {
                bail!("{file}: {} already translates {key}: the addition is no longer needed", add.map);
            }
            map.codes.insert(key.clone(), vec![Coding { c: c.code.clone(), s: Some(c.fhir_system.clone()), d: c.display.clone() }]);
            compiled.notes.push(Note {
                kind: MapKind::Vocab,
                map: add.map.clone(),
                line: 0,
                cat: Cat::VocabAdded,
                detail: format!("{key} → {}", c.code),
            });
            keys.push(format!("{key} → {}", c.code));
        }
        applied.push(Applied {
            file: file.clone(),
            action: "vocab_add",
            map: format!("vocab:{}", add.map),
            lines: Vec::new(),
            change: keys.join("; "),
            reason: add.reason.trim().to_string(),
            upstream: None,
        });
    }
    Ok(applied)
}

/// Types the element order is always needed for: what the converter
/// writes on its own, outside any map (the Bundle and its entries, the
/// references between resources, data-absent-reason extensions).
const ALWAYS_ORDERED: &[&str] =
    &["Bundle", "Bundle.entry", "Bundle.entry.request", "Reference", "Extension", "Coding", "CodeableConcept", "Meta"];

pub fn assemble(compiled: &Compiled, scope: &Scope, overrides: &Overrides, r4: &R4, source: Source) -> Result<MappingSet> {
    let pick = |all: &BTreeMap<String, RowMap>, names: &BTreeSet<String>| -> BTreeMap<String, RowMap> {
        names.iter().map(|n| (n.clone(), all[n].clone())).collect()
    };
    let messages: BTreeMap<String, MessageMap> = scope.messages.iter().map(|n| (n.clone(), compiled.messages[n].clone())).collect();
    let segments = pick(&compiled.segments, &scope.segments);
    let datatypes = pick(&compiled.datatypes, &scope.datatypes);
    let vocab: BTreeMap<String, ConceptMap> = scope.vocab.iter().map(|n| (n.clone(), compiled.vocab[n].clone())).collect();

    // An event converted with another map ships with that map, so an
    // import of other messages leaves it out; a map the guide does not
    // have is an error in the table, whatever ships.
    for (event, e) in &overrides.events {
        let Some(map) = compiled.messages.get(&e.map) else {
            bail!("event {event} is mapped to {}, which is no message map of the guide", e.map);
        };
        if let Err(why) = reordered(&map.structure, &e.moves) {
            bail!("event {event}: the moves of {}'s structure do not apply: {why}", e.map);
        }
    }
    let events: BTreeMap<String, EventMap> =
        overrides.events.iter().filter(|(_, e)| messages.contains_key(&e.map)).map(|(k, e)| (k.clone(), e.clone())).collect();

    // The types every shipped path goes through.
    let mut ordered: BTreeSet<String> = ALWAYS_ORDERED.iter().map(|s| s.to_string()).collect();
    let add_path = |p: &Path, ordered: &mut BTreeSet<String>| {
        for s in &p.steps {
            if r4.is_complex(&s.ty) {
                ordered.insert(s.ty.clone());
            }
            if let Some(r) = &s.reference {
                ordered.insert(r.t.clone());
            }
        }
    };
    for map in segments.values().chain(datatypes.values()) {
        if r4.is_complex(&map.host) {
            ordered.insert(map.host.clone());
        }
        for r in &map.rows {
            add_path(&r.t, &mut ordered);
        }
    }
    fn walk(nodes: &[Node], f: &mut dyn FnMut(&MessageRow)) {
        for n in nodes {
            match n {
                Node::Segment(s) => s.rows.iter().for_each(&mut *f),
                Node::Group(g) => walk(&g.items, f),
            }
        }
    }
    for m in messages.values() {
        walk(&m.structure, &mut |row: &MessageRow| {
            ordered.insert(row.res.t.clone());
            if let Some(v) = &row.via {
                add_path(v, &mut ordered);
            }
            for r in &row.refs {
                ordered.insert(r.res.t.clone());
                add_path(&r.path, &mut ordered);
                if let RefValue::Id(k) = &r.val {
                    ordered.insert(k.t.clone());
                }
            }
        });
    }
    let mut order = BTreeMap::new();
    let mut required = BTreeMap::new();
    for key in &ordered {
        let Some(list) = r4.order(key) else { bail!("no R4 element order for {key}") };
        order.insert(key.clone(), list);
        let req = r4.required(key);
        if !req.is_empty() {
            required.insert(key.clone(), req);
        }
    }

    Ok(MappingSet {
        format: FORMAT,
        source,
        messages,
        segments,
        datatypes,
        vocab,
        coding_systems: overrides.coding_systems.clone(),
        events,
        fhir: FhirInfo { version: "4.0.1".into(), order, required },
    })
}
