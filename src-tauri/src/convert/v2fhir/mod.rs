//! HL7 v2 to FHIR R4, following the HL7 v2-to-FHIR implementation guide.
//!
//! The guide's mappings are compiled ahead of time by
//! `tools/v2-fhir-importer` into `resources/v2-to-fhir/`; [`data`] loads
//! them, [`model`] describes them. [`convert`] turns one message into a
//! FHIR R4 Bundle:
//!
//! 1. the message's map is found from its type (MSH-9): the structure the
//!    guide has for the event, MSH-9.3, HL7 table 0354, or BridgeLab's
//!    fallbacks (A03 with ADT_A01's map, reported);
//! 2. its segments are matched to the map's structure (`structure`);
//! 3. each segment's rows fill the resources they name (`engine`);
//! 4. resources missing what R4 requires are completed or dropped, links
//!    to dropped ones removed, identical entities merged (`post`);
//! 5. the Bundle is written with deterministic ids and `urn:uuid:` full
//!    URLs, every element in R4's order (`tree`);
//! 6. the report lists the notes and every valued element of the message
//!    the Bundle does not hold, with why ([`report`]).

mod cond;
pub mod data;
mod engine;
/// Consistency checks of the data; the importer runs them before shipping,
/// the data tests on what shipped.
#[cfg(test)]
pub(crate) mod lint;
pub mod model;
pub mod options;
mod policy;
mod post;
mod primitives;
pub mod report;
mod structure;
mod tree;
mod view;
mod vocab;

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use sha2::{Digest, Sha256};

pub use data::{mappings, notice};
pub use options::{BundleType, ConvertOptions, Dg1Context, IdMode, TimeZone};
pub use report::{Location, NotConverted, Note, Position, Reason, Severity, Stats};

use crate::parser::hl7::lexer::Hl7Lexer;
use crate::parser::hl7::message::Hl7Message;
use crate::parser::hl7::message_list;
use engine::Engine;
use primitives::{parse_dtm, Zones};
use tree::{JsonContext, Node, PValue, Target};
use view::View;

/// A converted message.
#[derive(Debug, Clone, Serialize)]
pub struct ConversionResult {
    /// The Bundle, pretty-printed JSON.
    pub bundle_json: String,
    /// The message type as sent (`ADT^A04`).
    pub message_type: String,
    /// The guide's map used (`ADT_A01`).
    pub map: String,
    /// MSH-12.
    pub version: String,
    pub notes: Vec<Note>,
    pub not_converted: Vec<NotConverted>,
    pub stats: Stats,
}

/// Why a text cannot be converted at all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ConvertError {
    /// The text is not an HL7 v2 message.
    NotHl7 { message: String },
    /// The text holds fewer messages than the index asked for (`count`,
    /// as the message list counts them).
    NoSuchMessage { index: usize, count: usize },
    /// The guide (as shipped) has no map for the message.
    Unsupported { message_type: String, structure: String, supported: Vec<String> },
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConvertError::NotHl7 { message } => write!(f, "not an HL7 v2 message: {message}"),
            ConvertError::NoSuchMessage { index, count } => write!(f, "message {} asked for, the text holds {count}", index + 1),
            ConvertError::Unsupported { message_type, structure, supported } => write!(
                f,
                "no HL7 v2-to-FHIR map for {message_type}{}; supported: {}",
                if structure.is_empty() { String::new() } else { format!(" ({structure})") },
                supported.join(", ")
            ),
        }
    }
}

impl std::error::Error for ConvertError {}

/// A message structure the shipped data converts, and the events that use
/// it: what the app and `convert --list` show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SupportedMessage {
    /// `ADT_A01`.
    pub structure: String,
    /// `ADT^A01`, `ADT^A04`… (HL7 table 0354, and BridgeLab's fallbacks).
    pub events: Vec<String>,
}

pub fn supported() -> Vec<SupportedMessage> {
    let set = mappings();
    let table = crate::parser::hl7::value_tables::get_table("0354", None);
    set.messages
        .keys()
        .map(|structure| {
            let code = structure.split('_').next().unwrap_or("");
            let mut events: Vec<String> = table
                .as_ref()
                .and_then(|t| t.values.iter().find(|v| v.code == *structure))
                .map(|v| v.description.split(',').map(|e| format!("{code}^{}", e.trim())).collect())
                .unwrap_or_else(|| vec![structure.replacen('_', "^", 1)]);
            for (event, e) in &set.events {
                if e.map == *structure {
                    events.push(event.clone());
                }
            }
            // An event the guide has a map of its own for converts with that
            // map, whatever table 0354 groups it with (A11 has ADT_A11, not
            // ADT_A09's).
            events.retain(|e| {
                let own = e.replacen('^', "_", 1);
                own == *structure || !set.messages.contains_key(&own)
            });
            events.sort();
            events.dedup();
            SupportedMessage { structure: structure.clone(), events }
        })
        .collect()
}

