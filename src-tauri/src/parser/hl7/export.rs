//! The structured exports of an HL7 v2 message (Tools → Export JSON / CSV
//! in the app, `to-json` in the CLI): one entry per field, in message order.

use serde::ser::{Serialize, SerializeMap, Serializer};

use super::lexer::Hl7Lexer;
use super::message::Hl7Message;
use super::message_list;

/// The fields of one segment as a JSON object whose keys keep the order
/// of the message (MSH-2 before MSH-10): a `serde_json::Map` sorts them as
/// text.
struct Fields<'a>(Vec<(String, &'a str)>);

impl Serialize for Fields<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

#[derive(serde::Serialize)]
struct Segment<'a> {
    segment_type: &'a str,
    position: usize,
    fields: Fields<'a>,
}

#[derive(serde::Serialize)]
struct Root<'a> {
    message_type: &'a str,
    version: &'a str,
    segments: Vec<Segment<'a>>,
}

/// The message as pretty-printed JSON: type, version, then each segment
/// with its fields keyed `SEG-n`, in the order they appear.
///
/// A text that holds several messages (a later MSH line) becomes an array
/// of such documents, one per message, each with the type and version of
/// its own MSH and its segments numbered from 0: merged into one document
/// under the first header, the later messages read as segments of the
/// first. Segments before the first MSH (a batch header) stay with the
/// first message. See [`message_count`].
pub fn to_json(msg: &Hl7Message) -> Result<String, String> {
    let json = match split_messages(msg) {
        None => serde_json::to_string_pretty(&document(msg)),
        Some(messages) => serde_json::to_string_pretty(&messages.iter().map(document).collect::<Vec<_>>()),
    };
    json.map_err(|e| format!("JSON serialization failed: {}", e))
}

/// One message as a JSON document: type, version, segments.
fn document(msg: &Hl7Message) -> Root<'_> {
    let segments = msg
        .segments
        .iter()
        .map(|seg| Segment {
            segment_type: &seg.segment_type,
            position: seg.position,
            fields: Fields(
                seg.fields
                    .iter()
                    .map(|f| (format!("{}-{}", seg.segment_type, f.position), f.span.as_str(&msg.raw)))
                    .collect(),
            ),
        })
        .collect();
    Root { message_type: &msg.message_type, version: &msg.version, segments }
}

/// The messages of a text that holds more than one, each parsed with its
/// own delimiters; `None` for a single message.
///
/// The text is split where the message list finds messages, not on the
/// segments `msg` holds: `msg` was indexed with the first header's
/// delimiters, so a later message that declares another field separator
/// (`MSH*^~\&*…` after `MSH|^~\&|…`) is not even an MSH segment there, and
/// was merged into the first message.
///
/// Each part is a message's own lines, with the batch envelopes around it:
/// those before the first message (FHS, BHS) go with it, the others with
/// the message before them, so the trailers end the last one. Log text
/// between messages, before the first or after the last, and a message's
/// log line or prefix, are no segments of any message: they are left out.
/// A later header that does not parse as one stays with the message
/// before it, as the parser reads it.
pub fn split_messages(msg: &Hl7Message) -> Option<Vec<Hl7Message>> {
    let raw = &msg.raw;
    let found = message_list::boundaries(raw);
    if !found.entries.iter().skip(1).any(|e| !e.bad_header()) {
        return None;
    }
    // The lines of a part, one segment each.
    fn add(part: &mut Vec<u8>, lines: &[u8]) {
        if !part.is_empty() {
            part.push(b'\r');
        }
        part.extend_from_slice(lines);
    }
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let mut before_first = Vec::new();
    let mut others = found.others.iter().peekable();
    for (i, entry) in found.entries.iter().enumerate() {
        while let Some(other) = others.next_if(|o| o.before as usize <= i) {
            if other.is_envelope() {
                add(parts.last_mut().unwrap_or(&mut before_first), &raw[other.range()]);
            }
        }
        if i == 0 {
            parts.push(std::mem::take(&mut before_first));
        } else if !entry.bad_header() {
            parts.push(Vec::new());
        }
        if let Some(part) = parts.last_mut() {
            add(part, &raw[entry.range()]);
        }
    }
    for other in others.filter(|o| o.is_envelope()) {
        if let Some(part) = parts.last_mut() {
            add(part, &raw[other.range()]);
        }
    }
    parts
        .into_iter()
        .map(|part| Hl7Lexer::new().parse(part))
        .collect::<Result<Vec<_>, _>>()
        .ok()
}

