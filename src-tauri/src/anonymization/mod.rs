use std::ops::Range;

use serde::Serialize;

use crate::parser::hl7::delimiters::Delimiters;
use crate::parser::hl7::lexer::Hl7Lexer;
use crate::parser::hl7::message::{Hl7Message, SegmentIndex, Span};
use crate::parser::hl7::message_list::{self, flags};

/// A detected PHI location in the message.
#[derive(Debug, Clone, Serialize)]
pub struct PhiLocation {
    pub segment_idx: usize,
    pub segment_type: String,
    pub field_position: usize,
    pub field_name: String,
    pub sensitivity: PhiSensitivity,
    pub current_value: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PhiSensitivity {
    High,
    Medium,
    Low,
}

/// How a catalogue field is masked.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// Every component, subcomponent and repetition is masked.
    Plain,
    /// An extended identifier (CX): the assigning authority and the
    /// identifier type code (components 4 and 5, e.g. `HOSP` and `MR`) are
    /// not about the patient and stay, so the masked value keeps its
    /// meaning and fits the field's length in every version; every other
    /// component is masked.
    Id,
    /// A date of birth or death (TS/DTM): its first component is a date,
    /// so a bare year there is a year and becomes 1900, where elsewhere a
    /// four-digit value may be an id and becomes 0000.
    Date,
}

use PhiSensitivity::{High, Medium};
use Shape::{Date, Id, Plain};

/// Known PHI fields by segment type (segment, field position, name,
/// sensitivity, shape), after the HL7 v2.5 field definitions: every field of
/// these segments that names, locates, dates or identifies the patient or
/// a related person (next of kin, guarantor, insured, contacts, employer).
/// OBX-5 is added when the observation is free text (see
/// [`free_text_obx`]).
const PHI_FIELDS: &[(&str, usize, &str, PhiSensitivity, Shape)] = &[
    // PID - Patient Identification
    ("PID", 2, "Patient ID (external)", High, Id),
    ("PID", 3, "Patient Identifier List", High, Id),
    ("PID", 4, "Alternate Patient ID", High, Id),
    ("PID", 5, "Patient Name", High, Plain),
    ("PID", 6, "Mother's Maiden Name", Medium, Plain),
    ("PID", 7, "Date/Time of Birth", High, Date),
    ("PID", 9, "Patient Alias", Medium, Plain),
    ("PID", 11, "Patient Address", High, Plain),
    ("PID", 13, "Phone Number - Home", High, Plain),
    ("PID", 14, "Phone Number - Business", Medium, Plain),
    ("PID", 18, "Patient Account Number", High, Id),
    ("PID", 19, "SSN Number", High, Plain),
    ("PID", 20, "Driver's License Number", High, Plain),
    ("PID", 21, "Mother's Identifier", High, Id),
    ("PID", 23, "Birth Place", High, Plain),
    ("PID", 29, "Patient Death Date and Time", High, Date),
    // PV1 - the visit numbers identify the patient's stay.
    ("PV1", 5, "Preadmit Number", High, Id),
    ("PV1", 19, "Visit Number", High, Id),
    ("PV1", 50, "Alternate Visit ID", High, Id),
    // MRG - Merge Patient Information (ADT^A34/A40): the patient's previous
    // identifiers and name.
    ("MRG", 1, "Prior Patient Identifier List", High, Id),
    ("MRG", 2, "Prior Alternate Patient ID", High, Id),
    ("MRG", 3, "Prior Patient Account Number", High, Id),
    ("MRG", 4, "Prior Patient ID", High, Id),
    ("MRG", 5, "Prior Visit Number", High, Id),
    ("MRG", 6, "Prior Alternate Visit ID", High, Id),
    ("MRG", 7, "Prior Patient Name", High, Plain),
    // NTE - free-text comments, where names and phone numbers turn up.
    ("NTE", 3, "Comment", High, Plain),
    // NK1 - Next of Kin / Associated Parties
    ("NK1", 2, "Name", Medium, Plain),
    ("NK1", 4, "Address", Medium, Plain),
    ("NK1", 5, "Phone Number", Medium, Plain),
    ("NK1", 6, "Business Phone Number", Medium, Plain),
    ("NK1", 12, "Employee Number", High, Id),
    ("NK1", 13, "Organization Name", Medium, Plain),
    ("NK1", 16, "Date/Time of Birth", High, Date),
    ("NK1", 26, "Mother's Maiden Name", Medium, Plain),
    ("NK1", 30, "Contact Person's Name", Medium, Plain),
    ("NK1", 31, "Contact Person's Telephone Number", Medium, Plain),
    ("NK1", 32, "Contact Person's Address", Medium, Plain),
    ("NK1", 33, "Associated Party's Identifiers", High, Id),
    ("NK1", 37, "Contact Person SSN", High, Plain),
    ("NK1", 38, "Birth Place", High, Plain),
    // GT1 - Guarantor
    ("GT1", 2, "Guarantor Number", High, Id),
    ("GT1", 3, "Guarantor Name", Medium, Plain),
    ("GT1", 4, "Guarantor Spouse Name", Medium, Plain),
    ("GT1", 5, "Guarantor Address", Medium, Plain),
    ("GT1", 6, "Guarantor Phone - Home", Medium, Plain),
    ("GT1", 7, "Guarantor Phone - Business", Medium, Plain),
    ("GT1", 8, "Guarantor Date/Time of Birth", High, Date),
    ("GT1", 12, "Guarantor SSN", High, Plain),
    ("GT1", 16, "Guarantor Employer Name", Medium, Plain),
    ("GT1", 17, "Guarantor Employer Address", Medium, Plain),
    ("GT1", 18, "Guarantor Employer Phone", Medium, Plain),
    ("GT1", 19, "Guarantor Employee ID", High, Id),
    ("GT1", 21, "Guarantor Organization Name", Medium, Plain),
    ("GT1", 24, "Guarantor Death Date and Time", High, Date),
    ("GT1", 29, "Guarantor Employer ID Number", High, Id),
    ("GT1", 42, "Guarantor Mother's Maiden Name", Medium, Plain),
    ("GT1", 45, "Guarantor Contact Person's Name", Medium, Plain),
    ("GT1", 46, "Guarantor Contact Person's Telephone", Medium, Plain),
    ("GT1", 51, "Guarantor Employer's Organization Name", Medium, Plain),
    ("GT1", 56, "Guarantor Birth Place", High, Plain),
    // IN1 - Insurance
    ("IN1", 10, "Insured's Group Employer ID", High, Id),
    ("IN1", 11, "Insured's Group Employer Name", Medium, Plain),
    ("IN1", 16, "Name of Insured", Medium, Plain),
    ("IN1", 18, "Insured's Date of Birth", High, Date),
    ("IN1", 19, "Insured's Address", High, Plain),
    ("IN1", 36, "Policy Number", High, Plain),
    ("IN1", 44, "Insured's Employer's Address", Medium, Plain),
    ("IN1", 49, "Insured's ID Number", High, Id),
    ("IN1", 52, "Insured's Birth Place", High, Plain),
    // IN2 - Insurance Additional Information
    ("IN2", 1, "Insured's Employee ID", High, Id),
    ("IN2", 2, "Insured's SSN", High, Plain),
    ("IN2", 3, "Insured's Employer's Name and ID", Medium, Plain),
    ("IN2", 6, "Medicare Health Insurance Card Number", High, Plain),
    ("IN2", 7, "Medicaid Case Name", Medium, Plain),
    ("IN2", 8, "Medicaid Case Number", High, Plain),
    ("IN2", 9, "Military Sponsor Name", Medium, Plain),
    ("IN2", 10, "Military ID Number", High, Plain),
    ("IN2", 26, "Payor Subscriber ID", High, Id),
    ("IN2", 40, "Mother's Maiden Name", Medium, Plain),
    ("IN2", 49, "Employer Contact Person Name", Medium, Plain),
    ("IN2", 50, "Employer Contact Person Phone", Medium, Plain),
    ("IN2", 52, "Insured's Contact Person's Name", Medium, Plain),
    ("IN2", 53, "Insured's Contact Person Phone", Medium, Plain),
    ("IN2", 61, "Patient Member Number", High, Id),
    ("IN2", 63, "Insured's Phone Number - Home", Medium, Plain),
    ("IN2", 64, "Insured's Employer Phone Number", Medium, Plain),
    ("IN2", 69, "Insured Organization Name and ID", Medium, Plain),
    ("IN2", 70, "Insured Employer Organization Name and ID", Medium, Plain),
];