/// The message map for a message type, the type as sent, and the note when
/// the map is a fallback.
fn resolve_map(msg: &Hl7Message, view: &View) -> Result<(String, String, Option<String>), ConvertError> {
    let set = mappings();
    // Header fields are read at their first repetition holding a value: a
    // leading empty or `""` repetition says nothing.
    let part = |n: u32| view.field(0, 9).and_then(|f| f.first_valued()).map(|v| view.text_of(v.part(n).first_raw()).0.trim().to_string()).unwrap_or_default();
    let code = part(1);
    let mut event = part(2);
    let structure = part(3);
    if event.is_empty() {
        // v2.1 and v2.2 have no MSH-9.2: the event is EVN-1.
        if let Some(evn) = msg.segments.iter().position(|s| s.segment_type == "EVN") {
            event = view.field(evn, 1).and_then(|f| f.first_valued()).map(|v| v.first_raw().trim().to_string()).unwrap_or_default();
        }
    }
    let message_type = format!("{code}^{event}");
    let exact = format!("{code}_{event}");
    if set.messages.contains_key(&exact) {
        return Ok((exact, message_type, None));
    }
    if set.messages.contains_key(&structure) {
        return Ok((structure, message_type, None));
    }
    if let Some(table) = crate::parser::hl7::value_tables::get_table("0354", None) {
        let by_table = table
            .values
            .iter()
            .find(|v| v.code.starts_with(&format!("{code}_")) && v.description.split(',').any(|e| e.trim() == event))
            .map(|v| v.code.clone());
        if let Some(s) = by_table.filter(|s| set.messages.contains_key(s)) {
            return Ok((s, message_type, None));
        }
    }
    if let Some(e) = set.events.get(&message_type) {
        return Ok((e.map.clone(), message_type, Some(e.note.clone())));
    }
    Err(ConvertError::Unsupported { message_type, structure, supported: supported().into_iter().flat_map(|s| s.events).collect() })
}

/// Convert message `options.message_index` of `text` (HL7 v2 ER7, already
/// decoded to text) into a FHIR R4 Bundle.
///
/// The messages of the text are the ones the app's message list shows, in
/// the same order (see [`message_list`]): a message runs from its MSH to
/// its last segment, so batch envelopes (FHS, BHS, BTS, FTS), log text and
/// MLLP frame bytes around it are no part of it, and an MSH whose header
/// the parser refuses is a message of its own, which cannot be converted.
pub fn convert(text: &str, options: &ConvertOptions) -> Result<ConversionResult, ConvertError> {
    let raw = text.as_bytes();
    let found = message_list::boundaries(raw);
    let count = found.entries.len();
    if count == 0 {
        return Err(ConvertError::NotHl7 { message: "the text holds no MSH segment".into() });
    }
    let Some(entry) = found.entries.get(options.message_index) else {
        return Err(ConvertError::NoSuchMessage { index: options.message_index, count });
    };
    let msg = Hl7Lexer::new().parse(message_bytes(raw, entry).to_vec()).map_err(|message| ConvertError::NotHl7 { message })?;
    if msg.segments.first().is_none_or(|s| s.segment_type != "MSH") {
        return Err(ConvertError::NotHl7 { message: "the message does not start with MSH".into() });
    }
    convert_message(&msg, options)
}

/// The messages of `text`, each as [`convert`] reads it for its index:
/// from its MSH to its last segment and the line ending that closes it.
/// Converting `messages(text)[i]` alone gives the same Bundle as
/// converting `text` with `message_index` `i`, the original message
/// (`embed_source`) included. The messages are the ones the app's message
/// list shows, in the same order; an empty list means the text holds no
/// MSH segment.
pub fn messages(text: &str) -> Vec<&str> {
    let raw = text.as_bytes();
    message_list::boundaries(raw)
        .entries
        .iter()
        .map(|e| {
            let bytes = message_bytes(raw, e);
            // Boundaries fall on segment starts and line endings, which are
            // ASCII: the slice is whole characters.
            std::str::from_utf8(bytes).unwrap_or_default()
        })
        .collect()
}