/// How many messages the text holds (at least one; a later header that
/// does not parse is not one): more than one makes [`to_json`] an array.
pub fn message_count(msg: &Hl7Message) -> usize {
    split_messages(msg).map_or(1, |m| m.len())
}

/// The message as CSV, one row per field. UTF-8 with a byte order mark,
/// which Excel needs to read accented letters (`Müller`, not `MÃ¼ller`).
pub fn to_csv(msg: &Hl7Message) -> String {
    let mut csv = String::from("\u{FEFF}Segment,Position,Field,Value\n");
    for seg in &msg.segments {
        for field in &seg.fields {
            csv.push_str(&format!(
                "{},{},{},{}\n",
                csv_cell(&seg.segment_type),
                seg.position,
                csv_cell(&format!("{}-{}", seg.segment_type, field.position)),
                csv_cell(field.span.as_str(&msg.raw)),
            ));
        }
    }
    csv
}

/// One CSV cell, quoted, and safe to open in a spreadsheet: a value
/// starting with = + - @ (or a tab or CR) would be read as a formula, so it
/// gets a leading apostrophe, as the batch export does. A plain number
/// (`-2.3`, `+5`) is not a formula and stays a number.
pub fn csv_cell(value: &str) -> String {
    let safe = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) && !is_plain_number(value) {
        format!("'{}", value)
    } else {
        value.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

/// A signed decimal number and nothing else: `-2.3`, `+5`, `-.5`.
pub(crate) fn is_plain_number(value: &str) -> bool {
    let d = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (int, frac) = match d.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (d, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    digits(int) && frac.is_none_or(digits) && (!int.is_empty() || frac.is_some_and(|f| !f.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::hl7::lexer::Hl7Lexer;

    fn parse(text: &str) -> Hl7Message {
        Hl7Lexer::new().parse(text.as_bytes().to_vec()).unwrap()
    }

    #[test]
    fn csv_cells_are_quoted_and_formulas_neutralised() {
        assert_eq!(csv_cell("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(csv_cell("@SUM(1,2)"), "\"'@SUM(1,2)\"");
        assert_eq!(csv_cell("A,B"), "\"A,B\"");
        assert_eq!(csv_cell("Rossi^Mario"), "\"Rossi^Mario\"");
        assert_eq!(csv_cell("-2+3"), "\"'-2+3\"");
        assert_eq!(csv_cell("-"), "\"'-\"");
    }

    #[test]
    fn negative_numbers_stay_numbers() {
        assert_eq!(csv_cell("-2.3"), "\"-2.3\"");
        assert_eq!(csv_cell("+5"), "\"+5\"");
        assert_eq!(csv_cell("-.5"), "\"-.5\"");
        assert_eq!(csv_cell("-1e3"), "\"'-1e3\"");
    }

    #[test]
    fn csv_starts_with_a_bom_and_keeps_accents() {
        let csv = to_csv(&parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1||1||Müller^José"));
        assert!(csv.starts_with("\u{FEFF}Segment,Position,Field,Value\n"));
        assert!(csv.contains("\"Müller^José\""));
    }

    #[test]
    fn json_fields_keep_the_message_order() {
        let json = to_json(&parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5")).unwrap();
        let (two, ten) = (json.find("\"MSH-2\"").unwrap(), json.find("\"MSH-10\"").unwrap());
        assert!(two < ten, "{json}");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["segments"][0]["fields"]["MSH-9"], "ADT^A01");
        assert_eq!(v["message_type"], "ADT^A01");
    }

    /// Two messages in one text were merged into one document under the
    /// first header: the second message's segments read as the first's.
    #[test]
    fn several_messages_become_one_document_each() {
        let msg = parse(
            "FHS|^~\\&\rMSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1\rMSH|^~\\&|A|B|C|D|20240101||ORU^R01|2|P|2.3\rOBX|1\rFTS|2",
        );
        assert_eq!(message_count(&msg), 2);
        let v: serde_json::Value = serde_json::from_str(&to_json(&msg).unwrap()).unwrap();
        let docs = v.as_array().expect("an array of documents");
        assert_eq!(docs.len(), 2);
        assert_eq!((docs[0]["message_type"].as_str(), docs[0]["version"].as_str()), (Some("ADT^A01"), Some("2.5")));
        assert_eq!((docs[1]["message_type"].as_str(), docs[1]["version"].as_str()), (Some("ORU^R01"), Some("2.3")));
        let types = |d: &serde_json::Value| -> Vec<String> {
            d["segments"].as_array().unwrap().iter().map(|s| s["segment_type"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(types(&docs[0]), ["FHS", "MSH", "PID"]);
        assert_eq!(types(&docs[1]), ["MSH", "OBX", "FTS"]);
        // A later header with a field separator of its own was not an MSH
        // segment to the first message's delimiters: the second message
        // was merged into the first. Each message is now read with its own.
        let mixed = parse(
            "MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\r\nPID|1|x\r\nMSH*^~\\&*A*B*C*D*20240101**ORU^R01*2*P*2.3\r\nOBX*1*TX*GLU\r\n",
        );
        assert_eq!(message_count(&mixed), 2);
        let v: serde_json::Value = serde_json::from_str(&to_json(&mixed).unwrap()).unwrap();
        let docs = v.as_array().expect("an array of documents");
        assert_eq!((docs[0]["message_type"].as_str(), docs[0]["version"].as_str()), (Some("ADT^A01"), Some("2.5")));
        assert_eq!((docs[1]["message_type"].as_str(), docs[1]["version"].as_str()), (Some("ORU^R01"), Some("2.3")));
        assert_eq!(types(&docs[0]), ["MSH", "PID"]);
        assert_eq!(types(&docs[1]), ["MSH", "OBX"]);
        assert_eq!(docs[1]["segments"][1]["fields"]["OBX-2"], "TX");
        assert_eq!(docs[1]["segments"][1]["position"], 1, "positions count within each message");
        // One message stays one document, as before.
        let one = parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1");
        assert_eq!(message_count(&one), 1);
        assert!(to_json(&one).unwrap().starts_with('{'));
        // A later line too short to open a message stays with the one before.
        let stray = parse("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1\rMSH|");
        assert_eq!(message_count(&stray), 1);
        assert!(to_json(&stray).unwrap().starts_with('{'));
    }

    /// The documents of a text, and the segment types of each.
    fn documents(msg: &Hl7Message) -> (String, Vec<(String, Vec<String>)>) {
        let json = to_json(msg).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let docs = v
            .as_array()
            .expect("an array of documents")
            .iter()
            .map(|d| {
                let types = d["segments"].as_array().unwrap().iter().map(|s| s["segment_type"].as_str().unwrap().to_string()).collect();
                (d["message_type"].as_str().unwrap().to_string(), types)
            })
            .collect();
        (json, docs)
    }

    /// The parts are those the message list finds: a message logged after
    /// a time stamp on its MSH line is one of its own (it was a segment of
    /// the message before), MLLP frames split as before, and `MSH|` inside
    /// a field opens nothing.
    #[test]
    fn messages_are_split_where_the_message_list_finds_them() {
        let log = parse(
            "MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\nPID|1\n2026-03-02 10:15:04 INFO Received: MSH|^~\\&|A|B|C|D|20240101||ADT^A08|2|P|2.5\nPID|2\n",
        );
        assert_eq!(message_count(&log), 2);
        let (json, docs) = documents(&log);
        assert_eq!(docs[0], ("ADT^A01".to_string(), vec!["MSH".to_string(), "PID".to_string()]), "the prefix is no segment");
        assert_eq!(docs[1], ("ADT^A08".to_string(), vec!["MSH".to_string(), "PID".to_string()]));
        assert!(!json.contains("Received"), "{json}");
        let framed = parse("\u{0B}MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1\r\u{1C}\r\u{0B}MSH|^~\\&|A|B|C|D|1||ORU^R01|2|P|2.3\rOBX|1\r\u{1C}\r");
        let types: Vec<_> = documents(&framed).1.into_iter().map(|(t, _)| t).collect();
        assert_eq!(types, ["ADT^A01", "ORU^R01"]);
        let inside = parse("MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rOBX|1|TX|||MSH|^~\\&|X\rNTE|1");
        assert_eq!(message_count(&inside), 1);
    }

    /// An engine log (Mirth's layout: the message after the log prefix,
    /// the response on a line of its own): the log text between messages
    /// went into the JSON as segments of the message before it. Each
    /// document now holds its message's segments and nothing else.
    #[test]
    fn log_text_between_messages_is_not_exported() {
        let text = "MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|1|P|2.5\rPID|1||1||ROSSI^MARIO\n\
            INFO  2026-03-02 10:15:01,301 [ADT_IN Destination 1] response: AA (1)\n\
            INFO  2026-03-02 10:15:04,010 [ADT_IN Source Connector] transformer: Received: MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|2|P|2.5\rEVN|A08\rPID|1||2||BIANCHI^ANNA\n\
            INFO  2026-03-02 10:15:04,090 [ADT_IN Destination 1] response: AA (2)\n";
        let (json, docs) = documents(&parse(text));
        let types = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(docs, [("ADT^A01".to_string(), types(&["MSH", "PID"])), ("ADT^A08".to_string(), types(&["MSH", "EVN", "PID"]))]);
        assert!(!json.contains("INFO") && !json.contains("response"), "{json}");

        // A whole generated log, its first message without a prefix (the
        // parser needs the text to start with a header).
        use crate::parser::hl7::message_list::samples::{sample, Style};
        let s = sample(Style::Mirth, 40, 4);
        let first = s.text.find("MSH|").unwrap();
        let (json, docs) = documents(&parse(&s.text[first..]));
        assert_eq!(docs.len(), 40);
        for (i, (_, segments)) in docs.iter().enumerate() {
            assert_eq!(segments.len() as u32, s.segments[i], "message {i}");
        }
        assert!(!json.contains("INFO") && !json.contains("Source Connector"));
    }

    /// Text before the first message (after the batch header) is left out
    /// like the text between messages; the envelopes stay where they were:
    /// the headers with the first message, the trailers with the last.
    #[test]
    fn text_before_the_first_message_is_not_exported() {
        let text = "FHS|^~\\&|LAB\rBHS|^~\\&|LAB\rExported by the engine on 2026-03-02\r\
            MSH|^~\\&|A|B|C|D|20240101||ORU^R01|1|P|2.5\rPID|1\rsome log line\r\
            MSH|^~\\&|A|B|C|D|20240101||ORU^R01|2|P|2.5\rOBX|1\rBTS|2\rFTS|1\r";
        let (json, docs) = documents(&parse(text));
        let types = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(docs[0].1, types(&["FHS", "BHS", "MSH", "PID"]));
        assert_eq!(docs[1].1, types(&["MSH", "OBX", "BTS", "FTS"]));
        assert!(!json.contains("Exported") && !json.contains("some log line"), "{json}");
        // A later header that does not parse still stays with the message
        // before it; the log text before it is left out all the same.
        let bad = parse("MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1\rlog line\rMSH|^~\rPID|x\rMSH|^~\\&|A|B|C|D|1||ADT^A08|2|P|2.5\rPID|2");
        let (json, docs) = documents(&bad);
        assert_eq!(docs[0].1, types(&["MSH", "PID", "MSH", "PID"]));
        assert_eq!(docs[1].0, "ADT^A08");
        assert!(!json.contains("log line"), "{json}");
    }
}