/// Number of fields in the built-in catalogue (free-text OBX-5 aside).
pub fn builtin_field_count() -> usize {
    PHI_FIELDS.len()
}

/// OBX value types that are free text, where report writers put names,
/// dates and phone numbers.
const FREE_TEXT_TYPES: &[&str] = &["TX", "FT"];

/// The segment's name as the PHI catalogue spells it. Text pasted from an
/// e-mail can indent segment lines, and some senders write segment names in
/// lower case: the parser keeps the name as written ("  PID", "pid"), and an
/// exact match then found no PHI at all, so the "anonymized" copy kept the
/// patient's name in clear. Matching more segments only masks more.
fn phi_segment_name(seg: &crate::parser::hl7::message::SegmentIndex) -> String {
    seg.segment_type.trim().to_ascii_uppercase()
}

/// Whether this OBX carries a free-text value (OBX-2 is TX or FT), whose
/// OBX-5 is then masked like a comment. Coded and numeric results stay.
fn free_text_obx(seg: &crate::parser::hl7::message::SegmentIndex, raw: &[u8]) -> bool {
    phi_segment_name(seg) == "OBX"
        && seg.fields.iter().find(|f| f.position == 2).is_some_and(|f| {
            let v = f.span.as_str(raw).trim();
            FREE_TEXT_TYPES.iter().any(|t| v.eq_ignore_ascii_case(t))
        })
}

/// The built-in catalogue entries that apply to one segment, OBX-5 included
/// when it is free text.
fn builtin_targets(
    seg: &crate::parser::hl7::message::SegmentIndex,
    raw: &[u8],
    extra: &[ExtraPhiField],
) -> Vec<(usize, &'static str, PhiSensitivity, Shape)> {
    let name = phi_segment_name(seg);
    let mut out: Vec<_> = PHI_FIELDS
        .iter()
        .filter(|f| f.0 == name)
        .map(|f| (f.1, f.2, f.3.clone(), f.4))
        .collect();
    // A plugin rule on OBX-5 covers every OBX; the built-in one would mask
    // the field twice.
    if free_text_obx(seg, raw) && !extra.iter().any(|r| r.segment == "OBX" && r.field == 5) {
        out.push((5, "Observation Value (free text)", High, Plain));
    }
    out
}

/// A runtime-defined PHI field (e.g. from a plugin). Built-in fields live in
/// the `PHI_FIELDS` constant, plugins add to this list.
#[derive(Debug, Clone)]
pub struct ExtraPhiField {
    pub segment: String,
    pub field: usize,
    pub name: String,
    pub sensitivity: PhiSensitivity,
}

/// Detect PHI fields in an HL7 message using the built-in rules only.
pub fn detect_phi(msg: &Hl7Message) -> Vec<PhiLocation> {
    detect_phi_with_extra(msg, &[])
}

/// The parts of `msg`'s text to read with other delimiters than the
/// first header's, which the whole text was parsed with, and the
/// delimiters to read each with, in text order.
///
/// A text can hold several messages (an engine log, a batch file, an MLLP
/// capture), and each is read with the delimiters its own MSH declares,
/// as the message list reads it: read with the first header's, the
/// segments of a later `MSH*^~\&*…` message did not even split into
/// fields, and its patient was copied unmasked. The parts are the list's
/// rows (see [`message_list::boundaries`]): its messages, the log line
/// before one, batch envelopes and the text between messages, each with
/// the delimiters in force there. A message (or batch header) whose
/// header cannot be read is split on the character after its `MSH` (or
/// `FHS`, `BHS`) and nothing else, so each PHI field is masked whole. A
/// part read the same way as the whole text is left out: a text of one
/// message has none.
fn parts_read_apart(msg: &Hl7Message) -> Vec<(Range<usize>, Delimiters)> {
    let found = message_list::boundaries(&msg.raw);
    // An unreadable header keeps only its field separator. A byte that is
    // not ASCII is part of a character, not a separator: such a part is
    // read as the whole text is.
    let read_with = |d: [u8; 5]| -> Option<Delimiters> {
        let [field, component, repetition, escape, subcomponent] = d;
        match component {
            0 => field.is_ascii().then_some(Delimiters { field, component: field, repetition: field, escape: field, subcomponent: field }),
            _ => Some(Delimiters { field, component, repetition, escape, subcomponent }),
        }
    };
    let mut parts = Vec::new();
    let mut add = |range: Range<usize>, d: Option<Delimiters>, apart: bool| {
        if let Some(d) = d.filter(|d| apart || *d != msg.delimiters) {
            parts.push((range, d));
        }
    };
    // The delimiters in force between messages: the last readable header's.
    let mut context = msg.delimiters;
    let mut others = found.others.iter().peekable();
    for (i, entry) in found.entries.iter().map(Some).chain([None]).enumerate() {
        while let Some(other) = others.next_if(|o| entry.is_none() || o.before as usize <= i) {
            let d = read_with(other.delimiters);
            if other.delimiters[1] != 0 {
                context = d.unwrap_or(context);
            }
            add(other.range(), d, false);
        }
        let Some(entry) = entry else { break };
        let d = read_with(entry.delimiters);
        // A log prefix is on the MSH line: that segment must be read from
        // the MSH, whatever the delimiters.
        let prefixed = entry.flags & flags::LOG_PREFIX != 0;
        if !prefixed && !entry.log.is_empty() {
            add(entry.log.range(), Some(context), false);
        }
        add(entry.range(), d, prefixed);
        if !entry.bad_header() {
            context = d.unwrap_or(context);
        }
    }
    parts
}

/// Calls `f` for each segment of `msg` as its part of the text reads it
/// (see [`parts_read_apart`]): with the segment's index in `msg`, the
/// segment, the message it was indexed in (`msg`, or a part of its text
/// read alone) and where that message's bytes start in `msg.raw`. One
/// part is held at a time.
fn for_each_segment(msg: &Hl7Message, mut f: impl FnMut(usize, &SegmentIndex, &Hl7Message, usize)) {
    let mut parts = parts_read_apart(msg).into_iter().peekable();
    // The part being read: where it starts, the part parsed alone, and
    // its next segment.
    let mut read: Option<(usize, Hl7Message, usize)> = None;
    for (i, whole) in msg.segments.iter().enumerate() {
        let Span { start, end } = whole.span;
        if read.as_ref().is_some_and(|(at, part, _)| at + part.raw.len() <= start) {
            read = None;
        }
        if read.is_none() {
            while parts.next_if(|(range, _)| range.end <= start).is_some() {}
            if let Some((range, d)) = parts.next_if(|(range, _)| range.start < end) {
                let part = Hl7Lexer::new().parse_with_delimiters(msg.raw[range.clone()].to_vec(), d);
                read = Some((range.start, part, 0));
            }
        }
        if let Some((at, part, next)) = read.as_mut() {
            while part.segments.get(*next).is_some_and(|s| *at + s.span.start < start) {
                *next += 1;
            }
            // The same line: from its start, or from the MSH after a log
            // prefix, to its end at most.
            if part.segments.get(*next).is_some_and(|s| *at + s.span.start < end && *at + s.span.end <= end) {
                let j = *next;
                *next += 1;
                let (at, part) = (*at, &*part);
                f(i, &part.segments[j], part, at);
                continue;
            }
        }
        f(i, whole, msg, 0);
    }
}