/// A message's bytes as sent: from its MSH to its last segment and the
/// line ending that closes it (HL7 ends every segment, the last too, with
/// one), so that a message gets the same ids alone or in a batch.
fn message_bytes<'t>(raw: &'t [u8], entry: &message_list::Entry) -> &'t [u8] {
    let rest = &raw[entry.end as usize..];
    let ending = if rest.starts_with(b"\r\n") {
        2
    } else {
        usize::from(matches!(rest.first(), Some(b'\r' | b'\n')))
    };
    &raw[entry.start as usize..entry.end as usize + ending]
}

fn convert_message(msg: &Hl7Message, options: &ConvertOptions) -> Result<ConversionResult, ConvertError> {
    let set = mappings();
    let view = View::new(msg);
    let (map, message_type, fallback) = resolve_map(msg, &view)?;
    // An event converted with another's map, in its own segment order.
    let structure = match fallback.as_ref().and_then(|_| data::event_structure(&message_type)) {
        Some(own) => own,
        None => set.messages[&map].structure.as_slice(),
    };
    let types: Vec<&str> = msg.segments.iter().map(|s| s.segment_type.as_str()).collect();
    let matched = structure::match_segments(structure, &types);
    // MSH-7's own offset is the message's time zone.
    let msh7 = view.field(0, 7).and_then(|f| f.first_valued());
    // Without a value, the note about it points at the field.
    let msh7_at = msh7.map_or(Position::field(0, 7, 0), |v| v.position);
    let msh7 = msh7.map(|v| v.first_raw().to_string()).unwrap_or_default();
    let zones = Zones { message: parse_dtm(&msh7).ok().and_then(|d| d.offset), fallback: options.timezone.clone(), assumed: Default::default() };
    let now = options.now.clone().unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());
    let mut eng = Engine::new(set, options, view, matched, zones, now);

    if let Some(note) = fallback {
        eng.note("map_fallback", Severity::Info, vec![("map", map.clone()), ("message_type", message_type.clone())], note, Some(Position::segment(0)));
    }
    let (version, version_at) = declared_version(&eng.view);
    let numeric = |v: &str| -> Option<(u32, u32)> {
        let mut parts = v.split('.');
        Some((parts.next()?.parse().ok()?, parts.next().unwrap_or("0").parse().ok()?))
    };
    if numeric(&version).is_none_or(|v| !((2, 3)..=(2, 9)).contains(&v)) {
        let declared = if version.is_empty() { "the message declares no version (MSH-12)".to_string() } else { format!("this message is v{version}") };
        eng.note(
            "version_outside_range",
            Severity::Info,
            vec![("version", version.clone())],
            format!("The guide maps v2.9 and is meant for versions from 2.3; {declared}, read by field position"),
            Some(version_at),
        );
    }
    charset_note(&mut eng);
    let groups = structure::groups_of(structure);
    for i in 0..eng.matched.segments.len() {
        let seg = eng.matched.segments[i];
        let t = eng.view.segment_type(i).to_string();
        match seg.node {
            None => {
                // A segment the structure has, sent where none of its places
                // is clearly its own (a PD1 before the PID of an ORU).
                let why = if structure::has_segment(structure, &t) {
                    format!("{t} is out of the segment order of the guide's {map} structure, and none of its places there is clearly its own")
                } else {
                    format!("{t} has no place in the structure of the guide's {map} map")
                };
                eng.reasons.insert(Position::segment(i as u32), (Reason::SegmentNotInMap, why.into()));
            }
            Some(node) if seg.out_of_order => {
                let place = place_name(groups.get(&(node as *const _)).map(Vec::as_slice).unwrap_or_default());
                eng.note(
                    "segment_out_of_order",
                    Severity::Info,
                    vec![("segment", t.clone()), ("map", map.clone())],
                    format!("{t} is out of the segment order of the guide's {map} structure; it was converted at its place there ({place})"),
                    Some(Position::segment(i as u32)),
                );
            }
            Some(_) => {}
        }
    }

    eng.fill();
    eng.link();
    eng.survive();
    let merged = eng.merge();
    let dangling = eng.dangling();
    debug_assert!(dangling.is_empty(), "unresolved references: {dangling:?}");
    let incomplete = eng.incomplete();
    debug_assert!(incomplete.is_empty(), "required elements missing: {incomplete:?}");
    if eng.zones.assumed.get() {
        let zone = match options.timezone {
            TimeZone::Local => "the computer's local time zone".to_string(),
            TimeZone::Offset(m) => format!("UTC{}{:02}:{:02}", if m < 0 { '-' } else { '+' }, m.abs() / 60, m.abs() % 60),
        };
        eng.note(
            "timezone_assumed",
            Severity::Info,
            vec![("zone", zone.clone())],
            format!("Times without a time zone (MSH-7 has none either) were read in {zone}"),
            Some(msh7_at),
        );
    }

    let not_converted = unconverted(&eng, msg, &groups);
    let mut stats = Stats { segments: msg.segments.len(), deduplicated: merged, ..Default::default() };
    for r in eng.resources.iter().filter(|r| r.alive && !r.bundle) {
        *stats.resources.entry(r.node.ty.to_string()).or_insert(0) += 1;
        stats.entries += 1;
    }
    // Last: the Bundle takes the resources over.
    let bundle_json = write_bundle(&mut eng, msg, options);
    let mut notes = std::mem::take(&mut eng.notes);
    notes.sort_by_key(|n| (n.location.as_ref().map(|l| l.position), n.code));
    Ok(ConversionResult { bundle_json, message_type, map, version, notes, not_converted, stats })
}

