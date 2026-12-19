//! REPORT.md: what the import kept, changed and left out, with counts.
//!
//! Counts over the whole guide are given where they say something about
//! the guide (how its conditions parse); everything else is about the maps
//! that ship. The file is generated: the same input gives the same bytes,
//! so `--check` can compare it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::build::Scope;
use crate::compile::{Cat, Compiled, Note};
use crate::model::*;
use crate::overrides::Applied;

pub struct Input<'a> {
    pub compiled: &'a Compiled,
    pub scope: &'a Scope,
    pub set: &'a MappingSet,
    pub applied: &'a [Applied],
    pub json_bytes: usize,
    pub json_path: &'a str,
    pub r4_package: &'a str,
    /// Slot collisions in the shipped maps without the slot overrides.
    pub slots_resolved: &'a [crate::lint::SlotCollision],
    /// Choice-type conflicts without the choice overrides.
    pub choices_resolved: &'a [crate::lint::ChoiceConflict],
    /// Invariant findings without the invariant overrides.
    pub invariants_resolved: &'a [crate::lint::MissingCompanion],
    /// Single-value collisions without the single-value overrides.
    pub singles_resolved: &'a [crate::lint::SingleValueCollision],
    /// OBX value type mismatches without the value-type overrides.
    pub types_resolved: &'a [crate::lint::ValueTypeMismatch],
    /// Systems set without their value.
    pub orphan_systems: &'a [crate::lint::OrphanSystem],
    /// Systems copied from their code's source, without the system overrides.
    pub systems_resolved: &'a [crate::lint::SystemCopy],
    /// Elements created without a required child, without the required
    /// overrides.
    pub required_resolved: &'a [crate::lint::MissingRequired],
    /// Systems and versions read from the wrong coded component, without the
    /// component overrides.
    pub components_resolved: &'a [crate::lint::CodedComponent],
    /// Findings of the constant checks without the value overrides.
    pub values_resolved: &'a [crate::lint::ValueFinding],
    /// Resources made without a required link, without the link overrides.
    pub links_resolved: &'a [crate::lint::UnlinkedResource],
    /// Resources of a multi-resource data type map written by several
    /// components, without the instance overrides.
    pub instances_resolved: &'a [crate::lint::SharedInstance],
    /// Yes/no translations into non-boolean elements, without the
    /// vocab-target overrides.
    pub vocab_targets_resolved: &'a [crate::lint::VocabTarget],
    /// Translations into a required code outside its value set, without
    /// the vocab-system overrides.
    pub vocab_systems_resolved: &'a [crate::lint::VocabSystem],
    /// Constant codes written whatever their coded source holds, without
    /// the constant-code overrides.
    pub constant_codes_resolved: &'a [crate::lint::UnreadCode],
    /// Rows that apply a data type map and carry a constant.
    pub datatype_with_constant: &'a [String],
    /// Slot numbers two maps use on one resource instance.
    pub shared_slots: &'a [crate::lint::SharedSlot],
}

fn reason_label(r: DropReason) -> &'static str {
    match r {
        DropReason::ExtensionUndefined => "extension the guide does not define",
        DropReason::InvalidPath => "path not valid in FHIR R4",
        DropReason::TypeMismatch => "value does not fit the element's type",
        DropReason::ReferenceTarget => "reference to a resource type R4 does not allow there",
        DropReason::ConditionNotComputable => "condition not computable",
        DropReason::ImplementerInstruction => "instruction to the implementer",
        DropReason::AssignmentNotComputable => "assignment not computable",
        DropReason::UnresolvedMap => "names a map that does not exist",
        DropReason::TargetMismatch => "map written for another resource",
        DropReason::Malformed => "row cannot be read",
        DropReason::Override => "removed by an override",
    }
}

fn by_reason_count(notes: &[&Note], reason: DropReason) -> usize {
    notes.iter().filter(|n| n.cat == Cat::Dropped(reason)).count()
}

fn md(s: &str) -> String {
    let s = s.replace('\n', " ⏎ ").replace('|', "\\|");
    let s = s.trim();
    if s.chars().count() > 160 {
        let cut: String = s.chars().take(157).collect();
        format!("{cut}…")
    } else {
        s.to_string()
    }
}

fn code(s: &str) -> String {
    let s = md(s);
    if s.contains('`') {
        s
    } else {
        format!("`{s}`")
    }
}