/// Detect PHI fields, merging the built-in catalogue with extra plugin
/// rules. A text of several messages is read message by message, each
/// with its own delimiters; `segment_idx` counts the segments of the
/// whole text.
pub fn detect_phi_with_extra(msg: &Hl7Message, extra: &[ExtraPhiField]) -> Vec<PhiLocation> {
    let extra = plugin_fields(extra);
    let mut locations = Vec::new();

    for_each_segment(msg, |seg_idx, seg, msg, _| {
        let name = phi_segment_name(seg);
        // Built-in PHI fields
        for (field_pos, field_name, sensitivity, _) in builtin_targets(seg, &msg.raw, &extra) {
            if let Some(field) = seg.fields.iter().find(|f| f.position == field_pos) {
                let value = field.span.as_str(&msg.raw).trim();
                if !value.is_empty() {
                    locations.push(PhiLocation {
                        segment_idx: seg_idx,
                        segment_type: name.clone(),
                        field_position: field_pos,
                        field_name: field_name.to_string(),
                        sensitivity,
                        current_value: value.chars().take(50).collect(),
                    });
                }
            }
        }

        // Plugin-contributed PHI fields
        for rule in &extra {
            if name != rule.segment { continue; }
            if let Some(field) = seg.fields.iter().find(|f| f.position == rule.field) {
                let value = field.span.as_str(&msg.raw).trim();
                if !value.is_empty() {
                    locations.push(PhiLocation {
                        segment_idx: seg_idx,
                        segment_type: rule.segment.clone(),
                        field_position: rule.field,
                        field_name: if rule.name.is_empty() {
                            format!("{}-{}", rule.segment, rule.field)
                        } else {
                            rule.name.clone()
                        },
                        sensitivity: rule.sensitivity.clone(),
                        current_value: value.chars().take(50).collect(),
                    });
                }
            }
        }
    });

    locations
}

/// Anonymize an HL7 message by replacing PHI fields with masked values.
pub fn anonymize_message(msg: &Hl7Message) -> String {
    anonymize_message_with_extra(msg, &[])
}

/// Anonymize an HL7 message, respecting both the built-in PHI catalogue and
/// any extra plugin-contributed fields.
pub fn anonymize_message_with_extra(msg: &Hl7Message, extra: &[ExtraPhiField]) -> String {
    anonymize_by_replacement(msg, extra)
}

/// Plugin PHI fields the anonymizer can act on, each segment and field
/// once: fields the built-in catalogue already covers, duplicates across
/// packs (the strongest sensitivity wins, whatever order the packs loaded
/// in), and fields that are not data (field 0 is the segment name, MSH-1
/// and MSH-2 the delimiters) are dropped.
fn plugin_fields(extra: &[ExtraPhiField]) -> Vec<ExtraPhiField> {
    let strength = |s: &PhiSensitivity| match s {
        PhiSensitivity::High => 2,
        PhiSensitivity::Medium => 1,
        PhiSensitivity::Low => 0,
    };
    let mut out: Vec<ExtraPhiField> = Vec::new();
    for rule in extra {
        // A pack may spell the segment "zpi": it means ZPI.
        let rule = &ExtraPhiField { segment: rule.segment.trim().to_ascii_uppercase(), ..rule.clone() };
        if rule.field == 0 || (rule.segment == "MSH" && rule.field <= 2) { continue; }
        if PHI_FIELDS.iter().any(|f| f.0 == rule.segment.as_str() && f.1 == rule.field) { continue; }
        match out.iter_mut().find(|o| o.segment == rule.segment && o.field == rule.field) {
            Some(o) if strength(&rule.sensitivity) > strength(&o.sensitivity) => *o = rule.clone(),
            Some(_) => {}
            None => out.push(rule.clone()),
        }
    }
    out
}

/// Anonymize keeping everything between the segments as the source had
/// it: each segment's own terminator (CR, LF or CR LF, mixed if the file
/// mixes them), the one after the last segment or its absence, and blank
/// lines. Only the segments are rewritten. For a masked copy of a file
/// (batch anonymize), which should differ from the original in its PHI
/// and nothing else.
pub fn anonymize_keeping_layout(msg: &Hl7Message, extra: &[ExtraPhiField]) -> String {
    let segments = anonymized_segments(msg, extra);
    let Ok(raw) = std::str::from_utf8(&msg.raw) else {
        return segments.join("\r");
    };
    let mut out = String::with_capacity(raw.len());
    let mut at = 0;
    for (seg, text) in msg.segments.iter().zip(&segments) {
        out.push_str(&raw[at..seg.span.start]);
        out.push_str(text);
        at = seg.span.end;
    }
    out.push_str(&raw[at..]);
    out
}

/// The text before the first header of a text that does not start with
/// one, its PHI masked: the first lines of an engine log, or the end of a
/// message whose MSH is not in the text (a log rotated, or a capture
/// started, in the middle of one; a header written `msh|`). The parser
/// reads the text from its first header, so these lines were copied in
/// clear. `first` is that header's delimiters.
///
/// No header declares the delimiters of these lines. A line that looks
/// like a segment, a segment ID (a letter and two letters or digits, in
/// either case) followed by a delimiter, is split on that delimiter: with
/// `first` when it is `first`'s field separator, with the standard ones
/// when it is `|`, else on that delimiter alone, so each PHI field is
/// masked whole. Every other line (log text, the log prefix before the
/// first MSH) and every line end is kept as it is.
pub fn anonymize_text_before_header(text: &str, first: &Delimiters, extra: &[ExtraPhiField]) -> String {
    let extra = plugin_fields(extra);
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let (line, after) = rest.split_at(rest.find(['\r', '\n']).unwrap_or(rest.len()));
        out.push_str(&masked_line(line, first, &extra));
        let eol = if after.starts_with("\r\n") { 2 } else { after.len().min(1) };
        out.push_str(&after[..eol]);
        rest = &after[eol..];
    }
    out
}

/// One line of the text before the first header, its PHI masked if it is
/// a segment (see [`anonymize_text_before_header`]).
fn masked_line(line: &str, first: &Delimiters, extra: &[ExtraPhiField]) -> String {
    use crate::parser::hl7::lexer::is_blank_byte;
    let bytes = line.as_bytes();
    let body = &bytes[bytes.iter().position(|&b| !is_blank_byte(b)).unwrap_or(bytes.len())..];
    let id = body.len() > 3
        && body[0].is_ascii_alphabetic()
        && body[1].is_ascii_alphanumeric()
        && body[2].is_ascii_alphanumeric();
    let Some(sep) = body.get(3).copied().filter(|b| id && b.is_ascii_punctuation()) else {
        return line.to_string();
    };
    let d = if sep == first.field {
        *first
    } else if sep == b'|' {
        Delimiters::default()
    } else {
        Delimiters { field: sep, component: sep, repetition: sep, escape: sep, subcomponent: sep }
    };
    let part = Hl7Lexer::new().parse_with_delimiters(bytes.to_vec(), d);
    let Some(seg) = part.segments.first() else {
        return line.to_string();
    };
    let Span { start, end } = seg.span;
    format!("{}{}{}", &line[..start], masked_segment(seg, &part, extra), &line[end..])
}

/// Anonymize by building a new message with PHI fields replaced.
fn anonymize_by_replacement(msg: &Hl7Message, extra: &[ExtraPhiField]) -> String {
    anonymized_segments(msg, extra).join("\r")
}