/// The message's bytes with every line ending a CR: the same message
/// typed with LF or CR LF gets the same ids.
fn normalized(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'\r' if raw.get(i + 1) == Some(&b'\n') => {
                out.push(b'\r');
                i += 1;
            }
            b'\n' => out.push(b'\r'),
            b => out.push(b),
        }
        i += 1;
    }
    out
}

fn uuid_from(digest: &[u8]) -> String {
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid().to_string()
}

/// The resource ids: derived from the message and each resource's type
/// and rank (a UUID version 8), or random.
fn ids(eng: &Engine, raw: &[u8], mode: IdMode) -> (String, Vec<String>) {
    let mut text = normalized(raw);
    // The last segment ends with a CR whether or not the text has one: a
    // message cut from a batch or a list without it gets the same ids.
    if text.last() != Some(&b'\r') {
        text.push(b'\r');
    }
    let base = Sha256::new().chain_update(&text).chain_update([0u8]);
    let id = |key: String| match mode {
        IdMode::Random => uuid::Uuid::new_v4().to_string(),
        IdMode::Deterministic => uuid_from(&base.clone().chain_update(key).finalize()),
    };
    let bundle = id("Bundle".into());
    (bundle, eng.resources.iter().map(|r| id(format!("{}/{}", r.node.ty, r.ordinal))).collect())
}

struct BundleCx<'a, 'e> {
    eng: &'a Engine<'e, 'e>,
    ids: &'a [String],
    entry: Vec<String>,
    request: Vec<String>,
    /// Element positions by type, built as types are met.
    positions: std::cell::RefCell<std::collections::HashMap<String, std::rc::Rc<std::collections::HashMap<String, usize>>>>,
}

impl JsonContext for BundleCx<'_, '_> {
    fn order(&self, ty: &str) -> Option<&[String]> {
        match ty {
            "Bundle.entry" => Some(&self.entry),
            "Bundle.entry.request" => Some(&self.request),
            _ => self.eng.set.fhir.order.get(ty).map(Vec::as_slice),
        }
    }

    fn position(&self, ty: &str, name: &str) -> Option<usize> {
        let cached = self.positions.borrow().get(ty).cloned();
        let index = match cached {
            Some(i) => i,
            None => {
                let i: std::rc::Rc<std::collections::HashMap<String, usize>> =
                    std::rc::Rc::new(self.order(ty).unwrap_or_default().iter().enumerate().map(|(k, n)| (n.clone(), k)).collect());
                self.positions.borrow_mut().insert(ty.to_string(), i.clone());
                i
            }
        };
        index.get(name).copied()
    }

    fn reference(&self, t: Target) -> Option<String> {
        match t {
            Target::Res(i) => self.eng.landing(i).map(|l| format!("urn:uuid:{}", self.ids[l])),
            Target::Bundle => None,
        }
    }
}