pub fn render(input: &Input) -> String {
    let c = input.compiled;
    let scope = input.scope;
    let in_scope = |n: &Note| scope.contains(n.kind, &n.map);
    let notes_in = |cat: Cat| -> Vec<&Note> { c.notes.iter().filter(|n| n.cat == cat && in_scope(n)).collect() };
    let mut out = String::new();
    let w = &mut out;

    let src = &input.set.source;
    let _ = writeln!(w, "# HL7 v2-to-FHIR import report");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Generated by `tools/v2-fhir-importer`; do not edit by hand. Regenerate with \
         `scripts/refresh-v2-to-fhir-maps.sh` (the importer's `--check` fails while this file is stale)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "- Source: {} {} ({}), commit `{}`.", src.package, src.version, src.repository, src.commit);
    let _ = writeln!(w, "- Licence of the source: {}. Modified by {}.", src.license, src.modified_by);
    let _ = writeln!(w, "- Paths and types checked against {} (the FHIR R4 core the app embeds).", input.r4_package);
    let _ = writeln!(w, "- Shipped messages: {}.", scope.messages.iter().cloned().collect::<Vec<_>>().join(", "));
    let _ = writeln!(w, "- Output: `{}`, {} bytes ({} KB).", input.json_path, input.json_bytes, input.json_bytes.div_ceil(1024));
    let _ = writeln!(w);

    // ------------------------------------------------------------------
    let _ = writeln!(w, "## Summary");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Maps | In the guide | Shipped |");
    let _ = writeln!(w, "|---|---:|---:|");
    let read = |k: MapKind| {
        c.counts.keys().filter(|(kind, _)| *kind == k).count()
            + if k == MapKind::Message { c.failed_messages.len() } else { 0 }
    };
    let _ = writeln!(w, "| Message maps | {} | {} |", read(MapKind::Message), scope.messages.len());
    let _ = writeln!(w, "| Segment maps | {} | {} |", read(MapKind::Segment), scope.segments.len());
    let _ = writeln!(w, "| Data type maps | {} | {} |", read(MapKind::Datatype), scope.datatypes.len());
    let _ = writeln!(w, "| Concept maps | {} | {} |", read(MapKind::Vocab), scope.vocab.len());
    let _ = writeln!(w);

    // Rows of the shipped maps.
    #[derive(Default)]
    struct Tally {
        mapped: usize,
        plain: usize,
        cond: usize,
        cond_narr: usize,
        narr: usize,
        dropped: usize,
    }
    let mut tallies: BTreeMap<MapKind, Tally> = BTreeMap::new();
    let tally_rows = |kind: MapKind, rows: &mut dyn Iterator<Item = (bool, bool)>, dropped: usize, t: &mut BTreeMap<MapKind, Tally>| {
        let e = t.entry(kind).or_default();
        for (has_when, has_narr) in rows {
            e.mapped += 1;
            match (has_when, has_narr) {
                (false, false) => e.plain += 1,
                (true, false) => e.cond += 1,
                (true, true) => e.cond_narr += 1,
                (false, true) => e.narr += 1,
            }
        }
        e.mapped += dropped;
        e.dropped += dropped;
    };
    for m in input.set.segments.values() {
        tally_rows(MapKind::Segment, &mut m.rows.iter().map(|r| (r.when.is_some(), r.narr.is_some())), m.dropped.len(), &mut tallies);
    }
    for m in input.set.datatypes.values() {
        tally_rows(MapKind::Datatype, &mut m.rows.iter().map(|r| (r.when.is_some(), r.narr.is_some())), m.dropped.len(), &mut tallies);
    }
    for m in input.set.messages.values() {
        fn walk<'a>(nodes: &'a [Node], out: &mut Vec<(&'a MessageRow, usize)>, dropped: &mut usize) {
            for n in nodes {
                match n {
                    Node::Segment(s) => {
                        out.extend(s.rows.iter().map(|r| (r, 0)));
                        *dropped += s.dropped.len();
                    }
                    Node::Group(g) => walk(&g.items, out, dropped),
                }
            }
        }
        let mut rows = Vec::new();
        let mut dropped = 0;
        walk(&m.structure, &mut rows, &mut dropped);
        tally_rows(MapKind::Message, &mut rows.iter().map(|(r, _)| (r.when.is_some(), r.narr.is_some())), dropped, &mut tallies);
    }
    let get = |k: MapKind| tallies.get(&k);
    let _ = writeln!(w, "Rows of the shipped maps (a row maps one field or component, or one segment in a message map):");
    let _ = writeln!(w);
    let _ = writeln!(w, "| | Message | Segment | Data type | Total |");
    let _ = writeln!(w, "|---|---:|---:|---:|---:|");
    let line = |label: &str, f: &dyn Fn(&Tally) -> usize| {
        let vals: Vec<usize> = [MapKind::Message, MapKind::Segment, MapKind::Datatype]
            .iter()
            .map(|k| get(*k).map(f).unwrap_or(0))
            .collect();
        format!("| {label} | {} | {} | {} | {} |", vals[0], vals[1], vals[2], vals.iter().sum::<usize>())
    };
    let _ = writeln!(w, "{}", line("Mapped in the guide", &|t| t.mapped));
    let _ = writeln!(w, "{}", line("Shipped, unconditional", &|t| t.plain));
    let _ = writeln!(w, "{}", line("Shipped, computable condition", &|t| t.cond));
    let _ = writeln!(w, "{}", line("Shipped, computable and narrative condition", &|t| t.cond_narr));
    let _ = writeln!(w, "{}", line("Shipped, narrative condition only (applied only under a policy)", &|t| t.narr));
    let _ = writeln!(w, "{}", line("Not shipped", &|t| t.dropped));
    let _ = writeln!(w);

    // Dropped by reason.
    let dropped_notes: Vec<&Note> = c.notes.iter().filter(|n| matches!(n.cat, Cat::Dropped(_)) && in_scope(n)).collect();
    let mut by_reason: BTreeMap<DropReason, usize> = BTreeMap::new();
    for n in &dropped_notes {
        if let Cat::Dropped(r) = n.cat {
            *by_reason.entry(r).or_default() += 1;
        }
    }
    let refs_off = notes_in(Cat::ReferenceDropped).len();
    let refs_target = notes_in(Cat::ReferenceTargetDropped).len();
    let rows_target = by_reason_count(&dropped_notes, DropReason::ReferenceTarget);
    let _ = writeln!(w, "Rows not shipped, by reason (shipped maps; details below):");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Reason | Rows |");
    let _ = writeln!(w, "|---|---:|");
    for (r, n) in &by_reason {
        let _ = writeln!(w, "| {} | {n} |", reason_label(*r));
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Every Reference that names its target is checked against the `targetProfile` R4 gives the element \
         (`PractitionerRole.practitioner` is a `Reference(Practitioner)`): {rows_target} row(s) and {refs_target} \
         reference assignment(s) of the shipped maps point at a resource type R4 does not allow there and do not \
         ship. Reference assignments not shipped for other reasons: {refs_off}."
    );
    let _ = writeln!(w);

    // Conditions over the whole guide, every row that has one.
    let mut cond_texts: BTreeMap<u8, BTreeSet<&str>> = BTreeMap::new();
    let mut cond_uses: BTreeMap<u8, usize> = BTreeMap::new();
    for s in &c.conditions {
        let key = match &s.result {
            Ok(f) if f.is_empty() => 0,
            Ok(_) => 1,
            Err(_) => 2,
        };
        cond_texts.entry(key).or_default().insert(s.text.as_str());
        *cond_uses.entry(key).or_default() += 1;
    }
    let row = |k: u8| (cond_texts.get(&k).map_or(0, BTreeSet::len), cond_uses.get(&k).copied().unwrap_or(0));
    let (strict, tolerant, failed) = (row(0), row(1), row(2));
    let _ = writeln!(
        w,
        "Slots: rows of a map that name the same `[n]` instance fill one element, so two that give it \
         different constants (two extension `url`s, two Coding `system`s) or an Extension two values would \
         overwrite each other; the import fails on any such collision in the shipped maps. Without \
         `overrides/slots.toml`, the shipped maps have {} collision(s), listed below; with it, none. \
         Rows that apply a data type map and also carry a constant (one of the two is misplaced): {}.",
        input.slots_resolved.len(),
        input.datatype_with_constant.len()
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Computable conditions, whole guide: every row of a message, segment or data type map that has one, shipped or not, as read after the overrides."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "| | Distinct texts | Rows |");
    let _ = writeln!(w, "|---|---:|---:|");
    let _ = writeln!(w, "| Documented syntax | {} | {} |", strict.0, strict.1);
    let _ = writeln!(w, "| Read with liberties (listed below) | {} | {} |", tolerant.0, tolerant.1);
    let _ = writeln!(w, "| Not computable (the row does not ship) | {} | {} |", failed.0, failed.1);
    let _ = writeln!(w, "| Total | {} | {} |", strict.0 + tolerant.0 + failed.0, strict.1 + tolerant.1 + failed.1);
    let fhirpath = c.notes.iter().filter(|n| n.cat == Cat::FhirPathIgnored).count();
    let _ = writeln!(w);
    let _ = writeln!(w, "FHIRPath conditions are not used (they call a non-standard `element()` on a v2 model): {fhirpath} rows in the guide.");
    let _ = writeln!(w);

    // Normalisations in scope.
    let _ = writeln!(w, "Normalised while reading (shipped maps):");
    let _ = writeln!(w);
    let _ = writeln!(w, "| What | Rows |");
    let _ = writeln!(w, "|---|---:|");
    for (cat, label) in [
        (Cat::MapNameNormalised, "Map named in another spelling (case, spaces, `/`)"),
        (Cat::ConditionTolerant, "Condition read with liberties"),
        (Cat::PathFixed, "Path read with liberties"),
        (Cat::AssignmentFixed, "Assignment read with liberties"),
        (Cat::AssignmentInPath, "Constant written into the path, moved to the assignment"),
        (Cat::AssignmentVariable, "Implementer instruction resolved to a converter value"),
        (Cat::ReferenceFromDatatype, "Reference target taken from the data type map"),
        (Cat::DatatypeAttached, "Data type map applied at the element it is written for"),
        (Cat::MapForOtherSegment, "Message row applying another segment's map"),
        (Cat::IdentifierOtherType, "Data type row identifier naming another type"),
        (Cat::HostOverridden, "Map's FHIR type set by an override"),
        (Cat::UnindexedResource, "Resource named without an instance number, read as [1]"),
        (Cat::UnindexedOwnResource, "Row's own resource named without its instance number in its References"),
        (Cat::ReferenceFixed, "Reference assignment read with liberties"),
        (Cat::DeclaredType, "Declared FHIR type differs from R4 (R4 used)"),
        (Cat::HeaderVariant, "Header name read through an alias (per file)"),
    ] {
        let _ = writeln!(w, "| {label} | {} |", notes_in(cat).len());
    }
    let _ = writeln!(w);

    // Concept maps in scope.
    let shipped_codes: usize = input.set.vocab.values().map(|m| m.codes.len()).sum();
    let error_codes: usize = input.set.vocab.values().map(|m| m.errors.len()).sum();
    let _ = writeln!(w, "Concept maps (shipped):");
    let _ = writeln!(w);
    let _ = writeln!(w, "| | Rows |");
    let _ = writeln!(w, "|---|---:|");
    let _ = writeln!(w, "| v2 codes translated | {shipped_codes} |");
    let _ = writeln!(w, "| v2 codes marked NOT MAPPED ERROR | {error_codes} |");
    for (cat, label) in [
        (Cat::VocabFhirOnly, "FHIR-only rows (a target code list, not a mapping), left out"),
        (Cat::VocabNoTarget, "v2 codes with no FHIR code, left out"),
        (Cat::VocabSystemNotUri, "FHIR systems that are not a URI, left out (code kept)"),
        (Cat::VocabDisplayMoved, "Display taken from the unnamed column"),
        (Cat::VocabNoV2System, "v2 codes without their v2 coding system"),
        (Cat::VocabConditionIgnored, "Rows with a condition, left out"),
        (Cat::VocabAdded, "Translations added by an override"),
    ] {
        let _ = writeln!(w, "| {label} | {} |", notes_in(cat).len());
    }
    let _ = writeln!(w);

    // Narrative.
    let narrative_rows = notes_in(Cat::Narrative).len();
    let _ = writeln!(
        w,
        "Narrative conditions: {narrative_rows} shipped rows have only a condition in words. They ship with the text \
         and apply only under an explicit converter policy; until one exists they are reported as not converted."
    );
    let _ = writeln!(w);

    // ------------------------------------------------------------------
    let _ = writeln!(w, "## Overrides ({})", input.applied.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "Every correction BridgeLab makes to the guide, from `tools/v2-fhir-importer/overrides/`.");
    let _ = writeln!(w);
    let _ = writeln!(w, "| File | Action | Map | Lines | Change | Reason |");
    let _ = writeln!(w, "|---|---|---|---|---|---|");
    for a in input.applied {
        let lines = a.lines.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
        let mut reason = md(&a.reason);
        if let Some(u) = &a.upstream {
            reason.push_str(&format!(" (upstream: {})", md(u)));
        }
        let _ = writeln!(w, "| {} | {} | {} | {} | {} | {} |", a.file, a.action, code(&a.map), lines, md(&a.change), reason);
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "BridgeLab's own tables (not from the guide): {} HL7 coding system names (table 0396) to FHIR URIs, {} event fallback(s).",
        input.set.coding_systems.len(),
        input.set.events.len()
    );
    let _ = writeln!(w);
    for (event, e) in &input.set.events {
        let moves: Vec<String> = e.moves.iter().map(|m| format!("{} after {}", m.node, m.after)).collect();
        let order = if moves.is_empty() { String::new() } else { format!(", in its own segment order ({})", moves.join("; ")) };
        let _ = writeln!(w, "- `{event}` with `{}`{order}", e.map);
    }
    if !input.set.events.is_empty() {
        let _ = writeln!(w);
    }

    // ------------------------------------------------------------------
    let _ = writeln!(w, "## Details");
    let _ = writeln!(w);

    let _ = writeln!(w, "### Rows not shipped (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Row | Reason | Detail |");
    let _ = writeln!(w, "|---|---|---|");
    for n in &dropped_notes {
        if let Cat::Dropped(r) = n.cat {
            let _ = writeln!(w, "| {}:{} | {} | {} |", n.map, n.line, reason_label(r), code(&n.detail));
        }
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Slot collisions resolved by `overrides/slots.toml` (shipped maps)");
    let _ = writeln!(w);
    if input.slots_resolved.is_empty() {
        let _ = writeln!(w, "None.");
    } else {
        let _ = writeln!(w, "| Map | Element | Rows | Values |");
        let _ = writeln!(w, "|---|---|---|---|");
        for s in input.slots_resolved {
            let _ = writeln!(
                w,
                "| {} | {} | {}, {} | {} |",
                code(&s.map),
                code(&s.element),
                s.rows[0].rsplit(':').next().unwrap_or(""),
                s.rows[1].rsplit(':').next().unwrap_or(""),
                md(&format!("{} / {}", s.values[0], s.values[1]))
            );
        }
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Choice types kept apart by `overrides/choices.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "An instance holds one type of a choice element (`value[x]`, `effective[x]`…): two rows writing two \
         types on one instance must never both apply (a row without a condition applies when its source is \
         valued). Any pair that can fails the import. Without `overrides/choices.toml`: {} pair(s).",
        input.choices_resolved.len()
    );
    let _ = writeln!(w);
    if !input.choices_resolved.is_empty() {
        let _ = writeln!(w, "| Map | Element | Rows | Types |");
        let _ = writeln!(w, "|---|---|---|---|");
        for c in input.choices_resolved {
            let _ = writeln!(
                w,
                "| {} | {} | {}, {} | {} / {} |",
                code(&c.map),
                code(&c.element),
                c.rows[0].rsplit(':').next().unwrap_or(""),
                c.rows[1].rsplit(':').next().unwrap_or(""),
                c.types[0],
                c.types[1]
            );
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### R4 invariants enforced by construction");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "BridgeLab's validator checks cardinality, types and primitive formats, not FHIR invariants. The import \
         fails unless, wherever a row of the shipped maps writes the first element, a row writes the second \
         under the same conditions:"
    );
    let _ = writeln!(w);
    for (ty, first, second, invariant) in crate::lint::COMPANIONS {
        let _ = writeln!(w, "- `{ty}.{first}` needs `{ty}.{second}` ({invariant}).");
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "The importer's other checks are not invariants but rules the validator does not apply either: Reference \
         targets against `targetProfile`, one value per single-valued element and one type per choice element, a system that is \
         not a copy of its code, \
         an Extension's url wherever it has a value (with the type's cardinality), the lexical forms of uri, code and \
         SampledData.data constants, and the required value sets the converter checks at run time."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "Without `overrides/invariants.toml`: {} finding(s).", input.invariants_resolved.len());
    let _ = writeln!(w);
    for m in input.invariants_resolved {
        let _ = writeln!(w, "- `{}`: {} without {} ({})", m.row, m.element, m.requires, m.invariant.split(':').next().unwrap_or(""));
    }
    if !input.invariants_resolved.is_empty() {
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Single values kept apart by `overrides/single-values.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "An element that holds one value (a primitive that does not repeat, or a slot of one that does) must \
         not be written by two rows of a map with different values unless their conditions cannot both hold. \
         An instance number on an element that does not repeat names nothing (`value[1]` and `value[2]` are one \
         `Identifier.value`). Any such pair fails the import. Without `overrides/single-values.toml`: {} pair(s).",
        input.singles_resolved.len()
    );
    let _ = writeln!(w);
    if !input.singles_resolved.is_empty() {
        let _ = writeln!(w, "| Map | Element | Rows | Values |");
        let _ = writeln!(w, "|---|---|---|---|");
        for c in input.singles_resolved {
            let _ = writeln!(
                w,
                "| {} | {} | {}, {} | {} |",
                code(&c.map),
                code(&c.element),
                c.rows[0].rsplit(':').next().unwrap_or(""),
                c.rows[1].rsplit(':').next().unwrap_or(""),
                md(&format!("{} / {}", c.values[0], c.values[1]))
            );
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### OBX-5 data type maps by OBX-2, corrected by `overrides/value-types.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "OBX-2 gives OBX-5's data type: a row reading OBX-5 under a condition fixing OBX-2 applies that type's \
         data type map (`RP[Attachment]` for RP). Any other fails the import. Without `overrides/value-types.toml`: {}.",
        input.types_resolved.len()
    );
    let _ = writeln!(w);
    for m in input.types_resolved {
        let _ = writeln!(w, "- `{}`: OBX-2 {} with `{}`", m.row, m.obx2.join(" or "), m.map);
    }
    if !input.types_resolved.is_empty() {
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Yes/no translations corrected by `overrides/vocab-targets.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A concept map whose codes are `true` and `false` (YesNoIndicator) translates into a boolean element. \
         Anything else fails the import. Without `overrides/vocab-targets.toml`: {} finding(s).",
        input.vocab_targets_resolved.len()
    );
    let _ = writeln!(w);
    for m in input.vocab_targets_resolved {
        let _ = writeln!(w, "- `{}`: {} into a {}", m.row, m.vocab, m.ty);
    }
    if !input.vocab_targets_resolved.is_empty() {
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Translations kept in their value set by `overrides/vocab-systems.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A concept map translating into a `code` R4 binds as required gives codes of that value set's code system \
         only. Anything else fails the import. Without `overrides/vocab-systems.toml`: {} finding(s).",
        input.vocab_systems_resolved.len()
    );
    let _ = writeln!(w);
    for v in input.vocab_systems_resolved {
        let _ = writeln!(w, "- `{}`: {} `{}` → `{}` ({}), where the element takes codes of {}", v.row, v.vocab, v.key, v.code, v.system, v.expected);
    }
    if !input.vocab_systems_resolved.is_empty() {
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Constant codes tied to their source's value by `overrides/constant-codes.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A segment map row writing a constant code because a coded field is there names the values it is for: its \
         condition compares the field's value, or tests that the field is valued. Anything else fails the import. \
         Without `overrides/constant-codes.toml`: {} finding(s).",
        input.constant_codes_resolved.len()
    );
    let _ = writeln!(w);
    for u in input.constant_codes_resolved {
        let _ = writeln!(w, "- `{}`: `{}` whatever {} ({}) holds", u.row, u.code, u.field, u.v2_type);
    }
    if !input.constant_codes_resolved.is_empty() {
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Resource levels kept to their component by `overrides/instances.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A data type map making several resources from one value (PL's Location levels) makes each from one \
         component: a row of another component writes there only under a condition, or it would make the \
         resource alone. Anything else fails the import. Without `overrides/instances.toml`: {} finding(s).",
        input.instances_resolved.len()
    );
    let _ = writeln!(w);
    for s in input.instances_resolved {
        let comps: Vec<String> = s.components.iter().map(|c| format!("{}.{c}", s.map.split('[').next().unwrap_or(""))).collect();
        let _ = writeln!(w, "- `{}` [{}]: written unconditionally from {}", s.map, s.instance, comps.join(", "));
    }
    if !input.instances_resolved.is_empty() {
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Links completed by `overrides/links.toml` (shipped messages)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A resource a message row makes gets every link R4 requires in it ({}) from the row's segment map or \
         References; a row's References write its own instance, a resource of its own type named without a \
         number being that instance. Anything else fails the import. Without `overrides/links.toml`: {} finding(s).",
        crate::lint::LINKS.iter().map(|l| format!("`{l}`")).collect::<Vec<_>>().join(", "),
        input.links_resolved.len()
    );
    let _ = writeln!(w);
    if !input.links_resolved.is_empty() {
        let _ = writeln!(w, "| Row | Resource | Link |");
        let _ = writeln!(w, "|---|---|---|");
        for u in input.links_resolved {
            let _ = writeln!(w, "| {} | {} | `{}` |", u.row, u.resource, u.element);
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Systems set without their value (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A row setting a ContactPoint, Coding or Identifier `system` because a field is valued, where the rows \
         writing that field to the value never apply under the same condition: the value would be lost."
    );
    let _ = writeln!(w);
    if input.orphan_systems.is_empty() {
        let _ = writeln!(w, "None.");
    } else {
        let _ = writeln!(w, "| System row | Value | Source | Value rows |");
        let _ = writeln!(w, "|---|---|---:|---|");
        for o in input.orphan_systems {
            let _ = writeln!(w, "| {} | {} | {} | {} |", o.row, code(&o.element), o.source, o.value_rows.join(", "));
        }
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Required elements completed by `overrides/required.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "An element a row creates (one it writes into, or one it applies a data type map to: a SampledData, a \
         backbone element, an Extension) must get every child R4 requires in it (min 1) whenever it is created: \
         from a row of the same map on the same instance, a data type map applied to it that writes the child \
         whenever the value is sent, or a reference every message applying the map sets (a field v2 requires, \
         such as OBX-3, counts as sent). Anything else fails the import; where the \
         guide gives no source, the rows are dropped with their reason, which the converter shows for the value it \
         leaves unconverted. Without `overrides/required.toml`: {} finding(s).",
        input.required_resolved.len()
    );
    let _ = writeln!(w);
    if !input.required_resolved.is_empty() {
        let _ = writeln!(w, "| Row | Element | Type | Required child |");
        let _ = writeln!(w, "|---|---|---|---|");
        for m in input.required_resolved {
            let _ = writeln!(w, "| {} | {} | {} | {} |", m.row, code(&m.element), m.ty, code(&m.child));
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Coded components corrected by `overrides/components.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A `system` read from a CWE, CE, CNE or CF reads a component the v2 catalogue (`src-tauri/resources/hl7`, \
         the newest version defining the type) names a coding system (`Name of Coding System`, `Coding System \
         OID`…), and a Coding's `version` one it names a coding system version. Anything else fails the import. \
         Without `overrides/components.toml`: {} finding(s).",
        input.components_resolved.len()
    );
    let _ = writeln!(w);
    if !input.components_resolved.is_empty() {
        let _ = writeln!(w, "| Row | Element | Component read | Catalogue name |");
        let _ = writeln!(w, "|---|---|---|---|");
        for c in input.components_resolved {
            let _ = writeln!(w, "| {} | {} | {} | {} |", c.row, code(&c.element), c.component, c.name);
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Systems given by `overrides/systems.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "A Coding, Identifier or Quantity `system` is a namespace: a constant, or a value a concept map or data \
         type map gives. A row writing it from the field or component that a row writes, on the same instance, \
         to the `code` or `value` fails the import. Without `overrides/systems.toml`: {} finding(s).",
        input.systems_resolved.len()
    );
    let _ = writeln!(w);
    if !input.systems_resolved.is_empty() {
        let _ = writeln!(w, "| System row | System | Source | Also written to | By |");
        let _ = writeln!(w, "|---|---|---|---|---|");
        for c in input.systems_resolved {
            let _ = writeln!(w, "| {} | {} | {} | {} | {} |", c.row, code(&c.element), c.source, code(&c.sibling_element), c.sibling);
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Constants corrected by `overrides/values.toml` (shipped maps)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Checks on every constant of the shipped data (rows, reference assignments, concept maps and \
         BridgeLab's coding system table); any finding fails the import. Without `overrides/values.toml`:"
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "| Check | Findings |");
    let _ = writeln!(w, "|---|---:|");
    for check in crate::lint::ValueCheck::ALL {
        let n = input.values_resolved.iter().filter(|f| f.check == check).count();
        let _ = writeln!(w, "| ({}) {} | {n} |", crate::check_letter(check), check.label());
    }
    let _ = writeln!(w);
    if !input.values_resolved.is_empty() {
        let _ = writeln!(w, "| Check | Where | Finding |");
        let _ = writeln!(w, "|---|---|---|");
        for f in input.values_resolved {
            let _ = writeln!(w, "| ({}) | {} | {} |", crate::check_letter(f.check), md(&f.origin), code(&f.detail));
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Rows added by overrides");
    let _ = writeln!(w);
    let added: Vec<&Applied> = input.applied.iter().filter(|a| a.action == "add_row").collect();
    if added.is_empty() {
        let _ = writeln!(w, "None.");
    } else {
        let _ = writeln!(w, "Rows the guide lacks, compiled and checked like its own; their origin is the line they follow, `+n`.");
        let _ = writeln!(w);
        let _ = writeln!(w, "| Map | After line | Row | Reason |");
        let _ = writeln!(w, "|---|---:|---|---|");
        for a in added {
            let line = a.lines.first().map(u64::to_string).unwrap_or_default();
            let _ = writeln!(w, "| {} | {line} | {} | {} |", code(&a.map), md(&a.change), md(&a.reason));
        }
    }
    let _ = writeln!(w);

    let checked: Vec<&Row> = input.set.segments.values().chain(input.set.datatypes.values()).flat_map(|m| &m.rows).filter(|r| r.bind.is_some()).collect();
    let _ = writeln!(w, "### Codes checked at run time ({})", checked.len());
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Rows that copy the message's value, through no concept map, into a `code` R4 binds as required. The \
         importer cannot keep the value inside the value set, so each row carries it (`bind`) and the converter \
         checks the value when it converts, leaving out one outside the value set with a note. A condition on the \
         row may narrow what it copies, but without the value set's codes at import time it is not taken as proof."
    );
    let _ = writeln!(w);
    if !checked.is_empty() {
        let _ = writeln!(w, "| Row | Element | Value set |");
        let _ = writeln!(w, "|---|---|---|");
        for r in checked {
            let element = r.t.steps.iter().map(|s| s.e.as_str()).collect::<Vec<_>>().join(".");
            let _ = writeln!(w, "| {} | {} | {} |", r.o, code(&element), code(r.bind.as_deref().unwrap_or("")));
        }
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Rows applying a data type map with a constant (shipped maps)");
    let _ = writeln!(w);
    if input.datatype_with_constant.is_empty() {
        let _ = writeln!(w, "None.");
    } else {
        for o in input.datatype_with_constant {
            let _ = writeln!(w, "- `{o}`");
        }
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Slot numbers shared by two maps on one resource (shipped messages)");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "The guide scopes `[n]` to its spreadsheet: the same number in two segment maps applied to one \
         resource names two instances, which the converter keeps apart. Listed for that reason, not as errors; \
         pairs of maps the message applies under conditions that cannot both hold are left out."
    );
    let _ = writeln!(w);
    if input.shared_slots.is_empty() {
        let _ = writeln!(w, "None.");
    } else {
        let _ = writeln!(w, "| Resource | Element | Maps | Messages |");
        let _ = writeln!(w, "|---|---|---|---|");
        for s in input.shared_slots {
            let _ = writeln!(
                w,
                "| {} | {} | {}, {} | {} |",
                s.resource,
                code(&s.element),
                code(&s.maps[0]),
                code(&s.maps[1]),
                s.messages.join(", ")
            );
        }
    }
    let _ = writeln!(w);

    let refs_dropped: Vec<&Note> =
        c.notes.iter().filter(|n| matches!(n.cat, Cat::ReferenceDropped | Cat::ReferenceTargetDropped) && in_scope(n)).collect();
    let _ = writeln!(w, "### Reference assignments not shipped (shipped messages)");
    let _ = writeln!(w);
    if refs_dropped.is_empty() {
        let _ = writeln!(w, "None.");
    } else {
        let _ = writeln!(w, "| Row | Assignment and reason |");
        let _ = writeln!(w, "|---|---|");
        for n in refs_dropped {
            let _ = writeln!(w, "| {}:{} | {} |", n.map, n.line, code(&n.detail));
        }
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Conditions read with liberties (whole guide)");
    let _ = writeln!(w);
    let mut tolerant_texts: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for s in &c.conditions {
        if let Ok(fixes) = &s.result {
            if !fixes.is_empty() {
                let e = tolerant_texts.entry(s.text.clone()).or_insert((fixes.join(", "), 0));
                e.1 += 1;
            }
        }
    }
    let _ = writeln!(w, "| Condition | Liberties | Rows |");
    let _ = writeln!(w, "|---|---|---:|");
    for (text, (fixes, n)) in &tolerant_texts {
        let _ = writeln!(w, "| {} | {} | {n} |", code(text), md(fixes));
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Conditions not computable (whole guide)");
    let _ = writeln!(w);
    let mut failed_texts: BTreeMap<String, usize> = BTreeMap::new();
    for s in &c.conditions {
        if let Err(e) = &s.result {
            *failed_texts.entry(format!("{}: {e}", s.text)).or_default() += 1;
        }
    }
    let _ = writeln!(w, "| Condition and why | Rows |");
    let _ = writeln!(w, "|---|---:|");
    for (text, n) in &failed_texts {
        let _ = writeln!(w, "| {} | {n} |", code(text));
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "### Map names normalised (shipped maps)");
    let _ = writeln!(w);
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    for n in notes_in(Cat::MapNameNormalised) {
        *names.entry(n.detail.clone()).or_default() += 1;
    }
    let _ = writeln!(w, "| Written → file | Rows |");
    let _ = writeln!(w, "|---|---:|");
    for (d, n) in &names {
        let _ = writeln!(w, "| {} | {n} |", code(d));
    }
    let _ = writeln!(w);

    for (cat, title) in [
        (Cat::PathFixed, "Paths read with liberties (shipped maps)"),
        (Cat::AssignmentFixed, "Assignments read with liberties (shipped maps)"),
        (Cat::AssignmentInPath, "Constants written into the path (shipped maps)"),
        (Cat::DatatypeAttached, "Data type maps applied at the element they are written for (shipped maps)"),
        (Cat::MapForOtherSegment, "Message rows applying another segment's map (shipped messages)"),
        (Cat::ReferenceFixed, "Reference assignments read with liberties (shipped messages)"),
        (Cat::DeclaredType, "Declared types that differ from R4 (shipped maps)"),
        (Cat::Narrative, "Rows with a narrative condition only (shipped maps)"),
        (Cat::NarrativeAndComputable, "Rows with a computable and a narrative condition (shipped maps)"),
        (Cat::VocabSystemNotUri, "Concept map systems that are not a URI (shipped maps)"),
        (Cat::HeaderVariant, "Header variants (whole guide)"),
    ] {
        let list: Vec<&Note> = if cat == Cat::HeaderVariant {
            c.notes.iter().filter(|n| n.cat == cat).collect()
        } else {
            notes_in(cat)
        };
        let _ = writeln!(w, "### {title}");
        let _ = writeln!(w);
        if list.is_empty() {
            let _ = writeln!(w, "None.");
            let _ = writeln!(w);
            continue;
        }
        let _ = writeln!(w, "| Row | Detail |");
        let _ = writeln!(w, "|---|---|");
        for n in list {
            let at = if n.line > 0 { format!("{}:{}", n.map, n.line) } else { n.map.clone() };
            let _ = writeln!(w, "| {at} | {} |", code(&n.detail));
        }
        let _ = writeln!(w);
    }

    let _ = writeln!(w, "### Maps that did not compile (whole guide)");
    let _ = writeln!(w);
    if c.failed_messages.is_empty() {
        let _ = writeln!(w, "None.");
    } else {
        for (m, e) in &c.failed_messages {
            let _ = writeln!(w, "- `{m}`: {}", md(e));
        }
    }
    out
}