/// Every segment of `msg` with its PHI fields replaced, in order. A text
/// of several messages is masked message by message, each read with its
/// own delimiters (see [`parts_read_apart`]); a log prefix before an MSH
/// is kept as it is.
fn anonymized_segments(msg: &Hl7Message, extra: &[ExtraPhiField]) -> Vec<String> {
    let extra = plugin_fields(extra);
    let mut result_segments: Vec<String> = Vec::with_capacity(msg.segments.len());
    for_each_segment(msg, |i, seg, part, at| {
        let masked = masked_segment(seg, part, &extra);
        let whole = msg.segments[i].span;
        let (from, to) = (at + seg.span.start, at + seg.span.end);
        result_segments.push(if (from, to) == (whole.start, whole.end) {
            masked
        } else {
            let lossy = |r: Range<usize>| String::from_utf8_lossy(&msg.raw[r]).into_owned();
            format!("{}{}{}", lossy(whole.start..from), masked, lossy(to..whole.end))
        });
    });
    result_segments
}

/// One segment of `msg` with its PHI fields replaced, split with `msg`'s
/// delimiters.
fn masked_segment(seg: &SegmentIndex, msg: &Hl7Message, extra: &[ExtraPhiField]) -> String {
    let d = &msg.delimiters;
    let sep = d.field as char;
    let seg_text = seg.span.as_str(&msg.raw);
    let mut fields: Vec<String> = seg_text.split(sep).map(|s| s.to_string()).collect();
    // Split on the field separator, MSH-n sits at index n - 1 (the
    // separator itself is MSH-1); in every other segment at index n.
    let name = phi_segment_name(seg);
    let index = |field: usize| if name == "MSH" { field - 1 } else { field };

    let targets = builtin_targets(seg, &msg.raw, extra)
        .into_iter()
        .map(|(field, _, sensitivity, shape)| (field, sensitivity, shape))
        .chain(extra.iter().filter(|r| name == r.segment).map(|r| (r.field, r.sensitivity.clone(), Plain)));
    for (field, sensitivity, shape) in targets {
        let idx = index(field);
        if idx < fields.len() && !fields[idx].trim().is_empty() {
            fields[idx] = generate_replacement(&fields[idx], d, &sensitivity, shape);
        }
    }

    fields.join(&sep.to_string())
}

/// Generate a replacement value that keeps the field's shape: every
/// repetition, component and subcomponent is masked on its own, with the
/// message's own delimiters, so the output parses the same way.
fn generate_replacement(original: &str, d: &crate::parser::hl7::delimiters::Delimiters, sensitivity: &PhiSensitivity, shape: Shape) -> String {
    let mask_split = |text: &str, sep: u8, inner: &dyn Fn(usize, &str) -> String| -> String {
        text.split(sep as char).enumerate().map(|(i, part)| inner(i, part)).collect::<Vec<_>>().join(&(sep as char).to_string())
    };
    let leaf = |_: usize, v: &str| if v.is_empty() { String::new() } else { mask_value(v, sensitivity) };
    let sub = |_: usize, c: &str| mask_split(c, d.subcomponent, &leaf);
    // CX.4 (assigning authority) and CX.5 (identifier type code) say whose
    // number it is, not whose patient: they stay.
    let date = |_: usize, v: &str| {
        if v.is_empty() {
            String::new()
        } else {
            masked_date_time(v, 4).unwrap_or_else(|| mask_value(v, sensitivity))
        }
    };
    let comp = |_: usize, r: &str| {
        mask_split(r, d.component, &|i, c| match shape {
            Id if i == 3 || i == 4 => c.to_string(),
            Date if i == 0 => mask_split(c, d.subcomponent, &date),
            _ => sub(i, c),
        })
    };
    mask_split(original, d.repetition, &comp)
}

/// The masked form of an HL7 date or timestamp, or `None` when `value`
/// is not one. Any value the validator accepts as DT/DTM/TS, from YYYYMM
/// to `YYYYMMDDHHMMSS.SSSS+ZZZZ`, becomes 1900-01-01 00:00:00 with the same
/// shape: as many date/time digits, as many fractional digits, and an
/// offset of +0000 when it had one. So a masked birth or death date still
/// validates (zeros, or REDACTED for a value with a `.` or an offset,
/// failed the DT/TS check). A bare YYYY is left to the numeric rule here:
/// in a field of any kind it may be an id. In a date of birth or death it
/// is a year, and becomes 1900 (see [`Shape::Date`]).
fn masked_timestamp(value: &str) -> Option<String> {
    masked_date_time(value, 6)
}

/// [`masked_timestamp`] for values of at least `min_digits` date/time
/// digits: 6 (YYYYMM) in any field, 4 (YYYY) in a date field.
fn masked_date_time(value: &str, min_digits: usize) -> Option<String> {
    if !crate::validation::is_timestamp(value) {
        return None;
    }
    let (main, offset) = match value.rfind(['+', '-']) {
        Some(i) if i > 0 => (&value[..i], true),
        _ => (value, false),
    };
    let (digits, frac) = match main.split_once('.') {
        Some((d, f)) => (d, Some(f)),
        None => (main, None),
    };
    if digits.len() < min_digits {
        return None;
    }
    let mut out = "19000101000000"[..digits.len()].to_string();
    if let Some(f) = frac {
        out.push('.');
        out.push_str(&"0".repeat(f.len()));
    }
    if offset {
        out.push_str("+0000");
    }
    Some(out)
}

/// Mask a single value based on sensitivity.
fn mask_value(value: &str, sensitivity: &PhiSensitivity) -> String {
    if value.is_empty() {
        return String::new();
    }

    // A date or timestamp becomes a fixed, valid one of the same shape at
    // every level: "1***" or zeros would fail the DT/TS check, and the
    // output must still validate.
    if let Some(masked) = masked_timestamp(value) {
        return masked;
    }

    match sensitivity {
        PhiSensitivity::High => {
            if value.chars().all(|c| c.is_ascii_digit()) {
                // Numeric: replace with zeros of the same length
                "0".repeat(value.len())
            } else {
                // Text: replace with REDACTED
                "REDACTED".to_string()
            }
        }
        PhiSensitivity::Medium => {
            // Partial masking: keep first char, mask rest (characters,
            // not bytes: "Ü" is one character)
            if value.chars().count() <= 1 {
                "*".to_string()
            } else {
                let first: String = value.chars().take(1).collect();
                format!("{}***", first)
            }
        }
        PhiSensitivity::Low => {
            // Keep first 3 chars
            let prefix: String = value.chars().take(3).collect();
            if value.chars().count() > 3 {
                format!("{}...", prefix)
            } else {
                prefix
            }
        }
    }
}

/// Build a truncated copy of the message for email sharing.
///
/// `threshold` is the editor's fold threshold, counted as the editor
/// counts it: in UTF-16 code units, JavaScript's `.length`, where an emoji
/// is two. Counted in characters, a field of 60 emoji was folded on screen
/// at 100 but copied whole. A field longer than that is cut, keeping whole
/// characters up to half the threshold; 0 means "never fold", so nothing
/// is cut.
pub fn build_truncated_copy(msg: &Hl7Message, threshold: usize) -> String {
    if threshold == 0 {
        return String::from_utf8_lossy(&msg.raw).into_owned();
    }
    let sep = msg.delimiters.field as char;
    let mut result_segments: Vec<String> = Vec::new();

    for seg in &msg.segments {
        let seg_text = seg.span.as_str(&msg.raw);
        let fields: Vec<&str> = seg_text.split(sep).collect();
        let mut out_fields: Vec<String> = Vec::new();

        for field_str in &fields {
            if utf16_len(field_str) > threshold {
                let preview = utf16_prefix(field_str, threshold / 2);
                out_fields.push(format!("{}{{...{} bytes}}", preview, field_str.len()));
            } else {
                out_fields.push(field_str.to_string());
            }
        }

        result_segments.push(out_fields.join(&sep.to_string()));
    }

    result_segments.join("\r")
}