fn set_value(n: &mut Node, name: &str, ty: &str, v: PValue) {
    if let Some(f) = n.field_mut(name) {
        f.items.clear();
    }
    let (fi, ii) = n.child(name, None, false, ty, None).expect("not a choice");
    n.fields[fi].items[ii].node.value = Some(v);
}

/// Write the Bundle; the resources move into it (a large message makes
/// thousands, not worth copying).
fn write_bundle(eng: &mut Engine, msg: &Hl7Message, options: &ConvertOptions) -> String {
    let (bundle_id, ids) = ids(eng, &msg.raw, options.ids);
    let mut bundle = eng.resources.iter().find(|r| r.bundle).map(|r| r.node.clone()).unwrap_or_else(|| {
        let mut n = Node::new("Bundle");
        n.resource = true;
        n
    });
    set_value(&mut bundle, "id", "id", PValue::Str(bundle_id));
    set_value(&mut bundle, "type", "code", PValue::Str(options.bundle_type.code().into()));
    // MessageHeader first in a message; then the order they were made in.
    let mut order: Vec<usize> = (0..eng.resources.len()).filter(|&i| eng.resources[i].alive && !eng.resources[i].bundle).collect();
    if options.bundle_type == BundleType::Message {
        order.sort_by_key(|&i| &*eng.resources[i].node.ty != "MessageHeader");
    }
    for i in order {
        let ty = eng.resources[i].node.ty.clone();
        let mut res = std::mem::replace(&mut eng.resources[i].node, Node::new(&ty));
        set_value(&mut res, "id", "id", PValue::Str(ids[i].clone()));
        let (fi, ii) = bundle.child("entry", None, true, "Bundle.entry", None).expect("not a choice");
        let entry = &mut bundle.fields[fi].items[ii].node;
        set_value(entry, "fullUrl", "uri", PValue::Str(format!("urn:uuid:{}", ids[i])));
        let (rf, ri) = entry.child("resource", None, false, "Resource", None).expect("not a choice");
        entry.fields[rf].items[ri].node = res;
        if options.bundle_type == BundleType::Transaction {
            let (qf, qi) = entry.child("request", None, false, "Bundle.entry.request", None).expect("not a choice");
            let req = &mut entry.fields[qf].items[qi].node;
            set_value(req, "method", "code", PValue::Str("POST".into()));
            set_value(req, "url", "uri", PValue::Str(eng.resources[i].node.ty.to_string()));
        }
    }
    let strings = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let cx = BundleCx {
        eng,
        ids: &ids,
        entry: strings(&["id", "extension", "modifierExtension", "link", "fullUrl", "resource", "search", "request", "response"]),
        request: strings(&["id", "extension", "modifierExtension", "method", "url", "ifNoneMatch", "ifModifiedSince", "ifMatch", "ifNoneExist"]),
        positions: Default::default(),
    };
    let mut json = tree::to_json(&bundle, &cx);
    json.push('\n');
    json
}

/// Where a place of a structure is, for the report: `in the OBSERVATION
/// group`, or at the top level.
fn place_name(groups: &[&str]) -> String {
    match groups.last() {
        Some(g) => format!("in the {g} group"),
        None => "at the message's top level".into(),
    }
}

/// A note when MSH-18 names a character set the converter cannot decode
/// `\X..\` escapes in: they are then read as UTF-8 (or Windows-1252).
/// The text itself is decoded before it is converted (the app does it when
/// it opens a file, the CLI when it reads one), so the rest of the message
/// is not affected.
fn charset_note(eng: &mut Engine) {
    let Some((n, v)) = eng.view.field(0, 18).and_then(|f| f.nth_valued(1)) else { return };
    let name = eng.view.text_of(v.first_raw()).0.trim().to_string();
    if name.is_empty() || crate::parser::hl7::charset::encoding_for_hl7(&name).is_some() {
        return;
    }
    eng.note(
        "charset_unknown",
        Severity::Warning,
        vec![("charset", name.clone())],
        format!("MSH-18 names the character set '{name}', which the converter cannot decode: \\X..\\ escapes in the message are read as UTF-8 (or Windows-1252)"),
        Some(Position::field(0, 18, n as u16)),
    );
}

/// MSH-12.1, the version the message declares, and where it is: the
/// first repetition holding a value, as for the other header fields.
fn declared_version(view: &View) -> (String, Position) {
    match view.field(0, 12).and_then(|f| f.nth_valued(1)) {
        Some((n, v)) => (view.text_of(v.part(1).first_raw()).0.trim().to_string(), Position::field(0, 12, n as u16)),
        None => (String::new(), Position::field(0, 12, 0)),
    }
}

/// Every valued element of the message the Bundle does not hold, with
/// the reason recorded for it (or for the element it is part of).
fn unconverted(eng: &Engine, msg: &Hl7Message, groups: &HashMap<*const model::SegmentNode, Vec<&str>>) -> Vec<NotConverted> {
    let covered = eng.covered();
    let is_covered = |p: &Position| {
        let mut cur = Some(*p);
        while let Some(c) = cur {
            if covered.contains(&c) {
                return true;
            }
            cur = c.parent();
        }
        false
    };
    let schema = crate::parser::hl7::schema::for_declared(&declared_version(&eng.view).0);
    // Segments some map took a value from: a field nothing read there is
    // one the guide does not map.
    let applied: HashSet<u32> = covered.iter().map(|p| p.segment_index).collect();
    let mut out = Vec::new();
    for (i, seg) in msg.segments.iter().enumerate() {
        let si = i as u32;
        let matched = eng.matched.segments[i];
        for f in 1..=seg.fields.len() as u32 {
            let Some(field) = eng.view.field(i, f) else { continue };
            let spec = schema.field(&seg.segment_type, f as usize);
            let technical = (matches!(seg.segment_type.as_str(), "MSH" | "FHS" | "BHS") && f <= 2) || (f == 1 && spec.is_some_and(|s| s.name.starts_with("Set ID")));
            for (_, rep) in field.valued_reps() {
                let mut leaves = Vec::new();
                rep.valued_leaves(&mut leaves);
                let missing: Vec<_> = leaves.iter().filter(|l| !is_covered(&l.position)).collect();
                if missing.is_empty() {
                    continue;
                }
                let reason_for = |p: Position| -> (Reason, String) {
                    if rep.is_null() {
                        return (Reason::Hl7Null, "the HL7 null \"\": nothing to convert".into());
                    }
                    let mut cur = Some(p);
                    while let Some(c) = cur.filter(|c| c.field != 0) {
                        if let Some((r, d)) = eng.reasons.get(&c) {
                            return (*r, d.render());
                        }
                        cur = c.parent();
                    }
                    let segment_reason = || eng.reasons.get(&Position::segment(si)).map(|(r, d)| (*r, d.render()));
                    match matched.node {
                        None => segment_reason().unwrap_or((Reason::SegmentNotInMap, String::new())),
                        Some(_) if applied.contains(&si) => (Reason::FieldNotMappedByIg, "the guide maps nothing from it".into()),
                        Some(n) if n.rows.is_empty() => {
                            let place = place_name(groups.get(&(n as *const _)).map(Vec::as_slice).unwrap_or_default());
                            (Reason::SegmentNotInMap, format!("the guide maps nothing from the {} {place}", seg.segment_type))
                        }
                        Some(_) => segment_reason().unwrap_or((Reason::FieldNotMappedByIg, "the guide maps nothing from it".into())),
                    }
                };
                let name = |c: u16| -> Option<String> {
                    let s = spec?;
                    let mut n = s.name.clone();
                    if c != 0 && leaves.len() > 1 {
                        if let Some(comp) = schema.component(&s.data_type, c as usize) {
                            n.push_str(&format!(": {}", comp.name));
                        }
                    }
                    Some(n)
                };
                let reasons: Vec<(Reason, String)> = missing.iter().map(|l| reason_for(l.position)).collect();
                let location = |p: Position| Location { position: p, segment: seg.segment_type.clone() };
                if missing.len() == leaves.len() && reasons.windows(2).all(|w| w[0] == w[1]) {
                    let (reason, detail) = reasons[0].clone();
                    out.push(NotConverted {
                        location: location(rep.position),
                        name: name(0),
                        reason,
                        detail: (!detail.is_empty()).then_some(detail),
                        value: eng.view.text_of(rep.raw()).0,
                        technical,
                    });
                } else {
                    for (l, (reason, detail)) in missing.iter().zip(reasons) {
                        out.push(NotConverted {
                            location: location(l.position),
                            name: name(l.position.component),
                            reason,
                            detail: (!detail.is_empty()).then_some(detail),
                            value: eng.view.text_of(l.raw()).0.trim().to_string(),
                            technical,
                        });
                    }
                }
            }
        }
    }
    out
}