/// The length of `s` as the editor measures it: UTF-16 code units.
fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// The longest start of `s` within `max` UTF-16 code units, cut between
/// characters: never inside an emoji's surrogate pair.
fn utf16_prefix(s: &str, max: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > max {
            return &s[..i];
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::hl7::lexer::Hl7Lexer;

    fn parse(text: &str) -> Hl7Message {
        Hl7Lexer::new().parse(text.as_bytes().to_vec()).unwrap()
    }

    #[test]
    fn test_detect_phi_finds_patient_name() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rPID|||123||Doe^John||19800101|M|||123 Main St");
        let phi = detect_phi(&msg);
        assert!(phi.iter().any(|p| p.field_name == "Patient Name"));
        assert!(phi.iter().any(|p| p.field_name == "Patient Identifier List"));
        assert!(phi.iter().any(|p| p.field_name == "Date/Time of Birth"));
    }

    #[test]
    fn test_detect_phi_skips_empty() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rPID|1");
        let phi = detect_phi(&msg);
        assert!(phi.is_empty());
    }

    #[test]
    fn masked_samples_still_validate_without_type_warnings() {
        // The anonymizer's output must pass the DT/TS checks: a birth date
        // masked to 00000000 used to fail them.
        for s in crate::samples::all() {
            let msg = parse(&s.content);
            let anon = anonymize_message(&msg);
            let report = crate::validation::validate_hl7_message(&parse(&anon));
            let types: Vec<_> = report.issues.iter().filter(|i| i.rule_id.starts_with("TYPE-")).map(|i| i.message.clone()).collect();
            assert!(types.is_empty(), "{}: {:?}", s.id, types);
        }
    }

    #[test]
    fn dates_are_masked_to_a_valid_date_of_the_same_precision() {
        assert_eq!(masked_timestamp("19800515").as_deref(), Some("19000101"));
        assert_eq!(masked_timestamp("202401011230").as_deref(), Some("190001010000"));
        assert_eq!(masked_timestamp("12345678"), None, "month 56: an identifier, not a date");
        assert_eq!(masked_timestamp("123"), None);
        let msg = parse("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rPID|||12345678||Doe^John||19800515|M");
        let anon = anonymize_message(&msg);
        assert!(anon.contains("||19000101|"), "{anon}");
        assert!(anon.contains("|00000000|"), "{anon}");
    }

    #[test]
    fn test_anonymize_replaces_name() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rPID|||123||Doe^John||19800101|M");
        let anon = anonymize_message(&msg);
        assert!(!anon.contains("Doe"));
        assert!(!anon.contains("John"));
        assert!(anon.contains("REDACTED"));
    }

    #[test]
    fn indented_or_lower_case_segments_are_masked_too() {
        // Pasted from an e-mail: segment lines indented with spaces or a tab,
        // or written in lower case. The PHI is the same and must not stay.
        for text in [
            "MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\r  PID|1||MRN777^^^HOSP^MR||Indentedname^Rosalind||19650412|F|||12 Hidden Lane^^Leeds",
            "MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\r\tPID|1||MRN777^^^HOSP^MR||Indentedname^Rosalind||19650412|F|||12 Hidden Lane^^Leeds",
            "MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rpid|1||MRN777^^^HOSP^MR||Indentedname^Rosalind||19650412|F|||12 Hidden Lane^^Leeds",
            "  MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\r  PID|1||MRN777^^^HOSP^MR||Indentedname^Rosalind||19650412|F|||12 Hidden Lane^^Leeds",
        ] {
            let msg = parse(text);
            let found = detect_phi(&msg);
            assert!(found.iter().any(|p| p.segment_type == "PID" && p.field_position == 5), "{text:?}: {found:?}");
            let anon = anonymize_message(&msg);
            for secret in ["Indentedname", "Rosalind", "MRN777", "19650412", "Hidden Lane"] {
                assert!(!anon.contains(secret), "{secret} left in clear for {text:?}: {anon}");
            }
        }
    }

    #[test]
    fn a_plugin_rule_written_in_lower_case_masks_its_segment() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rZPI|1|A|LOWER");
        let anon = anonymize_message_with_extra(&msg, &[extra("zpi", 3, PhiSensitivity::High)]);
        assert!(!anon.contains("LOWER"), "{anon}");
    }

    #[test]
    fn test_anonymize_preserves_structure() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rPID|||123||Doe^John||19800101|M");
        let anon = anonymize_message(&msg);
        assert!(anon.starts_with("MSH|"));
        assert!(anon.contains("\rPID|"));
    }

    #[test]
    fn test_truncated_copy() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rOBX|1|ED|||AAAAABBBBBCCCCCDDDDD");
        let truncated = build_truncated_copy(&msg, 10);
        assert!(truncated.contains("{..."));
    }

    /// Copy Truncated Message cut at a fixed 100 whatever the fold
    /// threshold: with "never fold" (0) a 5 KB field was still cut.
    #[test]
    fn the_truncated_copy_follows_the_fold_threshold() {
        let long = "Ä".repeat(150);
        let msg = parse(&format!("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rOBX|1|TX|||{long}"));
        assert_eq!(build_truncated_copy(&msg, 0), String::from_utf8_lossy(&msg.raw), "never fold: nothing cut");
        assert!(build_truncated_copy(&msg, 200).contains(&long), "150 characters fit in 200 (300 bytes do not)");
        let cut = build_truncated_copy(&msg, 100);
        assert!(!cut.contains(&long) && cut.contains("{...300 bytes}"), "{cut}");
    }

    /// The editor folds by UTF-16 length, where an emoji counts two: 60 of
    /// them are folded at 100 and must be cut in the copy too, never in
    /// the middle of one.
    #[test]
    fn the_truncated_copy_counts_as_the_editor_does() {
        let field = |text: &str| -> String {
            let msg = parse(&format!("MSH|^~\\&|A|B|C|D|20230101||ADT^A01|M1|P|2.5\rOBX|1|TX|||{text}"));
            build_truncated_copy(&msg, 100)
        };
        let emoji = "😀".repeat(60);
        let cut = field(&emoji);
        let kept = cut.rsplit("|||").next().unwrap().split("{...").next().unwrap();
        assert_eq!(kept, "😀".repeat(25), "{cut}");
        assert!(cut.ends_with("{...240 bytes}"), "{cut}");
        // An odd half-threshold of units still keeps whole emoji only.
        assert_eq!(utf16_prefix(&emoji, 51), "😀".repeat(25));
        assert_eq!(utf16_prefix("a😀b", 2), "a");
        // A field of exactly the threshold, in plain characters, is kept.
        let plain = "Ä".repeat(100);
        assert!(field(&plain).ends_with(&format!("|||{plain}")));
        assert_eq!(utf16_len(&emoji), 120);
    }

    /// The manual promises 1900-01-01 at the same precision for a date; a
    /// birth date given as a bare year became 0000. Outside the date
    /// fields a four-digit value may be an id and stays zeros.
    #[test]
    fn a_birth_year_alone_becomes_1900() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1||1^^^H^MR||Doe^Jo||1970|F|||||||||||||||||||||1999\rZPI|1|1970");
        let out = anonymize_message_with_extra(&msg, &[extra("ZPI", 2, PhiSensitivity::High)]);
        assert!(out.contains("||1900|F|"), "{out}");
        assert!(out.ends_with("|1900\rZPI|1|0000"), "{out}");
        let report = crate::validation::validate_hl7_message(&parse(&out));
        assert!(!report.issues.iter().any(|i| i.rule_id.starts_with("TYPE-")), "{:?}", report.issues);
    }

    #[test]
    fn test_mask_value_high() {
        assert_eq!(mask_value("12345", &PhiSensitivity::High), "00000");
        assert_eq!(mask_value("John Doe", &PhiSensitivity::High), "REDACTED");
    }

    #[test]
    fn test_mask_value_medium() {
        assert_eq!(mask_value("Smith", &PhiSensitivity::Medium), "S***");
    }

    fn extra(segment: &str, field: usize, sensitivity: PhiSensitivity) -> ExtraPhiField {
        ExtraPhiField { segment: segment.into(), field, name: String::new(), sensitivity }
    }

    #[test]
    fn a_plugin_field_on_msh_masks_that_field_and_field_zero_is_ignored() {
        let msg = parse("MSH|^~\\&|APP|FACILITY01|RCV|RFAC|20260101120000||ADT^A01|CTRL1|P|2.5\rEVN|A01|20260101120000\rPID|1||123||doe^john");
        let rules = [extra("MSH", 4, PhiSensitivity::High), extra("EVN", 0, PhiSensitivity::High), extra("MSH", 2, PhiSensitivity::High)];
        let out = anonymize_message_with_extra(&msg, &rules);
        assert!(out.starts_with("MSH|^~\\&|APP|REDACTED|RCV|RFAC|"), "{out}");
        assert!(out.contains("\rEVN|A01|"), "{out}");
        let phi = detect_phi_with_extra(&msg, &rules);
        assert_eq!(phi.iter().filter(|p| p.segment_type != "PID").count(), 1);
    }

    #[test]
    fn repetitions_and_the_message_delimiters_survive_masking() {
        let msg = parse("MSH|^~\\&|S|F|R|F|20240101||ORU^R01|MA|P|2.5\rPID|1||111^^^H^MR~222^^^H^PI||DOE^JOHN||19800101|M");
        let out = anonymize_message(&msg);
        assert!(out.contains("|000^^^H^MR~000^^^H^PI|"), "{out}");
        let dollar = parse("MSH|$~\\&|S|F|R|F|20240101||ADT$A01|MC|P|2.5\rPID|1||111$$$H$MR||DOE$JOHN||19800101|M\rNK1|1|SMITH$ANNA|SPO");
        let out = anonymize_message(&dollar);
        assert!(out.contains("|000$$$H$MR||REDACTED$REDACTED|"), "{out}");
        assert!(out.contains("NK1|1|S***$A***|SPO"), "{out}");
    }

    #[test]
    fn a_field_named_by_two_packs_is_masked_once_at_the_stronger_level() {
        let msg = parse("MSH|^~\\&|S|F|R|F|20240101||ADT^A01|M|P|2.5\rZPI|1|X|SECRET");
        for order in [[PhiSensitivity::Low, PhiSensitivity::Medium], [PhiSensitivity::Medium, PhiSensitivity::Low]] {
            let rules: Vec<_> = order.iter().map(|s| extra("ZPI", 3, s.clone())).collect();
            let out = anonymize_message_with_extra(&msg, &rules);
            assert!(out.ends_with("ZPI|1|X|S***"), "{out}");
            assert_eq!(detect_phi_with_extra(&msg, &rules).len(), 1);
        }
    }

    #[test]
    fn long_numbers_keep_their_length() {
        assert_eq!(mask_value("123456789012345678901", &PhiSensitivity::High), "0".repeat(21));
    }

    #[test]
    fn merge_identifiers_and_free_text_comments_are_masked() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A40|1|P|2.5\rEVN|A40|20240101\rPID|1|EXT999|123456^^^HOSP^MR||Rossi^Mario||19800101|M\rMRG|654321^^^HOSP^MR||||||Rossi^Mariolino\rNTE|1||Patient Mario Rossi called from 0612345678");
        let out = anonymize_message(&msg);
        assert!(!out.contains("EXT999") && !out.contains("654321") && !out.contains("Mariolino") && !out.contains("0612345678"), "{out}");
        assert!(out.contains("\rMRG|000000^^^HOSP^MR||||||REDACTED^REDACTED"), "{out}");
    }

    /// Every PHI-bearing field of the covered segments, filled in: none of
    /// the values may survive, and the dialog must list each field.
    const COMPACT: &str = "MSH|^~\\&|ADT|HOSP|LAB|HOSP|20260101120000||ADT^A01|C1|P|2.5\r\
PID|1|EXT77|MRN4411^^^HOSP^MR||Nowak^Anna||19801231|F|Nowakowa^Ania||1 Main St^^Salem^OR^97301||(503)555-0101|(503)555-0102||||ACC9001|987-65-4320|OR1234567|MOM881^^^HOSP^MR||Salem General||||||20250101\r\
NK1|1|Kowalczyk^Jan|SPO|9 Oak Ave^^Salem^OR^97302|(541)555-0233|(541)555-0888||||||EMP555|Portland General|||19590202||||||||||Kowalczyk^Marta||||Contact^Carl|(541)555-0999|7 Elm Rd^^Salem^OR|NK1ID^^^HOSP||||111-22-3333\r\
PV1|1|I|W^1^1||||||||||||||||VISIT42\r\
GT1|1|G7788|Guarantor^Gus|Spouse^Sue|3 Pine^^Salem^OR|(541)555-1001|(541)555-1002|19550505|M|||222-33-4444||||Guarantor Employer Inc|4 Birch^^Salem|(541)555-1003|GEMP1\r\
IN1|1|PLAN1|INS1|Acme Insurance||||||||||||Kowalczyk^Bo|SEL|19670423|742 Evergreen Terrace^^Springfield^OR^97403|||||||||||||||||POL123||||||||Evergreen Employer^^Springfield|||||INSID999\r\
IN2|IN2EMP|123-45-6789|||||||||||||||||||||||||||||||||||||||||||||||||||||||||||||(541)555-7777\r\
MRG|OLD1^^^HOSP^MR||OLDACC|||OLDVISIT|Nowak^Anne\r\
OBX|1|TX|NOTE^Note||Seen with daughter Kowalczyk, call 5415550199||||||F\r\
OBX|2|NM|GLU^Glucose||5.4|mmol/L|||||F";

    #[test]
    fn every_phi_value_of_the_covered_segments_is_masked() {
        let msg = parse(COMPACT);
        let out = anonymize_message(&msg);
        for value in [
            "EXT77", "MRN4411", "Nowak", "Anna", "19801231", "Nowakowa", "Main St", "(503)555-0101", "(503)555-0102",
            "ACC9001", "987-65-4320", "OR1234567", "MOM881", "Salem General", "20250101",
            "Kowalczyk", "9 Oak Ave", "(541)555-0233", "(541)555-0888", "EMP555", "Portland General", "19590202",
            "Carl", "(541)555-0999", "7 Elm Rd", "NK1ID", "111-22-3333",
            "VISIT42",
            "G7788", "Guarantor", "Spouse", "3 Pine", "(541)555-1001", "(541)555-1002", "19550505", "222-33-4444",
            "Guarantor Employer", "4 Birch", "(541)555-1003", "GEMP1",
            "19670423", "742 Evergreen", "Springfield", "POL123", "Evergreen Employer", "INSID999",
            "IN2EMP", "123-45-6789", "(541)555-7777",
            "OLD1", "OLDACC", "OLDVISIT", "Anne",
            "5415550199",
        ] {
            assert!(!out.contains(value), "{value} survived:\n{}", out.replace('\r', "\n"));
        }
        // Coded and numeric results, the insurer and the structure stay.
        assert!(out.contains("|NM|GLU^Glucose||5.4|mmol/L|"), "{out}");
        assert!(out.contains("|Acme Insurance|"), "{out}");
        assert_eq!(out.split('\r').count(), COMPACT.split('\r').count());
        let again = parse(&out);
        assert_eq!(again.segments.len(), msg.segments.len());
        // Every masked field is listed in the dialog; a re-scan of the output
        // finds only masked values.
        let listed = detect_phi(&msg);
        for field in ["PID-7", "PID-29", "NK1-6", "NK1-30", "GT1-8", "IN1-18", "IN1-19", "IN2-2", "IN2-63", "PV1-19", "OBX-5"] {
            assert!(listed.iter().any(|p| format!("{}-{}", p.segment_type, p.field_position) == field), "{field} not listed");
        }
        assert_eq!(listed.iter().filter(|p| p.segment_type == "OBX").count(), 1, "only the free-text OBX");
    }

    #[test]
    fn only_uncatalogued_phi_is_never_reported_as_no_phi() {
        // These fields alone used to give "No PHI fields detected".
        let msg = parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1\rIN2|X|123-45-6789\rGT1|1||||||(541)555-0888|19670423");
        assert_eq!(detect_phi(&msg).len(), 4);
    }

    #[test]
    fn masking_counts_characters_not_bytes() {
        assert_eq!(mask_value("Ünï", &PhiSensitivity::Low), "Ünï");
        assert_eq!(mask_value("Zoë", &PhiSensitivity::Low), "Zoë");
        assert_eq!(mask_value("Zoëy", &PhiSensitivity::Low), "Zoë...");
        assert_eq!(mask_value("Ü", &PhiSensitivity::Medium), "*");
        assert_eq!(mask_value("Üx", &PhiSensitivity::Medium), "Ü***");
    }

    #[test]
    fn masked_v23_identifiers_fit_the_v23_lengths() {
        // PID-3 is 20 characters in v2.3: the assigning authority and type
        // code stay, so the mask no longer grows the field past it.
        for s in crate::samples::all() {
            let anon = anonymize_message(&parse(&s.content));
            let report = crate::validation::validate_hl7_message(&parse(&anon));
            let lens: Vec<_> = report.issues.iter().filter(|i| i.rule_id.starts_with("LEN-PID")).map(|i| i.message.clone()).collect();
            assert!(lens.is_empty(), "{}: {:?}", s.id, lens);
        }
    }

    #[test]
    fn a_plugin_rule_on_obx5_masks_every_obx_once() {
        let msg = parse("MSH|^~\\&|A|B|C|D|20240101||ORU^R01|1|P|2.5\rOBX|1|TX|N||Free text||||||F\rOBX|2|NM|G||5.4||||||F");
        let rules = [extra("OBX", 5, PhiSensitivity::Medium)];
        let out = anonymize_message_with_extra(&msg, &rules);
        assert!(out.contains("|TX|N||F***|") && out.contains("|NM|G||5***|"), "{out}");
        assert_eq!(detect_phi_with_extra(&msg, &rules).len(), 2);
    }

    #[test]
    fn catalogue_size_matches_the_documentation() {
        // README, the landing page, the CLI README and the manual (5
        // languages) quote this number: update them together.
        assert_eq!(builtin_field_count(), 89);
    }

    #[test]
    fn timestamps_with_fractions_and_offsets_keep_a_valid_shape() {
        assert_eq!(masked_timestamp("20260930123045.12-0500").as_deref(), Some("19000101000000.00+0000"));
        assert_eq!(masked_timestamp("202609301230+0100").as_deref(), Some("190001010000+0000"));
        assert_eq!(masked_timestamp("198005").as_deref(), Some("190001"));
        assert_eq!(masked_timestamp("20260930123045.12345"), None, "5 fraction digits: not a TS");
        assert_eq!(masked_timestamp("1980"), None, "a bare year goes to the numeric rule");
        assert_eq!(masked_date_time("1980", 4).as_deref(), Some("1900"), "except in a date field");
        assert_eq!(mask_value("19800515", &PhiSensitivity::Medium), "19000101");

        // The newly covered date fields, filled with full TS values: masked
        // and still valid.
        let msg = parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\r\
PID|1||1^^^H^MR||Doe^Jo||19801231083000.1234+0100|F|||||||||||||||||||||20260930123045.12-0500\r\
NK1|1|Roe^Al|SPO|||||||||||||198002021200-0300\r\
GT1|1||Roe^Al|||||19550505120000.5+0000||||||||||||||||20250101120000.12+0200\r\
IN1|1|P|I|Acme||||||||||||Roe^Al|SEL|197012311159-0800");
        let out = anonymize_message(&msg);
        for v in ["19801231", "20260930", "19800202", "19550505", "20250101", "19701231"] {
            assert!(!out.contains(v), "{v} survived: {out}");
        }
        assert!(out.contains("|19000101000000.0000+0000|"), "{out}");
        let report = crate::validation::validate_hl7_message(&parse(&out));
        let bad: Vec<_> = report.issues.iter().filter(|i| i.rule_id.starts_with("TYPE-")).map(|i| i.message.clone()).collect();
        assert!(bad.is_empty(), "{bad:?}\n{out}");
    }

    #[test]
    fn multibyte_names_and_places_are_masked_without_a_panic() {
        // Byte 8 of each value falls inside a character.
        for v in ["李小龍", "田中太郎", "ヤマダ", "김민준", "Lindström", "Bergström", "Østergård", "Västerås"] {
            let msg = parse(&format!(
                "MSH|^~\\&|A|B|C|D|20240101120000||ADT^A01|MSG1|P|2.5\rPID|1||12345^^^FAC^MR||{v}^Jan||19900515|M|||Via Roma^^{v}\r"
            ));
            let out = anonymize_message(&msg);
            assert!(!out.contains(v), "{v} survived: {out}");
            assert!(!out.contains("19900515"), "{out}");
            for level in [PhiSensitivity::High, PhiSensitivity::Medium, PhiSensitivity::Low] {
                assert!(!mask_value(v, &level).is_empty());
            }
        }
    }

    #[test]
    fn a_big5_message_is_anonymized_birth_date_included() {
        use crate::parser::hl7::charset::{decode_input, encode_output};
        // 四 is A5 7C in Big5: its trail byte is the field separator.
        let text = "MSH|^~\\&|A|B|C|D|20240101120000||ADT^A01|MSG1|P|2.5|||||TWN|BIG-5\rEVN|A01|20240101120000\rPID|1||12345^^^FAC^MR||陳四明^Jan||19900515|M\r";
        let (bytes, _, _) = encoding_rs::BIG5.encode(text);
        let decoded = decode_input(&bytes);
        assert_eq!(decoded.charset.as_deref(), Some("Big5"));
        let out = anonymize_message(&parse(&decoded.text));
        assert!(!out.contains("19900515"), "{out}");
        assert!(!out.contains("陳四明"), "{out}");
        let written = encode_output(&out, decoded.charset.as_deref().unwrap());
        assert!(!written.windows(8).any(|w| w == b"19900515"));
        assert_eq!(decode_input(&written).text, out);
    }

    /// Two patients, the second in a message that declares `*` as its
    /// field separator. Read with the first header's `|`, its segments did
    /// not even split into fields: the second patient was copied in clear
    /// and left out of the list of PHI fields.
    const TWO_SEPARATORS: &str = "MSH|^~\\&|A|B|C|D|20260101||ADT^A01|1|P|2.5\r\
PID|1||111^^^H^MR||ALPHA^ANNA||19800101\r\
MSH*^~\\&*A*B*C*D*20260101**ADT^A01*2*P*2.5\r\
PID*1**222^^^H^MR**BRAVO^BORIS**19900202\r\
NK1*1*CHARLIE^CARL*SPO\r";

    #[test]
    fn each_message_is_masked_with_the_delimiters_its_own_msh_declares() {
        let msg = parse(TWO_SEPARATORS);
        let out = anonymize_message(&msg);
        for value in ["111", "ALPHA", "ANNA", "19800101", "222", "BRAVO", "BORIS", "19900202", "CHARLIE", "CARL"] {
            assert!(!out.contains(value), "{value} left in clear: {out}");
        }
        assert!(out.contains("\rPID|1||000^^^H^MR||REDACTED^REDACTED||19000101\r"), "{out}");
        assert!(out.contains("\rPID*1**000^^^H^MR**REDACTED^REDACTED**19000101\rNK1*1*C***^C****SPO"), "{out}");
        // The dialog lists the second patient's fields too, where they are.
        let found: Vec<_> = detect_phi(&msg).into_iter().map(|p| (p.segment_idx, format!("{}-{}", p.segment_type, p.field_position), p.current_value)).collect();
        assert!(found.contains(&(1, "PID-5".into(), "ALPHA^ANNA".into())), "{found:?}");
        assert!(found.contains(&(3, "PID-5".into(), "BRAVO^BORIS".into())), "{found:?}");
        assert!(found.contains(&(3, "PID-7".into(), "19900202".into())), "{found:?}");
        assert!(found.contains(&(4, "NK1-2".into(), "CHARLIE^CARL".into())), "{found:?}");
        // A masked copy of the file keeps its layout.
        let lf = TWO_SEPARATORS.replace('\r', "\n");
        let kept = anonymize_keeping_layout(&parse(&lf), &[]);
        assert_eq!(kept, out.replace('\r', "\n") + "\n");
        // Other component separators: the masked values keep their shape.
        let dollar = parse("MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1||1^^^H^MR\rMSH|$~\\&|A|B|C|D|1||ADT^A01|2|P|2.5\rPID|1||222$$$H$MR||BRAVO$BORIS");
        assert!(anonymize_message(&dollar).ends_with("\rPID|1||000$$$H$MR||REDACTED$REDACTED"), "{}", anonymize_message(&dollar));
    }

    /// A message logged after a time stamp on its MSH line keeps the log
    /// text as it was, and is masked with its own delimiters.
    #[test]
    fn a_logged_message_keeps_its_log_prefix_and_is_masked() {
        let text = "MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1||111||ALPHA^ANNA\n\
            2026-03-02 10:15:04 INFO Received: MSH*^~\\&*A*B*C*D*1**ADT^A08*2*P*2.5\rPID*1**222**BRAVO^BORIS**19900202\n\
            2026-03-02 10:15:05 INFO response: AA\n";
        let msg = parse(text);
        let out = anonymize_keeping_layout(&msg, &[]);
        assert!(!out.contains("BRAVO") && !out.contains("222") && !out.contains("19900202") && !out.contains("ALPHA"), "{out}");
        assert!(out.contains("\n2026-03-02 10:15:04 INFO Received: MSH*^~\\&*A*B*C*D*1**ADT^A08*2*P*2.5\rPID*1**000**REDACTED^REDACTED**19000101\n"), "{out}");
        assert!(out.ends_with("\n2026-03-02 10:15:05 INFO response: AA\n"), "{out}");
        // A plugin field on MSH reaches the logged header too.
        let rules = [ExtraPhiField { segment: "MSH".into(), field: 4, name: String::new(), sensitivity: PhiSensitivity::High }];
        assert!(anonymize_message_with_extra(&msg, &rules).contains("Received: MSH*^~\\&*A*REDACTED*C*"));
    }

    /// A header that cannot be read declares no components: each PHI
    /// field of its message is masked whole, on the field separator it
    /// does declare. A batch header with delimiters of its own does not
    /// change how the messages after it are read.
    #[test]
    fn messages_with_an_unreadable_or_another_header_are_masked() {
        let bad = parse("MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1||111||ALPHA^ANNA\rMSH*^~\\&&*A*B*C*D*1**ADT^A01*2*P*2.5\rPID*1**222^^^H^MR**BRAVO^BORIS**19900202");
        let out = anonymize_message(&bad);
        assert!(out.ends_with("\rPID*1**REDACTED**REDACTED**19000101"), "{out}");
        assert!(detect_phi(&bad).iter().any(|p| p.segment_idx == 3 && p.field_position == 5), "{:?}", detect_phi(&bad));
        let batch = parse("FHS*^~\\&*LIS\rMSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1||111^^^H^MR||ALPHA^ANNA||19800101\rFTS*1");
        let out = anonymize_message(&batch);
        assert!(out.contains("\rPID|1||000^^^H^MR||REDACTED^REDACTED||19000101\r"), "{out}");
        assert!(out.starts_with("FHS*^~\\&*LIS\r") && out.ends_with("\rFTS*1"), "{out}");
    }

    /// A log rotated in the middle of a message starts with the end of one
    /// whose MSH is not in the text, and a header written `msh|` is not
    /// one to the parser: these segments come before the first header and
    /// must be masked too, whatever their field separator. Log lines and
    /// line ends stay as they were.
    #[test]
    fn segments_before_the_first_header_are_masked() {
        let pipe = Delimiters::default();
        let rotated = "PID|1||111^^^H^MR||ROSSI^MARIO||19800101\rPV1|1|I\r";
        assert_eq!(anonymize_text_before_header(rotated, &pipe, &[]), "PID|1||000^^^H^MR||REDACTED^REDACTED||19000101\rPV1|1|I\r");
        let lower = "msh|^~\\&|A|B|C|D|20260101||ADT^A01|1|P|2.5\r\n  pid|1||111^^^H^MR||ROSSI^MARIO||19800101\r\n";
        assert_eq!(
            anonymize_text_before_header(lower, &pipe, &[]),
            "msh|^~\\&|A|B|C|D|20260101||ADT^A01|1|P|2.5\r\n  pid|1||000^^^H^MR||REDACTED^REDACTED||19000101\r\n"
        );
        // Split on the separator the line uses: the first header's
        // delimiters, the standard ones for `|`, else that one alone.
        let star = Delimiters { field: b'*', ..pipe };
        assert_eq!(anonymize_text_before_header("PID*1**111^^^H^MR**ROSSI^MARIO\n", &star, &[]), "PID*1**000^^^H^MR**REDACTED^REDACTED\n");
        assert_eq!(anonymize_text_before_header("PID|1||111^^^H^MR||ROSSI^MARIO", &star, &[]), "PID|1||000^^^H^MR||REDACTED^REDACTED");
        assert_eq!(anonymize_text_before_header("\x0bPID#1##111^^^H^MR##ROSSI^MARIO##19800101", &pipe, &[]), "\x0bPID#1##REDACTED##REDACTED##19000101");
        // A plugin field, and a lower-case segment.
        let zpi = [ExtraPhiField { segment: "ZPI".into(), field: 2, name: String::new(), sensitivity: PhiSensitivity::High }];
        assert_eq!(anonymize_text_before_header("zpi|1|SECRET\r", &pipe, &zpi), "zpi|1|REDACTED\r");
        // Log text is no segment, and keeps its line ends.
        for log in [
            "INFO  2026-03-02 10:15:01,001 [ADT_IN Source Connector] transformer: Received: ",
            "2026-03-02 10:15:01.001 INFO  [Route 'Lab'] Message 900001 received:\r\n",
            "[2026/03/02] Message 1:\n\n",
            "ERR: connection reset by peer\rWARN|retrying\r",
        ] {
            assert_eq!(anonymize_text_before_header(log, &pipe, &[]), log);
        }
    }

    /// Masking a text of many messages masks each message as it would be
    /// masked alone, in every layout the message list reads.
    #[test]
    fn every_message_of_a_log_is_masked_as_it_is_alone() {
        use crate::parser::hl7::message_list::samples::{sample, Style};
        for style in Style::ALL {
            let s = sample(style, 12, 7);
            // The whole-text parser needs a header first.
            let text = &s.text[["MSH", "FHS"].iter().filter_map(|h| s.text.find(h)).min().unwrap()..];
            let msg = parse(text);
            let out = anonymize_keeping_layout(&msg, &[]);
            let (before, after) = (message_list::boundaries(text.as_bytes()), message_list::boundaries(out.as_bytes()));
            assert_eq!(before.entries.len(), after.entries.len(), "{style:?}");
            for (i, (b, a)) in before.entries.iter().zip(&after.entries).enumerate() {
                let alone = anonymize_keeping_layout(&parse(&text[b.range()]), &[]);
                assert_eq!(&out[a.range()], alone, "{style:?}, message {i}");
            }
            let found = detect_phi(&msg);
            for entry in &before.entries {
                let alone = detect_phi(&parse(&text[entry.range()]));
                let here: Vec<_> = found
                    .iter()
                    .filter(|p| (msg.segments[p.segment_idx].span.end as u32) > entry.start && (msg.segments[p.segment_idx].span.start as u32) < entry.end)
                    .map(|p| (&p.field_name, &p.current_value))
                    .collect();
                assert_eq!(here, alone.iter().map(|p| (&p.field_name, &p.current_value)).collect::<Vec<_>>(), "{style:?}");
            }
        }
    }
}

