use super::samples::{sample, Style};
use super::*;
use crate::parser::hl7::lexer::Hl7Lexer;

fn list(text: &str) -> MessageList {
    build(text.as_bytes())
}

fn value(l: &MessageList, index: usize, column: Column) -> String {
    l.cell(index, &column).value
}

fn ids(l: &MessageList) -> Vec<String> {
    (0..l.len()).map(|i| value(l, i, Column::ControlId)).collect()
}

/// The rows in file order, as `M<id> <first line>-<last line>` (lines from
/// 1, as the editor shows them), `FHS 1`, `text 4-6 (2)`.
fn rows(l: &MessageList) -> Vec<String> {
    let view = l.view(&Query::default()).unwrap();
    view.iter()
        .map(|r| match r {
            RowRef::Message(i) => {
                let e = &l.entries()[i];
                format!("M{} {}-{}", value(l, i, Column::ControlId), e.line + 1, e.last_line + 1)
            }
            RowRef::Other(j) => {
                let o = &l.others()[j];
                match o.kind {
                    OtherKind::Text => format!("text {}-{} ({})", o.line + 1, o.last_line + 1, o.lines),
                    kind => format!("{kind:?} {}", o.line + 1).to_uppercase(),
                }
            }
        })
        .collect()
}

/// The editor's `splitLines` (`\r\n|\r|\n`).
fn split_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        match rest.find(['\r', '\n']) {
            None => {
                out.push(rest);
                return out;
            }
            Some(p) => {
                out.push(&rest[..p]);
                rest = if rest[p..].starts_with("\r\n") { &rest[p + 2..] } else { &rest[p + 1..] };
            }
        }
    }
}

/// The editor's `segmentLineIndexes` (segment-lines.ts), line for line.
fn segment_line_indexes(lines: &[&str]) -> Vec<u32> {
    let blank = |s: &str| s.chars().all(|c| matches!(c, ' ' | '\t' | '\u{0B}' | '\u{0C}' | '\u{1C}'));
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let line = if out.is_empty() { line.trim_start_matches(['\u{FEFF}', ' ', '\t', '\u{0B}', '\u{0C}', '\u{1C}']) } else { line };
        if !blank(line) {
            out.push(i as u32);
        }
    }
    out
}

const MSH_A: &str = "MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|9001|P|2.5";
const MSH_B: &str = "MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|9002|P|2.5";

/// The engine log of the documentation: a "Received:" line before the
/// first message, a log line between them, and the second message after a
/// log prefix on its own MSH line.
const ENGINE_LOG: &str = "2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:\n\
MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|9001|P|2.5\n\
PID|1||12345^^^OSP^MR||ROSSI^MARIO||19800101|M\n\
2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA\n\
2026-03-02 10:15:04,010 INFO  [ADT_IN] Received: MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|9002|P|2.5\n\
PID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F\n";

#[test]
fn the_engine_log_gives_two_messages_and_a_line_of_text() {
    let l = list(ENGINE_LOG);
    assert_eq!(l.len(), 2);
    assert_eq!(rows(&l), ["M9001 2-3", "text 4-4 (1)", "M9002 5-6"]);
    // Message 1 takes the line before it as its log line.
    assert_eq!(l.log_text(0), "2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:");
    assert_eq!(l.entries()[0].flags & flags::LOG_PREFIX, 0);
    assert_eq!(l.entries()[0].col, 0);
    // Message 2 opens after the prefix on its MSH line.
    let prefix = "2026-03-02 10:15:04,010 INFO  [ADT_IN] Received: ";
    assert_eq!(l.log_text(1), prefix.trim_end());
    assert_ne!(l.entries()[1].flags & flags::LOG_PREFIX, 0);
    assert_eq!(l.entries()[1].col, prefix.len() as u32);
    assert!(l.message_bytes(1).starts_with(MSH_B.as_bytes()));
    assert_eq!(l.text_preview(0).value, "2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA");
    assert!(l.has_log());
    assert_eq!(l.text_rows(), 1);
    assert_eq!(l.envelopes(), 0);
}

#[test]
fn the_default_columns_summarise_each_message() {
    let l = list(ENGINE_LOG);
    let row = |i: usize| -> Vec<String> { Column::DEFAULT.iter().map(|c| l.cell(i, c).value).collect() };
    assert_eq!(row(0), ["1", "2", "20260302101501", "ADT^A01", "9001", "PAS / OSP", "12345", "ROSSI, MARIO", "2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:", ""]);
    assert_eq!(row(1)[..8], ["2", "5", "20260302101504", "ADT^A08", "9002", "PAS / OSP", "67890", "BIANCHI, ANNA"]);
    assert_eq!(value(&l, 0, Column::Receiver), "LIS / LAB");
    assert_eq!(value(&l, 0, Column::Version), "2.5");
    assert_eq!(value(&l, 0, Column::Segments), "2");

    // Escapes resolved; the surname is FN.1; the first repetition of
    // PID-3; one of two names missing; MSH-12 with its components.
    let l = list(
        "MSH|^~\\&|APP^1.2^ISO||RCV|FAC|20260302||ORU^R01^ORU_R01|A\\T\\B|P|2.5.1^ITA\r\
         PID|1||X1^^^H^MR~X2^^^N^SS||DE&VRIES^JAN~ALIAS^A\r\
         PID|2||NOT^^^THE^FIRST||NO^ONE",
    );
    assert_eq!(value(&l, 0, Column::ControlId), "A&B");
    assert_eq!(value(&l, 0, Column::Type), "ORU^R01");
    assert_eq!(value(&l, 0, Column::Sender), "APP");
    assert_eq!(value(&l, 0, Column::Receiver), "RCV / FAC");
    assert_eq!(value(&l, 0, Column::PatientId), "X1");
    assert_eq!(value(&l, 0, Column::Patient), "DE, JAN");
    assert_eq!(value(&l, 0, Column::Version), "2.5.1");
    assert_eq!(value(&l, 0, Column::Log), "");
    // A field path column: the first value and how many more there are.
    let path = |p: &str| Column::Path(p.parse().unwrap());
    assert_eq!(l.cell(0, &path("PID-3.1")), Cell { value: "X1".into(), more: 2, cut: false });
    assert_eq!(l.cell(0, &path("PID-5(2).1")), Cell { value: "ALIAS".into(), more: 0, cut: false });
    assert_eq!(l.cell(0, &path("PID-5.1")), Cell { value: "DE&VRIES".into(), more: 2, cut: false });
    assert_eq!(l.cell(0, &path("OBX-3")), Cell::default());
    // Cells are cut for the table.
    let long = format!("MSH|^~\\&|{}|F|R|F|20260302||ADT^A01|1|P|2.5", "Ä".repeat(200));
    let cell = build(long.as_bytes()).cell(0, &Column::Sender);
    assert!(cell.cut);
    assert_eq!(cell.value.chars().count(), crate::parser::hl7::grid::MAX_CELL_CHARS);
}

#[test]
fn a_batch_file_gives_envelope_rows_that_are_not_messages() {
    let text = "FHS|^~\\&|LAB|HOSP|||20260302||batch.hl7\r\
                BHS|^~\\&|LAB|HOSP|||20260302101500||||B77\r\
                MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302101501||ORU^R01|1|P|2.5\r\
                PID|1||1\r\
                OBX|1|NM|718-7||13.5\r\
                MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302101502||ORU^R01|2|P|2.5\r\
                OBX|1|NM|718-7||12.0\r\
                BTS|2\r\
                FTS|1";
    let l = list(text);
    assert_eq!(l.len(), 2, "envelopes are not messages");
    assert_eq!(rows(&l), ["FHS 1", "BHS 2", "M1 3-5", "M2 6-7", "BTS 8", "FTS 9"]);
    assert_eq!(l.envelopes(), 4);
    assert_eq!(l.envelope_fields(0), EnvelopeFields { date: "20260302".into(), ..Default::default() });
    assert_eq!(l.envelope_fields(1), EnvelopeFields { date: "20260302101500".into(), batch_id: "B77".into(), count: String::new() });
    assert_eq!(l.envelope_fields(2).count, "2");
    assert_eq!(l.envelope_fields(3).count, "1");
    // The messages end at their last segment: no BTS or FTS in them.
    assert!(l.message_bytes(1).ends_with(b"OBX|1|NM|718-7||12.0"));
    assert!(!l.has_log());
}

/// An MLLP capture: frames back to back, the end block on a line of its
/// own or glued to the next start block, with any line ending.
#[test]
fn mllp_frames_split_the_same_with_any_line_ending() {
    let frames = format!(
        "\u{0B}{MSH_A}\rPID|1||1\r\u{1C}\r\u{0B}{MSH_B}\rPID|1||2\r\u{1C}\u{0B}MSH|^~\\&|A|B|C|D|20260302||ACK|9003|P|2.5\rMSA|AA|9002\u{1C}\r"
    );
    for eol in ["\r", "\n", "\r\n"] {
        let text = frames.replace('\r', eol);
        let l = list(&text);
        assert_eq!(ids(&l), ["9001", "9002", "9003"], "{eol:?}");
        assert!(l.others().is_empty(), "{eol:?}: {:?}", rows(&l));
        for (i, e) in l.entries().iter().enumerate() {
            assert_eq!(e.segments, 2);
            let bytes = l.message_bytes(i);
            assert!(bytes.starts_with(b"MSH|") && !bytes.ends_with(b"\x1C"), "{eol:?} {i}");
        }
        assert_eq!(l.entries()[0].col, 1, "past the start block");
        assert_eq!((l.entries()[2].line, l.entries()[2].last_line), (5, 6));
    }
}

#[test]
fn an_msh_line_opens_a_message_past_blanks_and_frame_bytes() {
    let l = list(&format!("{MSH_A}\rPID|1\r  {MSH_B}\r\u{0C}\tMSH|^~\\&|A|B|C|D|1||ACK|9003|P|2.5"));
    assert_eq!(ids(&l), ["9001", "9002", "9003"]);
    assert_eq!(l.entries()[1].col, 2);
    assert!(l.message_bytes(1).starts_with(b"MSH|"));
}

#[test]
fn msh_after_a_log_prefix_needs_a_separator_before_it_and_a_valid_declaration() {
    let l = list(&format!(
        "{MSH_A}\r\
         ID:MSH|^~\\&|A|B|C|D|1||ACK|9002|P|2.5\r\
         xMSH|^~\\&|A|B|C|D|1||ACK|NO1|P|2.5\r\
         note MSH|^~ not a header\r\
         [x]msh|^~\\&|A|B|C|D|1||ACK|NO2|P|2.5\r\
         <MSH|^~\\&|A|B|C|D|1||ACK|9003|P|2.5"
    ));
    assert_eq!(ids(&l), ["9001", "9002", "9003"]);
    assert_eq!(l.log_text(1), "ID:");
    assert_eq!(rows(&l), ["M9001 1-1", "M9002 2-2", "text 3-5 (3)", "M9003 6-6"]);
}

/// "MSH|" inside a field of a segment is a value, not a message.
#[test]
fn msh_inside_a_segment_opens_nothing() {
    let l = list(&format!("{MSH_A}\rOBX|1|TX|||copy of MSH|^~\\&|X|Y|Z|W|1||ADT^A01|NO|P|2.5\rNTE|1"));
    assert_eq!(ids(&l), ["9001"]);
    assert_eq!(l.entries()[0].segments, 3);
}

#[test]
fn lower_case_msh_is_no_header() {
    let l = list(&format!("msh|^~\\&|A|B|C|D|1||ACK|NO|P|2.5\r{MSH_A}\rmsh|^~\\&|A|B|C|D|1||ACK|NO|P|2.5"));
    assert_eq!(ids(&l), ["9001"]);
    // Before the message, the line is its log line; after, it is in it
    // (a line in a message that is not a segment stays, as it parses).
    assert_eq!(l.log_text(0), "msh|^~\\&|A|B|C|D|1||ACK|NO|P|2.5");
    assert_eq!(rows(&l), ["M9001 2-2", "text 3-3 (1)"]);
}

/// A message runs to its last segment: a line that is not a segment in
/// between stays in it, lines after it are text.
#[test]
fn a_message_ends_at_its_last_segment() {
    let l = list(&format!(
        "{MSH_A}\rPID|1\rthis line wrapped\rOBX|1\r\rtrailing words\rmore trailing\r\r{MSH_B}\rPID|2\rtail"
    ));
    assert_eq!(rows(&l), ["M9001 1-4", "text 6-6 (1)", "M9002 9-10", "text 11-11 (1)"]);
    assert_eq!(l.entries()[0].segments, 4, "the wrapped line is a segment to the parser");
    assert!(l.message_bytes(0).ends_with(b"OBX|1"));
    assert_eq!(l.log_text(1), "more trailing");
    assert_eq!(l.text_preview(1).value, "tail");
}

/// Text before a message: its last line is the message's log line, the
/// rest one text row; text before an envelope is text.
#[test]
fn text_before_a_message_or_an_envelope() {
    let l = list(&format!("first\r\rsecond\r  third  \r{MSH_A}\rgarbage\rFHS|^~\\&|A\r{MSH_B}"));
    assert_eq!(rows(&l), ["text 1-3 (2)", "M9001 5-5", "text 6-6 (1)", "FHS 7", "M9002 8-8"]);
    assert_eq!(l.log_text(0), "third");
    assert_eq!(l.text_preview(0).value, "first");
    assert_eq!(l.log_text(1), "", "an envelope is no log line");
    // A text that holds no message.
    let none = list("just\rsome text\r");
    assert!(none.is_empty());
    assert_eq!(rows(&none), ["text 1-2 (2)"]);
}

/// A header whose declaration the parser refuses still opens a message,
/// flagged and with empty columns: it used to be merged into the one before.
#[test]
fn an_unreadable_header_opens_a_flagged_message() {
    for (header, why) in [
        ("MSH|^~", "too short"),
        ("MSH|^\t\\&|A|B", "a tab"),
        ("MSH|^^\\&|A|B", "both the component separator and the repetition separator"),
        ("MSH|", "too short"),
        ("MSH", "too short"),
        ("MSH \t", "a space"),
    ] {
        let l = list(&format!("{MSH_A}\rPID|1\r{header}\rPID|2\rOBX|1"));
        assert_eq!(l.len(), 2, "{header}");
        let bad = &l.entries()[1];
        assert!(bad.bad_header() && !l.entries()[0].bad_header(), "{header}");
        assert_eq!((bad.line, bad.last_line, bad.segments), (2, 4, 3), "{header}");
        assert!(l.bad_header_reason(1).unwrap().contains(why), "{header}: {:?}", l.bad_header_reason(1));
        assert_eq!(l.bad_header_reason(0), None);
        assert_eq!(value(&l, 1, Column::Type), "");
        assert_eq!(value(&l, 1, Column::ControlId), "");
        assert_eq!(l.entries()[1].flags & flags::PROBLEMS, flags::BAD_HEADER);
    }
}

/// `MSH` alone on its line is the header of a message that cannot be read,
/// as `MSH|` is: the next patient's segments after it used to be merged
/// into the message before, which then showed one patient where there are
/// two (and the converter made one Bundle of them).
#[test]
fn a_bare_msh_opens_a_message_of_its_own() {
    let first = "MSH|^~\\&|A|B|C|D|20240101120000+0100||ADT^A04|M1|P|2.5\rPID|1||1^^^H^MR||Rossi^Mario";
    for (bare, after) in [("MSH", "\r"), ("MSH", "\r\n"), ("  MSH  ", "\n"), ("\u{0B}MSH\u{1C}", "\r")] {
        let text = format!("{first}\r{bare}{after}PID|1||2^^^H^MR||Bianchi{after}");
        let l = list(&text);
        assert_eq!(l.len(), 2, "{bare:?}");
        assert_eq!(l.message_bytes(0), first.as_bytes(), "{bare:?}");
        assert_eq!(value(&l, 0, Column::Patient), "Rossi, Mario", "{bare:?}");
        let second = &l.entries()[1];
        assert!(second.bad_header(), "{bare:?}");
        assert_eq!((second.line, second.last_line, second.segments), (2, 3, 2), "{bare:?}");
        assert!(l.bad_header_reason(1).is_some(), "{bare:?}");
        assert!(several_messages(text.as_bytes()), "{bare:?}");
    }
    // At the end of the text, with no line ending after it.
    let last = list(&format!("{first}\rMSH"));
    assert_eq!(last.len(), 2);
    assert!(last.entries()[1].bad_header());
    assert!(several_messages(format!("{first}\rMSH").as_bytes()));
    // A text that starts with one is read from its header, as with `MSH|`.
    for text in ["MSH", "MSH\rPID|1", "\r\nMSH  \r\nPID|1"] {
        assert!(starts_with_header(text.as_bytes()), "{text:?}");
    }
    // A word after it is no header: "MSH received" is log text.
    let log = list(&format!("{first}\rMSH received\rPID|1||2"));
    assert_eq!(log.len(), 1);
}

/// Each message is read with the delimiters its own MSH declares.
#[test]
fn each_message_is_read_with_its_own_delimiters() {
    let l = list(&format!("{MSH_A}\r\nPID|1|x\r\nMSH*^~\\&*A*B*C*D*20240101**ORU^R01*2*P*2.3\r\nOBX*1*TX*GLU\r\nPID|1|not a segment here\r\n"));
    assert_eq!(ids(&l), ["9001", "2"]);
    assert_eq!(l.entries()[1].delimiters, *b"*^~\\&");
    assert_eq!(value(&l, 1, Column::Type), "ORU^R01");
    assert_eq!(value(&l, 1, Column::Version), "2.3");
    assert_eq!(rows(&l), ["M9001 1-2", "M2 3-4", "text 5-5 (1)"]);
    let obx: FieldPath = "OBX-3".parse().unwrap();
    assert_eq!(l.cell(1, &Column::Path(obx)).value, "GLU");
}

/// Only messages count: envelopes, text and log lines do not.
#[test]
fn only_messages_count() {
    let s = sample(Style::Batch, 250, 7);
    let l = build(s.text.as_bytes());
    assert_eq!(l.len(), 250);
    assert_eq!(l.envelopes(), 2 + 3 * 2, "FHS, FTS and three batches");
    assert_eq!(l.view(&Query::default()).unwrap().messages(), 250);
}

/// The text is decoded with one charset: a message whose MSH-18 names
/// another is flagged.
#[test]
fn a_message_declaring_another_charset_is_flagged() {
    let msg = |id: &str, charset: &str| format!("MSH|^~\\&|A|B|C|D|20260302||ADT^A01|{id}|P|2.5|||||ITA|{charset}\rPID|1\r");
    let problems = |text: &str| build(text.as_bytes()).entries().iter().map(|e| e.flags & flags::OTHER_CHARSET != 0).collect::<Vec<_>>();
    let text = [msg("1", "8859/1"), msg("2", "ISO-8859-1"), msg("3", "UNICODE UTF-8"), msg("4", ""), msg("5", "ASCII")].concat();
    assert_eq!(problems(&text), [false, false, true, false, false]);
    // The first line starting with MSH names the charset, as when decoding;
    // with none (an MLLP capture, a log), the first message does.
    let framed = format!("\u{0B}{}\u{1C}\r\u{0B}{}\u{1C}\r", msg("1", "UNICODE UTF-8"), msg("2", "8859/1"));
    assert_eq!(problems(&framed), [false, true]);
    // No MSH-18 in the first header: the text was read as UTF-8.
    let text = [msg("1", ""), msg("2", "UNICODE UTF-8"), msg("3", "8859/15")].concat();
    assert_eq!(problems(&text), [false, false, true]);
    let l = build(text.as_bytes());
    assert_eq!(l.entries()[2].flags & flags::PROBLEMS, flags::OTHER_CHARSET);
}

/// Lines are numbered as in the editor (`splitLines`): CR, LF and CR LF
/// each end one, mixed in one text too; a byte-order mark is not a column.
#[test]
fn lines_are_numbered_as_in_the_editor() {
    let text = format!("\u{FEFF}{MSH_A}\r\nPID|1\rOBX|1\n{MSH_B}\r\n\r\nPID|2\r\n\n");
    let l = list(&text);
    let spans: Vec<_> = l.entries().iter().map(|e| (e.line, e.last_line, e.col)).collect();
    assert_eq!(spans, [(0, 2, 0), (3, 5, 0)]);
    let lines = split_lines(&text);
    for (i, e) in l.entries().iter().enumerate() {
        let start = lines[e.line as usize].trim_start_matches('\u{FEFF}');
        assert!(start.starts_with("MSH|"), "{i}");
        assert!(lines[e.last_line as usize].starts_with("PID|") || lines[e.last_line as usize].starts_with("OBX|"));
    }
    assert_eq!(l.line_map(), (vec![0, 3], vec![2, 5]));
    assert_eq!(l.message_at_line(1), Some(0));
    assert_eq!(l.message_at_line(4), Some(1));
    assert_eq!(l.message_at_line(6), None);
    let gap = list(&format!("{MSH_A}\rtext\rmore\r{MSH_B}"));
    assert_eq!(gap.message_at_line(1), None, "text between messages is in none");
    assert_eq!(gap.message_at_line(3), Some(1));
}

/// The message read for the caret: the one it is in; between two, the
/// next; past the last, the last. Columns come with the line map.
#[test]
fn the_caret_reads_its_message_or_the_next() {
    let l = list(&format!("log\r{MSH_A}\rPID|1\rtext\rmore\rRcvd: {MSH_B}\rPID|2\rafter\r"));
    let picks: Vec<_> = (0..9).map(|line| l.message_for_line(line)).collect();
    assert_eq!(picks, [Some(0), Some(0), Some(0), Some(1), Some(1), Some(1), Some(1), Some(1), Some(1)]);
    assert_eq!(l.columns(), [0, 6]);
    assert_eq!(build(b"").message_for_line(0), None);
}

/// Whether the parser can read a text as a whole: it starts with a header,
/// past what the parser skips; a log's first line, or `msh|`, is none.
#[test]
fn a_text_starts_with_a_header_past_what_the_parser_skips() {
    for yes in ["MSH|^~\\&|A", "\u{FEFF}\r\n  MSH|^", "\u{0B}MSH|^", "FHS|^~", "BHS|^~", "MSH|^~", "MSH*^~"] {
        assert!(starts_with_header(yes.as_bytes()), "{yes:?}");
    }
    for no in ["", "2026-03-02 Received:\nMSH|^~\\&|", "msh|^~", "MSHX|", "MSH ^~", "BTS|1", "PID|1"] {
        assert!(!starts_with_header(no.as_bytes()), "{no:?}");
    }
}

/// Where the parser can read a log from: its first header, past the log
/// text before it, as the list finds it.
#[test]
fn a_log_is_read_from_its_first_header() {
    fn at(text: &str) -> Option<&str> {
        first_header(text.as_bytes()).map(|i| &text[i..])
    }
    assert_eq!(at("MSH|^~\\&|A\rPID|1"), Some("MSH|^~\\&|A\rPID|1"));
    assert_eq!(at("2026-03-02 INFO Received: MSH|^~\\&|A\rPID|1\n"), Some("MSH|^~\\&|A\rPID|1\n"));
    assert_eq!(at("[2026/03/02] Message 1:\nMSH|^~\\&|A\nPID|1\n"), Some("MSH|^~\\&|A\nPID|1\n"));
    assert_eq!(at("Exported by the engine\rFHS|^~\\&|LAB\rMSH|^~\\&|A\r"), Some("FHS|^~\\&|LAB\rMSH|^~\\&|A\r"));
    assert_eq!(at("no message here\nPID|1"), None);
    for style in Style::ALL {
        let s = sample(style, 3, 1);
        let from = first_header(s.text.as_bytes()).unwrap();
        let msg = Hl7Lexer::new().parse(s.text.as_bytes()[from..].to_vec()).unwrap();
        assert!(["MSH", "FHS"].contains(&msg.segments[0].segment_type.as_str()), "{style:?}");
    }
}

/// The column of a message after a prefix counts UTF-16 units, as the
/// editor does: an accented letter is one, an emoji two.
#[test]
fn the_column_after_a_prefix_counts_utf16_units() {
    let prefix = "Ricevuto è 😀 → ";
    let l = list(&format!("{MSH_A}\r{prefix}{MSH_B}\rPID|1"));
    assert_eq!(l.entries()[1].col, prefix.encode_utf16().count() as u32);
    assert_eq!(l.log_text(1), prefix.trim_end());
}

#[test]
fn blank_lines_and_lone_frame_bytes_are_nothing() {
    let l = list(&format!("\r\n  \r\u{1C}\r\u{0B}\r{MSH_A}\r\r \t\rPID|1\r\u{1C}\r\r"));
    assert_eq!(rows(&l), ["M9001 5-8"]);
    assert_eq!(l.entries()[0].segments, 2);
    assert_eq!(l.entries()[0].seg_ordinal, 0);
}

/// Mode A selects a message's tree node by its segment ordinal: the
/// whole-text parse must make that segment of its MSH line.
#[test]
fn each_msh_line_is_the_segment_the_whole_parse_gives_it() {
    let text = format!(
        "\u{FEFF}\r\n{MSH_A}\r\nPID|1\r\n\r\n\u{0B}{MSH_B}\rPID|2\r\u{1C}\r\nlog line\nINFO Received: MSH|^~\\&|A|B|C|D|1||ACK|9003|P|2.5\nMSA|AA\n\nfree text\n{MSH_A}\n"
    );
    let l = list(&text);
    assert_eq!(l.len(), 4);
    let whole = Hl7Lexer::new().parse(text.clone().into_bytes()).unwrap();
    for (i, e) in l.entries().iter().enumerate() {
        let segment = &whole.segments[e.seg_ordinal as usize];
        if e.flags & flags::LOG_PREFIX == 0 {
            assert_eq!(segment.span.start, e.start as usize, "message {i}");
        } else {
            assert!(segment.span.start < e.start as usize && e.start as usize <= segment.span.end, "message {i}");
        }
        assert_eq!(&segment.segment_type[segment.segment_type.len() - 3..], "MSH", "message {i}");
    }
}

/// Mode B navigates within the current message by `segment_lines`: it
/// must match the editor's own helper on the message's text, and the
/// parser's segments.
#[test]
fn segment_lines_match_the_editor_and_the_parser() {
    for style in Style::ALL {
        let s = sample(style, 40, 3);
        let l = build(s.text.as_bytes());
        for i in 0..l.len() {
            let text = std::str::from_utf8(l.message_bytes(i)).unwrap();
            let expected = segment_line_indexes(&split_lines(text));
            assert_eq!(l.segment_lines(i), expected, "{style:?} {i}");
            let parsed = Hl7Lexer::new().parse(text.as_bytes().to_vec()).unwrap();
            assert_eq!(parsed.segments.len(), expected.len(), "{style:?} {i}");
            assert_eq!(l.entries()[i].segments as usize, expected.len(), "{style:?} {i}");
            assert_eq!(*expected.last().unwrap(), l.entries()[i].last_line - l.entries()[i].line);
        }
    }
}

/// The shapes engines write: every message found, in order, each one
/// parsing alone into the segments it was written with.
#[test]
fn engine_files_split_into_their_messages() {
    for style in Style::ALL {
        let s = sample(style, 60, 11);
        let l = build(s.text.as_bytes());
        assert_eq!(ids(&l), s.ids, "{style:?}");
        assert_eq!(l.has_log(), style.has_log(), "{style:?}");
        assert!(l.entries().iter().all(|e| e.flags & flags::PROBLEMS == 0), "{style:?}");
        for (i, e) in l.entries().iter().enumerate() {
            assert_eq!(e.segments, s.segments[i], "{style:?} {i}");
            let parsed = Hl7Lexer::new().parse(l.message_bytes(i).to_vec()).unwrap();
            assert_eq!(parsed.segments.len() as u32, s.segments[i], "{style:?} {i}");
            assert_eq!(parsed.segments[0].segment_type, "MSH");
        }
        match style {
            Style::Mirth => {
                assert!(l.entries().iter().all(|e| e.flags & flags::LOG_PREFIX != 0));
                assert!(l.log_text(0).starts_with("INFO  2026-03-02 08:00:07,001 [ADT_IN Source Connector]"), "{}", l.log_text(0));
                assert_eq!(l.text_rows(), 30, "a response line after every second message");
            }
            Style::Rhapsody | Style::Iguana => {
                assert!(l.entries().iter().all(|e| !e.log.is_empty() && e.flags & flags::LOG_PREFIX == 0), "{style:?}");
            }
            _ => {}
        }
        if style == Style::Iguana {
            assert!(l.log_text(1).starts_with("[2026/03/02 "), "{}", l.log_text(1));
            assert_eq!(l.text_rows(), 60, "the separator after each message");
        }
    }
}

#[test]
fn the_index_holds_no_spare_room() {
    let s = sample(Style::Iguana, 300, 5);
    let l = build(s.text.as_bytes());
    assert_eq!(l.entries.capacity(), l.entries.len());
    assert_eq!(l.others.capacity(), l.others.len());
    let view = l.view(&Query { text: "glucose".into(), ..Default::default() }).unwrap();
    assert_eq!(view.capacity(), view.len());
    // About 130 bytes a message: 6 MB for 50,000.
    assert!(std::mem::size_of::<Entry>() <= 128, "{}", std::mem::size_of::<Entry>());
}

/// The list keeps its own copy of the text: a later edit does not change
/// what it describes; the edited text makes another list.
#[test]
fn a_list_describes_the_text_it_was_built_from() {
    let mut text = format!("{MSH_A}\rPID|1\r{MSH_B}\rPID|2").into_bytes();
    let l = build(&text);
    let at = text.windows(4).position(|w| w == b"9002").unwrap();
    text[at..at + 4].copy_from_slice(b"9999");
    assert_eq!(ids(&l), ["9001", "9002"]);
    assert_eq!(l.message_bytes(1), format!("{MSH_B}\rPID|2").as_bytes());
    assert_eq!(ids(&build(&text)), ["9001", "9999"]);
}

// --- Queries -------------------------------------------------------------

/// Five messages to filter: repetitions, components, subcomponents,
/// escapes, dates with and without a zone, numbers, versions.
const FIVE: &str = "MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302101501+0100||ORU^R01^ORU_R01|M1|P|2.5\r\
PID|1||111^^^H&1.2.3&ISO^MR~222^^^N^SS||ROSSI^MARIO||19800101|M\r\
OBX|1|NM|718-7^Hemoglobin^LN||13.5|g/dL\r\
OBX|2|NM|2345-7^Glucose^LN||100|mg/dL\r\
OBX|3|SN|777-3^Platelets^LN||<^20\r\
NTE|1||O\\T\\BRIEN\r\
ZXT|1|42\r\
MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260303080000||ADT^A01|M2|P|2.5\r\
PID|1||333^^^H^MR||bianchi^ANNA||19750505|F\r\
MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302235959||ORU^R01|M3|P|2.7\r\
OBX|1|NM|718-7^Hemoglobin^LN||9|g/dL\r\
ZXT|1|7\r\
MSH|^~\\&|LAB|HOSP|EHR|CLIN|||ACK|M4|P|2.5\r\
MSA|AA|M1\r\
MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260301||ORU^R01|M5|P|2.3\r\
OBX|1|SN|777-3^Platelets^LN||^150\r";

fn found(l: &MessageList, query: &Query) -> Vec<String> {
    let view = l.view(query).unwrap();
    view.iter()
        .map(|r| match r {
            RowRef::Message(i) => value(l, i, Column::ControlId),
            RowRef::Other(_) => panic!("only messages when filtered or sorted"),
        })
        .collect()
}

fn filter(l: &MessageList, conditions: &[&str]) -> Vec<String> {
    let conditions = conditions.iter().map(|c| c.parse().unwrap()).collect();
    found(l, &Query { conditions, ..Default::default() })
}

#[test]
fn paths_read_and_print_the_tree_notation() {
    for (text, printed) in [
        ("PID-8", "PID-8"),
        ("PID-3(2).1", "PID-3(2).1"),
        ("msh-9.1", "MSH-9.1"),
        (" OBX-3.1 ", "OBX-3.1"),
        ("PID-5.1.1", "PID-5.1.1"),
        ("ZX1-12(3)", "ZX1-12(3)"),
    ] {
        let path: FieldPath = text.parse().unwrap();
        assert_eq!(path.to_string(), printed);
    }
    let p: FieldPath = "PID-3(2).4.2".parse().unwrap();
    assert_eq!((p.segment(), p.field, p.repetition, p.component, p.subcomponent), ("PID", 3, Some(2), Some(4), Some(2)));
    for bad in ["", "PID", "PID-", "PID-0", "PID-3(0)", "PID-3.", "PID-3..1", "PID-3(2", "1ID-3", "PI-3", "PIDX-3", "PID-3.1.1.1", "PID-x", "PID 3"] {
        assert!(bad.parse::<FieldPath>().is_err(), "{bad}");
    }
    assert!("PID-x".parse::<FieldPath>().unwrap_err().contains("PID-3(2).1"));
}

#[test]
fn conditions_have_a_text_form_that_reads_back() {
    for (text, printed) in [
        ("PID-8 = F", "PID-8 = F"),
        ("PID-8=F", "PID-8 = F"),
        ("MSH-9 ^= ORU", "MSH-9 ^= ORU"),
        ("OBX-3 ~ 718-7", "OBX-3 ~ 718-7"),
        ("OBX-3 !~ 718-7", "OBX-3 !~ 718-7"),
        ("PID-8 != F", "PID-8 != F"),
        ("MSH-9.1 in ADT,ORU", "MSH-9.1 in ADT,ORU"),
        ("PID-19 = \"\"", "PID-19 = \"\""),
        ("PID-19 != \"\"", "PID-19 != \"\""),
        ("PID-19 =", "PID-19 = \"\""),
        ("MSH-7 <= 20260302", "MSH-7 <= 20260302"),
        ("OBX-5 > 5", "OBX-5 > 5"),
        ("PID-5 = ROSSI MARIO", "PID-5 = ROSSI MARIO"),
        ("NTE-3 = \" padded \"", "NTE-3 = \" padded \""),
        ("NTE-3 = \"say \"\"hi\"\"\"", "NTE-3 = say \"hi\""),
    ] {
        let c: Condition = text.parse().unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(c.to_string(), printed, "{text}");
        assert_eq!(c.to_string().parse::<Condition>().unwrap(), c, "{text}");
    }
    assert_eq!("PID-19 = \"\"".parse::<Condition>().unwrap().op, Op::Empty);
    assert_eq!("PID-19 != \"\"".parse::<Condition>().unwrap().op, Op::NotEmpty);
    assert_eq!("NTE-3 = \"say \"\"hi\"\"\"".parse::<Condition>().unwrap().value, "say \"hi\"");
    assert!("PID-8 F".parse::<Condition>().unwrap_err().contains("no operator"));
    assert!("PID-8 inF".parse::<Condition>().is_err());
    assert!("PIDX-8 = F".parse::<Condition>().is_err());
    // The frontend sends conditions as JSON.
    let c: Condition = serde_json::from_str(r#"{"path":"pid-3(2).1","op":"notContains","value":"x","case_sensitive":true}"#).unwrap();
    assert_eq!(c.to_string(), "PID-3(2).1 [Aa] !~ x");
    assert!(c.case_sensitive);
    let q: Query = serde_json::from_str(r#"{"conditions":[{"path":"PID-8","op":"eq","value":"F"}],"sort":{"column":"date","descending":true}}"#).unwrap();
    assert_eq!(q.sort.as_ref().map(|s| s.column.clone()), Some(Column::DateTime));
    let path_column: Column = serde_json::from_str("\"OBR-4.2\"").unwrap();
    assert_eq!(serde_json::to_string(&path_column).unwrap(), "\"OBR-4.2\"");
    assert!(serde_json::from_str::<Condition>(r#"{"path":"bad","op":"eq"}"#).is_err());
}

/// Case that counts is written between the field and the operator, so the
/// value stays free text: `[Aa]` after the operator is part of the value.
#[test]
fn the_text_form_says_when_case_counts() {
    for (text, printed, case_sensitive) in [
        ("PID-5.1 [Aa] = ROSSI", "PID-5.1 [Aa] = ROSSI", true),
        ("PID-5.1 [aa]=ROSSI", "PID-5.1 [Aa] = ROSSI", true),
        ("pid-5.1   [AA]   ~ \" ro \"", "PID-5.1 [Aa] ~ \" ro \"", true),
        ("MSH-9.1 [Aa] in ADT,ORU", "MSH-9.1 [Aa] in ADT,ORU", true),
        ("MSH-7 [Aa] <= 2026", "MSH-7 [Aa] <= 2026", true),
        ("PID-5.1 = [Aa] ROSSI", "PID-5.1 = [Aa] ROSSI", false),
        ("PID-5.1 = ROSSI [Aa]", "PID-5.1 = ROSSI [Aa]", false),
    ] {
        let c: Condition = text.parse().unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!((c.to_string().as_str(), c.case_sensitive), (printed, case_sensitive), "{text}");
        assert_eq!(c.to_string().parse::<Condition>().unwrap(), c, "{text}");
    }
    assert_eq!("PID-5.1 = [Aa] ROSSI".parse::<Condition>().unwrap().value, "[Aa] ROSSI");
    assert!("PID-5.1 [Aa]".parse::<Condition>().unwrap_err().contains("no operator"));
    assert!("PID-5.1[Aa] = x".parse::<Condition>().is_err(), "the flag stands apart from the field");
    let c: Condition = serde_json::from_str(r#"{"path":"PID-5.1","op":"startsWith","value":"BIAN","case_sensitive":true}"#).unwrap();
    assert_eq!(c.to_string(), "PID-5.1 [Aa] ^= BIAN");
    // What the text says is what the filter does.
    let l = list(FIVE);
    assert_eq!(filter(&l, &["PID-5.1 [Aa] = rossi"]), Vec::<String>::new());
    assert_eq!(filter(&l, &["PID-5.1 [Aa] = ROSSI"]), ["M1"]);
    assert_eq!(filter(&l, &["PID-5.1 = rossi"]), ["M1"]);
}

/// A message that declares other separators than `^~\&` (component `#`,
/// repetition `$`, subcomponent `@`), between two that do not.
const OWN_SEPARATORS: &str = "MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302||ORU^R01|S0|P|2.5\r\
PID|1||333^^^H^MR||ROSSI^MARIO||19800101|M\r\
MSH|#$\\@|LAB|HOSP|EHR|CLIN|20260302||ORU#R01#ORU_R01|S1|P|2.5\r\
PID|1||111###H@1.2.3@ISO#MR$222###N#SS||VERDI#LUCA||19700303|M\r\
OBX|1|ST|718-7#Hemoglobin#LN||A^B\r\
MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302||ORU^R01^ORU_R01|S2|P|2.5\r";

/// A value searched is written with `^`, `~` and `&`: in a message that
/// declares other separators they stand for its own, so one filter finds
/// the same values in every message. MSH-1 and MSH-2 are as written.
#[test]
fn a_value_searched_is_written_with_the_usual_separators() {
    let l = list(OWN_SEPARATORS);
    assert_eq!(filter(&l, &["MSH-9 ^= ORU^R01"]), ["S0", "S1", "S2"]);
    assert_eq!(filter(&l, &["MSH-9 = ORU^R01^ORU_R01"]), ["S1", "S2"]);
    assert_eq!(filter(&l, &["MSH-9 != ORU^R01^ORU_R01"]), ["S0"]);
    assert_eq!(filter(&l, &["MSH-9.2 = R01"]), ["S0", "S1", "S2"], "a component path needs no separator");
    assert_eq!(filter(&l, &["PID-3 ~ H&1.2.3"]), ["S1"]);
    assert_eq!(filter(&l, &["PID-3 in 222^^^N^SS, 999"]), ["S1"], "the second repetition");
    assert_eq!(filter(&l, &["PID-5 = verdi^luca"]), ["S1"]);
    assert_eq!(filter(&l, &["PID-5 >= VERDI^L"]), ["S1"], "a range compared as text, with the message's separators");
    assert_eq!(filter(&l, &["MSH-2 = #$\\@"]), ["S1"], "the declaration as written");
    assert_eq!(filter(&l, &["MSH-2 = ^~\\&"]), ["S0", "S2"]);
    assert_eq!(filter(&l, &["MSH-1 = |"]), ["S0", "S1", "S2"]);
    // In that message ^ is the component separator: a ^ it holds as data
    // cannot be searched for.
    assert_eq!(filter(&l, &["OBX-5 = A^B"]), Vec::<String>::new());
    assert_eq!(filter(&l, &["OBX-5 = A"]), Vec::<String>::new());
}

/// `=` is the whole value; `^=` a prefix; a component path its part.
#[test]
fn equals_compares_the_whole_value() {
    let l = list(FIVE);
    assert_eq!(filter(&l, &["MSH-9 = ORU^R01"]), ["M3", "M5"]);
    assert_eq!(filter(&l, &["MSH-9 ^= ORU^R01"]), ["M1", "M3", "M5"]);
    assert_eq!(filter(&l, &["MSH-9.1 = ORU"]), ["M1", "M3", "M5"]);
    assert_eq!(filter(&l, &["MSH-9.1 in ADT, ack"]), ["M2", "M4"]);
    assert_eq!(filter(&l, &["OBX-3 ~ 718-7"]), ["M1", "M3"]);
    assert_eq!(filter(&l, &["MSH-10 = M"]), Vec::<String>::new());
}

/// A negative operator is the negation of the positive one, messages
/// without the segment included: `PID-8 != F` holds where no PID-8 is F.
#[test]
fn negatives_are_the_negation_of_the_positives() {
    let l = list(FIVE);
    let all = ["M1", "M2", "M3", "M4", "M5"];
    for (positive, negative) in [
        ("PID-8 = F", "PID-8 != F"),
        ("OBX-3 ~ 718-7", "OBX-3 !~ 718-7"),
        ("PID-19 = \"\"", "PID-19 != \"\""),
        ("PID-3.1 = 222", "PID-3.1 != 222"),
        ("OBX-5 = 9", "OBX-5 != 9"),
    ] {
        let (p, n) = (filter(&l, &[positive]), filter(&l, &[negative]));
        let mut both = [p.clone(), n.clone()].concat();
        both.sort();
        assert_eq!(both, all, "{positive} / {negative}");
        assert!(p.iter().all(|m| !n.contains(m)), "{positive} / {negative}");
    }
    assert_eq!(filter(&l, &["PID-8 != F"]), ["M1", "M3", "M4", "M5"]);
    assert_eq!(filter(&l, &["OBX-3 !~ 718-7"]), ["M2", "M4", "M5"]);
    // An absent field is empty.
    assert_eq!(filter(&l, &["PID-19 = \"\""]), all);
    assert_eq!(filter(&l, &["PID-3 != \"\""]), ["M1", "M2"]);
}

/// Any occurrence of the segment and any repetition of the field, unless
/// one is named; components and subcomponents.
#[test]
fn any_occurrence_and_repetition_unless_named() {
    let l = list(FIVE);
    assert_eq!(filter(&l, &["PID-3.1 = 222"]), ["M1"]);
    assert_eq!(filter(&l, &["PID-3(1).1 = 222"]), Vec::<String>::new());
    assert_eq!(filter(&l, &["PID-3(2).1 = 222"]), ["M1"]);
    assert_eq!(filter(&l, &["PID-3(2).4 = N"]), ["M1"]);
    assert_eq!(filter(&l, &["PID-3(3).1 = \"\""]), ["M1", "M2", "M3", "M4", "M5"], "a missing repetition is empty");
    assert_eq!(filter(&l, &["PID-3.4.2 = 1.2.3"]), ["M1"]);
    assert_eq!(filter(&l, &["PID-3.4 = H"]), ["M2"], "H&1.2.3&ISO is not H");
    assert_eq!(filter(&l, &["PID-3.4.1 = H"]), ["M1", "M2"]);
    assert_eq!(filter(&l, &["OBX-3.2 = glucose"]), ["M1"], "the second OBX");
}

/// MSH-1 and MSH-2 are the delimiters, read as written; other values are
/// compared as they read, escapes resolved.
#[test]
fn delimiter_fields_and_escapes() {
    let l = list(FIVE);
    let all = ["M1", "M2", "M3", "M4", "M5"];
    assert_eq!(filter(&l, &["MSH-1 = |"]), all);
    assert_eq!(filter(&l, &["MSH-2 = ^~\\&"]), all);
    assert_eq!(filter(&l, &["MSH-2.1 = ^~\\&"]), all, "a delimiter field is never split");
    assert_eq!(filter(&l, &["NTE-3 ~ &"]), ["M1"]);
    assert_eq!(filter(&l, &["NTE-3 = O&BRIEN"]), ["M1"]);
    assert_eq!(filter(&l, &["NTE-3 = O\\T\\BRIEN"]), Vec::<String>::new());
}

#[test]
fn case_counts_only_when_asked() {
    let l = list(FIVE);
    let query = |c: Condition| found(&l, &Query { conditions: vec![c], ..Default::default() });
    let path: FieldPath = "PID-5.1".parse().unwrap();
    assert_eq!(query(Condition::new(path, Op::Eq, "rossi")), ["M1"]);
    assert_eq!(query(Condition::new(path, Op::Eq, "rossi").case_sensitive()), Vec::<String>::new());
    assert_eq!(query(Condition::new(path, Op::Eq, "ROSSI").case_sensitive()), ["M1"]);
    assert_eq!(query(Condition::new(path, Op::StartsWith, "BIAN")), ["M2"]);
    assert_eq!(query(Condition::new(path, Op::StartsWith, "BIAN").case_sensitive()), Vec::<String>::new());
    let path: FieldPath = "MSH-9.1".parse().unwrap();
    assert_eq!(query(Condition::new(path, Op::In, "adt,Ack").case_sensitive()), Vec::<String>::new());
}

/// Dates and times are cut to the length of the value searched, their zone
/// ignored, in every version's typing (TS, DTM).
#[test]
fn dates_compare_cut_to_the_value_searched() {
    let l = list(FIVE);
    assert_eq!(filter(&l, &["MSH-7 <= 20260302"]), ["M1", "M3", "M5"], "the whole of 2 March, not the empty M4");
    assert_eq!(filter(&l, &["MSH-7 > 20260302"]), ["M2"]);
    assert_eq!(filter(&l, &["MSH-7 >= 2026-03-03"]), ["M2"]);
    assert_eq!(filter(&l, &["MSH-7 < 202603021200"]), ["M1", "M5"]);
    assert_eq!(filter(&l, &["MSH-7 <= 20260302101501"]), ["M1", "M5"], "the zone of M1 is ignored");
    assert_eq!(filter(&l, &["MSH-7 < 2026"]), Vec::<String>::new());
    assert_eq!(filter(&l, &["MSH-7 <= 2026"]), ["M1", "M2", "M3", "M5"]);
    assert_eq!(filter(&l, &["MSH-7 < March"]), Vec::<String>::new(), "not a date: nothing");
    assert_eq!(filter(&l, &["PID-7 <= 1980"]), ["M1", "M2"]);
    assert_eq!(filter(&l, &["PID-7 < 19800101"]), ["M2"]);
    assert_eq!(filter(&l, &["PID-7.1 >= 19800101"]), ["M1"], "TS.1 is the date");
    // ISO dates and times are read as HL7 digits.
    assert_eq!(filter(&l, &["MSH-7 < 2026-03-02T12:00"]), ["M1", "M5"]);
    assert_eq!(filter(&l, &["MSH-7 >= 2026-03-02 23:59:59"]), ["M2", "M3"]);
    assert_eq!(filter(&l, &["MSH-7 <= 2026-03"]), ["M1", "M2", "M3", "M5"]);
}

/// An empty or absent value is in no range, whatever the type: M4's MSH-7
/// is empty, three messages have no PID, two no OBX.
#[test]
fn empty_and_absent_values_are_in_no_range() {
    let l = list(FIVE);
    assert_eq!(filter(&l, &["MSH-7 > 0"]), ["M1", "M2", "M3", "M5"], "date, empty");
    assert_eq!(filter(&l, &["MSH-7 < 99991231"]), ["M1", "M2", "M3", "M5"]);
    assert_eq!(filter(&l, &["PID-7 < 99999999"]), ["M1", "M2"], "date, absent");
    assert_eq!(filter(&l, &["OBX-5 < 99999"]), ["M1", "M3", "M5"], "number, absent");
    assert_eq!(filter(&l, &["ZXT-2 >= 0"]), ["M1", "M3"], "other type, absent");
    assert_eq!(filter(&l, &["PID-19 < zzz"]), Vec::<String>::new(), "other type, empty");
}

/// Numbers compare whole, as numbers: 100 is not under 20.
#[test]
fn numbers_compare_as_numbers() {
    let l = list(FIVE);
    assert_eq!(filter(&l, &["OBX-5 > 50"]), ["M1", "M5"], "100 (NM) and 150 (SN)");
    assert_eq!(filter(&l, &["OBX-5 >= 100"]), ["M1", "M5"]);
    assert_eq!(filter(&l, &["OBX-5 < 10"]), ["M3"]);
    assert_eq!(filter(&l, &["OBX-5 > 140"]), ["M5"], "SN: the number is its second component");
    assert_eq!(filter(&l, &["OBX-5.2 > 140"]), ["M5"]);
    assert_eq!(filter(&l, &["OBX-5 <= 20"]), ["M1", "M3"], "13.5 and SN <^20 in M1, 9 in M3");
    assert_eq!(filter(&l, &["OBX-1 >= 2"]), ["M1"], "SI");
    assert_eq!(filter(&l, &["OBX-5 > abc"]), Vec::<String>::new(), "a number field and no number");
}

/// A type the catalogue does not know (a Z-segment) or that is not a date
/// or number compares as numbers when both are, else as text, never cut.
#[test]
fn other_types_compare_as_numbers_or_text() {
    let l = list(FIVE);
    assert_eq!(filter(&l, &["ZXT-2 > 8"]), ["M1"], "42 > 8 as numbers; as text it is not");
    assert_eq!(filter(&l, &["ZXT-2 < 8"]), ["M3"]);
    assert_eq!(filter(&l, &["MSH-10 >= m3"]), ["M3", "M4", "M5"], "text, case ignored");
    assert_eq!(filter(&l, &["MSH-10 > M"]), ["M1", "M2", "M3", "M4", "M5"], "never cut to the value searched");
}

#[test]
fn all_or_any_and_the_free_text() {
    let l = list(&format!("{ENGINE_LOG}{FIVE}"));
    let q = |text: &str, conditions: &[&str], any: bool| {
        let conditions = conditions.iter().map(|c| c.parse().unwrap()).collect();
        found(&l, &Query { text: text.into(), conditions, any, sort: None })
    };
    assert_eq!(q("", &["PID-8 = F", "MSH-9.1 = ADT"], false), ["9002", "M2"]);
    assert_eq!(q("", &["PID-8 = F", "MSH-10 = M4"], true), ["9002", "M2", "M4"]);
    assert_eq!(q("bianchi", &[], false), ["9002", "M2"], "case ignored");
    assert_eq!(q("bianchi", &["MSH-12 = 2.5"], false), ["9002", "M2"]);
    assert_eq!(q("bianchi", &["MSH-10 = M2", "MSH-10 = M5"], true), ["M2"]);
    assert_eq!(q("[ADT_IN]", &[], false), ["9001", "9002"], "the log line and prefix are searched");
    assert_eq!(q("ACK sent", &[], false), Vec::<String>::new(), "text rows are no message");
    assert_eq!(q("o&brien", &[], false), Vec::<String>::new(), "the text as written");
    assert_eq!(q("O\\T\\BRIEN", &[], false), ["M1"]);
    let accented = list(&format!("{MSH_A}\rPID|1||1||MÜLLER^JOSÉ"));
    assert_eq!(found(&accented, &Query { text: "müller".into(), ..Default::default() }), ["9001"]);
    assert_eq!(found(&accented, &Query { text: " josé ".into(), ..Default::default() }), ["9001"]);
}

// --- Sorting and views -------------------------------------------------------

fn sorted(l: &MessageList, column: &str, descending: bool) -> Vec<String> {
    found(l, &Query { sort: Some(Sort { column: column.parse().unwrap(), descending }), ..Default::default() })
}

#[test]
fn sorting_is_stable_and_puts_empty_values_last() {
    let l = list(FIVE);
    // Dates on 14 digits, the zone ignored; M4 has none.
    assert_eq!(sorted(&l, "date", false), ["M5", "M1", "M3", "M2", "M4"]);
    assert_eq!(sorted(&l, "date", true), ["M2", "M3", "M1", "M5", "M4"]);
    // Text without case: "bianchi" before "ROSSI"; equal keys in file order.
    assert_eq!(sorted(&l, "patient", false), ["M2", "M1", "M3", "M4", "M5"]);
    assert_eq!(sorted(&l, "patient", true), ["M1", "M2", "M3", "M4", "M5"]);
    assert_eq!(sorted(&l, "type", false), ["M4", "M2", "M1", "M3", "M5"], "ACK, ADT^A01, then three ORU^R01");
    assert_eq!(sorted(&l, "type", true), ["M1", "M3", "M5", "M2", "M4"]);
    assert_eq!(sorted(&l, "segments", true), ["M1", "M3", "M2", "M4", "M5"]);
    assert_eq!(sorted(&l, "number", true), ["M5", "M4", "M3", "M2", "M1"]);
    assert_eq!(sorted(&l, "OBX-3.2", false), ["M1", "M3", "M5", "M2", "M4"], "the first value: Hemoglobin, Hemoglobin, Platelets");
    // A filter and an order together.
    let q = Query {
        conditions: vec!["MSH-9.1 = ORU".parse().unwrap()],
        sort: Some(Sort { column: Column::DateTime, descending: true }),
        ..Default::default()
    };
    assert_eq!(found(&l, &q), ["M3", "M1", "M5"]);
}

/// Five messages whose fields sort differently as dates, numbers or text.
const TO_SORT: &str = "MSH|^~\\&|A|B|C|D|20260302||ADT^A01|P1|P|2.5\rPID|1||9||X||198001010000\rOBX|1|NM|x||100\r\
MSH|^~\\&|A|B|C|D|20260302||ADT^A01|P2|P|2.5\rPID|1||10||Y||19800101+0100\rOBX|1|NM|x||20\r\
MSH|^~\\&|A|B|C|D|20260302||ADT^A01|P3|P|2.5\rPID|1||abc||Z||1980\rOBX|1|ST|x||high\r\
MSH|^~\\&|A|B|C|D|20260302||ADT^A01|P4|P|2.5\rPID|1\rOBX|1|NM|x||9.5\r\
MSH|^~\\&|A|B|C|D|20260302||ADT^A01|P5|P|2.5\rPID|1||8||W||19791231\r";

/// A field the user added sorts by its data type, as the range operators
/// compare it: dates on 14 digits (a year before its days, the zone
/// ignored), numbers as numbers (9.5, 20, 100), then text; empty last.
#[test]
fn field_columns_sort_by_their_data_type() {
    let l = list(TO_SORT);
    assert_eq!(sorted(&l, "PID-7", false), ["P5", "P3", "P1", "P2", "P4"], "as dates; P1 and P2 the same time");
    assert_eq!(sorted(&l, "PID-7", true), ["P1", "P2", "P3", "P5", "P4"]);
    assert_eq!(sorted(&l, "OBX-5", false), ["P4", "P2", "P1", "P3", "P5"], "numbers, then text, then none");
    assert_eq!(sorted(&l, "OBX-5", true), ["P3", "P1", "P2", "P4", "P5"]);
    assert_eq!(sorted(&l, "PID-3.1", false), ["P5", "P1", "P2", "P3", "P4"], "8, 9, 10, abc");
    // The summary columns keep their own keys: the patient ID is text.
    assert_eq!(sorted(&l, "patientId", false), ["P2", "P5", "P1", "P3", "P4"]);
}

/// "Filter by this value": the column's field equal to the cell's value,
/// which finds the message it came from.
#[test]
fn a_cell_gives_the_condition_that_finds_its_value() {
    let l = list(FIVE);
    let condition = |index: usize, column: &str| l.cell_condition(index, &column.parse().unwrap()).map(|c| c.to_string());
    for (column, text) in [
        ("date", "MSH-7 = 20260302101501+0100"),
        ("type", "MSH-9 ^= ORU^R01"),
        ("control", "MSH-10 = M1"),
        ("sender", "MSH-3.1 = LAB"),
        ("receiver", "MSH-5.1 = EHR"),
        ("version", "MSH-12.1 = 2.5"),
        ("patientId", "PID-3.1 = 111"),
        ("patient", "PID-5.1 = ROSSI"),
        ("OBX-3.2", "OBX-3.2 = Hemoglobin"),
        ("NTE-3", "NTE-3 = O&BRIEN"),
        ("MSH-2", "MSH-2 = ^~\\&"),
    ] {
        assert_eq!(condition(0, column).as_deref(), Some(text), "{column}");
        assert!(filter(&l, &[text]).contains(&"M1".to_string()), "{text}");
    }
    for column in ["number", "line", "segments", "problems", "log"] {
        assert_eq!(condition(0, column), None, "{column}");
    }
    // An ACK without an event, without MSH-7 or a PID.
    assert_eq!(condition(3, "type").as_deref(), Some("MSH-9.1 = ACK"));
    assert_eq!(condition(3, "date").as_deref(), Some("MSH-7 = \"\""));
    assert_eq!(condition(3, "patientId").as_deref(), Some("PID-3.1 = \"\""));
    assert_eq!(filter(&l, &["MSH-7 = \"\""]), ["M4"]);
    // The facility when there is no application; a message's own
    // separators written as the usual ones.
    let l = list(&format!("MSH|^~\\&||FAC|||1||ACK|F1|P|2.5\r{OWN_SEPARATORS}"));
    assert_eq!(l.cell_condition(0, &Column::Sender).map(|c| c.to_string()).as_deref(), Some("MSH-4.1 = FAC"));
    for (column, text) in [("type", "MSH-9 ^= ORU^R01"), ("PID-3", "PID-3 = 111^^^H&1.2.3&ISO^MR"), ("PID-5", "PID-5 = VERDI^LUCA"), ("MSH-2", "MSH-2 = #$\\@")] {
        let c = l.cell_condition(2, &column.parse().unwrap()).unwrap();
        assert_eq!(c.to_string(), text, "{column}");
        assert!(filter(&l, &[text]).contains(&"S1".to_string()), "{text}");
    }
    // A message with its own separators holding a usual one as data (the
    // `^` of OBX-5 `A^B` where `#` separates components; the `&` where `^`
    // separates subcomponents): no condition names that value.
    assert_eq!(l.cell_condition(2, &"OBX-5".parse().unwrap()), None);
    let swapped = list("MSH|#~\\^|A|B|C|D|1||ACK|W1|P|2.5\rNTE|1||R&D#X^Y\r");
    assert_eq!(swapped.cell_condition(0, &"NTE-3".parse().unwrap()), None);
    assert_eq!(swapped.cell_condition(0, &"NTE-3.2".parse().unwrap()).map(|c| c.to_string()).as_deref(), Some("NTE-3.2 = X&Y"));
    assert_eq!(filter(&swapped, &["NTE-3.2 = X&Y"]), ["W1"]);
    // A header that cannot be read has no values to filter by.
    let l = list(&format!("{MSH_A}\rPID|1\rMSH|^~\rPID|2\r"));
    assert_eq!(l.cell_condition(1, &Column::ControlId), None);
    assert_eq!(l.cell_condition(9, &Column::ControlId), None);
}

/// A field column is named from the catalogue of the first message's
/// version, down to the component named.
#[test]
fn field_columns_are_named_from_the_catalogue() {
    let l = list(FIVE);
    let columns: Vec<Column> = ["number", "PID-8", "OBR-4.2", "PID-5.1.1", "ZXT-2", "PID-99"].iter().map(|c| c.parse().unwrap()).collect();
    assert_eq!(
        l.column_names(&columns),
        ["", "Administrative Sex", "Universal Service Identifier › Text", "Patient Name › Family Name › Surname", "", ""]
    );
    let page = l.page(&Query::default(), &columns, 0, 1).unwrap();
    assert_eq!(page.names, l.column_names(&columns));
}

/// Envelopes and text mean something only where they are in the file:
/// they are in the view in file order without a filter, and nowhere else.
#[test]
fn envelopes_and_text_show_only_in_file_order_without_a_filter() {
    let s = sample(Style::Batch, 5, 1);
    let l = build(format!("log line\r{}", s.text).as_bytes());
    let all = l.view(&Query::default()).unwrap();
    assert_eq!(all.len(), 5 + 4 + 1);
    assert_eq!(all.messages(), 5);
    assert_eq!(all.get(0), Some(RowRef::Other(0)), "the text before the FHS");
    let by_number = l.view(&Query { sort: Some(Sort { column: Column::Number, descending: false }), ..Default::default() }).unwrap();
    assert_eq!(*by_number, *all, "ascending by number is the file order");
    for q in [
        Query { sort: Some(Sort { column: Column::Number, descending: true }), ..Default::default() },
        Query { sort: Some(Sort { column: Column::DateTime, descending: false }), ..Default::default() },
        Query { text: "MSH".into(), ..Default::default() },
        Query { conditions: vec!["PID-3 != \"\"".parse().unwrap()], ..Default::default() },
    ] {
        let view = l.view(&q).unwrap();
        assert_eq!((view.len(), view.messages()), (5, 5), "{q:?}");
        assert!(view.iter().all(|r| matches!(r, RowRef::Message(_))), "{q:?}");
    }
}

/// A scan for a query stops when a newer request starts: the user typed
/// another letter, and the older answer would be thrown away.
#[test]
fn a_newer_request_stops_a_scan() {
    let s = sample(Style::Cr, 3000, 9);
    let l = build(s.text.as_bytes());
    let q = Query { conditions: vec!["OBX-3 ~ 718-7".parse().unwrap()], ..Default::default() };
    let older = l.begin_request();
    let newer = l.begin_request();
    assert_eq!(l.compute_for(&q, older), Err(Superseded));
    let sorted = Query { sort: Some(Sort { column: Column::Patient, descending: false }), ..Default::default() };
    assert_eq!(l.compute_for(&sorted, older), Err(Superseded));
    assert!(l.compute_for(&q, newer).is_ok());
    // view() starts a request of its own: it supersedes both.
    assert!(l.view(&q).is_ok());
    assert_eq!(l.compute_for(&q, newer), Err(Superseded));

    // Two threads at once: whichever started later wins; the other stops,
    // or had finished first. Never both stop, and nothing is mixed up.
    let l = Arc::new(build(sample(Style::Cr, 20_000, 2).text.as_bytes()));
    let scan = {
        let l = l.clone();
        std::thread::spawn(move || l.view(&Query { text: "no such text".into(), ..Default::default() }))
    };
    let latest = l.view(&Query { text: "rossi".into(), ..Default::default() });
    let other = scan.join().unwrap();
    assert!(latest.is_ok() || other.is_ok());
    assert!(latest.is_ok_and(|v| !v.is_empty()) || other.is_ok_and(|v| v.is_empty()));
}

/// Two requests for the same query at once (the panel's first page and the
/// row of the selected message) do not stop each other: the second joins
/// the first's scan. A request for another query still stops both.
#[test]
fn requests_for_the_same_query_do_not_stop_each_other() {
    let l = build(sample(Style::Cr, 3000, 9).text.as_bytes());
    let q = Query { text: "rossi".into(), ..Default::default() };
    let page = l.begin_request_for(&q);
    let locate = l.begin_request_for(&q);
    assert_eq!(page, locate);
    assert!(l.compute_for(&q, page).is_ok());
    let other = l.begin_request_for(&Query { text: "glucose".into(), ..Default::default() });
    assert_ne!(other, page);
    assert_eq!(l.compute_for(&q, page), Err(Superseded));
    // The same query again after another: a new request.
    let again = l.begin_request_for(&q);
    assert!(again > other);

    // Two threads on one uncached query: both get the view.
    let l = Arc::new(build(sample(Style::Cr, 20_000, 2).text.as_bytes()));
    let q = Query { conditions: vec!["OBX-3 ~ 718-7".parse().unwrap()], ..Default::default() };
    let scans: Vec<_> = (0..2)
        .map(|_| {
            let (l, q) = (l.clone(), q.clone());
            std::thread::spawn(move || l.page(&q, &Column::DEFAULT, 0, 10).map(|p| p.total))
        })
        .collect();
    let totals: Vec<_> = scans.into_iter().map(|t| t.join().unwrap()).collect();
    assert!(totals.iter().all(|t| t.as_ref().is_ok_and(|&n| n > 0)), "{totals:?}");
    assert_eq!(totals[0], totals[1]);
}

/// The last view is kept: the next page of the same query is not computed
/// again, another query replaces it.
#[test]
fn the_last_view_is_kept_until_another_query() {
    let l = list(FIVE);
    let q = Query { conditions: vec!["MSH-9.1 = ORU".parse().unwrap()], ..Default::default() };
    let first = l.view(&q).unwrap();
    assert!(Arc::ptr_eq(&first, &l.view(&q).unwrap()));
    let other = l.view(&Query::default()).unwrap();
    assert!(!Arc::ptr_eq(&first, &other));
    let again = l.view(&q).unwrap();
    assert!(!Arc::ptr_eq(&first, &again), "computed again after another query");
    assert_eq!(*first, *again);
}

// --- Speed ----------------------------------------------------------------

/// A one-pass index: 50,000 messages in well under a second in a release
/// build. The limit is generous for debug builds and loaded CI machines.
#[test]
fn fifty_thousand_messages_index_in_linear_time() {
    let mut text = String::new();
    for n in 0..50_000 {
        text.push_str(&format!("{n} INFO received:\rMSH|^~\\&|A|B|C|D|20260302||ADT^A01|{n}|P|2.5\rPID|1||{n}||ROSSI^MARIO||19800101|M\rPV1|1|I\r"));
    }
    for eol in ["\r", "\n"] {
        let text = text.replace('\r', eol);
        let start = std::time::Instant::now();
        let l = list(&text);
        let elapsed = start.elapsed();
        assert_eq!(l.len(), 50_000);
        assert!(elapsed.as_secs_f64() < 10.0, "{eol:?}: {elapsed:?}");
        let start = std::time::Instant::now();
        let view = l.view(&Query { conditions: vec!["PID-3 = 49999".parse().unwrap()], ..Default::default() }).unwrap();
        assert_eq!(view.len(), 1);
        assert!(start.elapsed().as_secs_f64() < 10.0, "{eol:?}: {:?}", start.elapsed());
    }
}

/// Resident memory of this process, from /proc (Linux), in KiB.
fn proc_status(field: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with(field))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Times and memory for about 64 MB / 50,000 messages, the size the list
/// is made for, in each layout. Run alone, in release (add
/// `--no-default-features` to build without Tauri):
/// `cargo test --release --lib message_list_benchmark -- --ignored --nocapture`
#[test]
#[ignore]
fn message_list_benchmark() {
    let mib = |b: usize| b as f64 / 1_048_576.0;
    let time = |f: &mut dyn FnMut()| {
        let start = std::time::Instant::now();
        f();
        start.elapsed().as_secs_f64() * 1000.0
    };
    for style in [Style::Cr, Style::CrLf, Style::Mirth, Style::Mllp, Style::Iguana] {
        let s = sample(style, 50_000, 64);
        let text = s.text.into_bytes();
        // Linux: the high-water mark starts again from here, so the peak
        // read after the build is the build's, not the generator's.
        let _ = std::fs::write("/proc/self/clear_refs", "5");
        let rss_before = proc_status("VmRSS:").unwrap_or(0);
        let mut l = None;
        let build_ms = time(&mut || l = Some(build(&text)));
        let l = l.unwrap();
        let rss_after = proc_status("VmRSS:").unwrap_or(0);
        let index = l.entries.capacity() * std::mem::size_of::<Entry>() + l.others.capacity() * std::mem::size_of::<Other>();
        let view_ms = |q: Query| {
            let mut n = 0;
            let ms = time(&mut || n = l.view(&q).unwrap().len());
            (ms, n)
        };
        let condition = |c: &str| Query { conditions: vec![c.parse().unwrap()], ..Default::default() };
        let obx = view_ms(condition("OBX-3 ~ 718-7"));
        let pid = view_ms(condition("PID-8 = F"));
        let date = view_ms(condition("MSH-7 <= 20260302120000"));
        let free = view_ms(Query { text: "müller".into(), ..Default::default() });
        let sort = view_ms(Query { sort: Some(Sort { column: Column::Patient, descending: false }), ..Default::default() });
        let sort_date = view_ms(Query { sort: Some(Sort { column: Column::DateTime, descending: true }), ..Default::default() });
        let sort_field = view_ms(Query { sort: Some(Sort { column: "OBX-5".parse().unwrap(), descending: false }), ..Default::default() });
        let any = view_ms(Query {
            conditions: vec!["MSH-9 ^= ORU^R01".parse().unwrap(), "PID-5.1 [Aa] = ROSSI".parse().unwrap()],
            any: true,
            ..Default::default()
        });
        println!(
            "{style:?}: {:.1} MiB, {} messages, {} other rows | build {build_ms:.0} ms | index {:.2} MiB ({} B/message) + text copy {:.1} MiB | RSS +{:.1} MiB, peak during the build +{:.1} MiB",
            mib(text.len()),
            l.len(),
            l.others().len(),
            mib(index),
            std::mem::size_of::<Entry>(),
            mib(l.text().len()),
            (rss_after.saturating_sub(rss_before)) as f64 / 1024.0,
            proc_status("VmHWM:").unwrap_or(0).saturating_sub(rss_before) as f64 / 1024.0,
        );
        println!(
            "    OBX-3 ~ 718-7: {:.0} ms ({}) | PID-8 = F: {:.0} ms ({}) | MSH-7 <= …: {:.0} ms ({}) | text: {:.0} ms ({}) | any of two: {:.0} ms ({}) | sort patient: {:.0} ms | sort date: {:.0} ms | sort OBX-5: {:.0} ms",
            obx.0, obx.1, pid.0, pid.1, date.0, date.1, free.0, free.1, any.0, any.1, sort.0, sort_date.0, sort_field.0
        );
        assert_eq!(l.len(), s.ids.len());
    }
}

// --- Quick count, decoding charset, pages ---------------------------------

/// The quick count says "several" exactly when the list would hold two
/// messages or more: a text of one message is not listed, and no text of
/// several is missed.
#[test]
fn the_quick_count_agrees_with_the_list() {
    let mut texts: Vec<String> = vec![
        ENGINE_LOG.to_string(),
        MSH_A.to_string(),
        format!("{MSH_A}\rPID|1"),
        format!("{MSH_A}\rOBX|1|TX|||copy of MSH|^~\\&|X|Y|Z|W|1||ADT^A01|NO|P|2.5\rNTE|1"),
        format!("msh|^~\\&|A|B|C|D|1||ACK|NO|P|2.5\r{MSH_A}\rmsh|^~\\&|A|B"),
        format!("FHS|^~\\&|A\rBHS|^~\\&|A\r{MSH_A}\rBTS|1\rFTS|1"),
        format!("{MSH_A}\rPID|1\rMSH|^~\rPID|2"),
        format!("{MSH_A}\r\nlog: MSH|^~\\&|A|B|C|D|1||ACK|9002|P|2.5\r\n"),
        format!("{MSH_A}\rnote MSH|^~ not a header\r[x]msh|^~\\&|A"),
        format!("\u{FEFF}\u{0B}{MSH_A}\r\u{1C}\r\u{0B}{MSH_B}\r\u{1C}\r"),
        // A segment-like line under another separator is searched.
        format!("MSH*^~\\&*A*B*C*D*1**ACK*1*P*2.5\rPID|x MSH|^~\\&|A|B|C|D|1||ACK|2|P|2.5"),
        format!("MSH*^~\\&*A*B*C*D*1**ACK*1*P*2.5\rPID*x MSH|^~\\&|A|B|C|D|1||ACK|2|P|2.5"),
        "just\rsome text\r".to_string(),
        String::new(),
    ];
    for style in Style::ALL {
        for n in [1, 2, 3] {
            texts.push(sample(style, n, 5).text);
        }
    }
    for text in &texts {
        assert_eq!(several_messages(text.as_bytes()), build(text.as_bytes()).len() >= 2, "{text:?}");
    }
}

/// The charset a file was decoded with, when the caller knows it, is what
/// MSH-18 is compared with; Windows-1252, what undeclared Latin text is
/// read as, counts as ISO-8859-1.
#[test]
fn the_decoding_charset_names_the_messages_that_differ() {
    let msg = |id: &str, charset: &str| format!("MSH|^~\\&|A|B|C|D|20260302||ADT^A01|{id}|P|2.5|||||ITA|{charset}\rPID|1\r");
    let flagged = |text: &str, decoded_as: Option<&str>| {
        build_decoded(text.as_bytes(), decoded_as).entries().iter().map(|e| e.flags & flags::OTHER_CHARSET != 0).collect::<Vec<_>>()
    };
    let text = [msg("1", "8859/1"), msg("2", "UNICODE UTF-8"), msg("3", ""), msg("4", "8859/15")].concat();
    // Inferred from the first header: 8859/1.
    assert_eq!(flagged(&text, None), [false, true, false, true]);
    // A UTF-8 file whose messages still say 8859/1.
    assert_eq!(flagged(&text, Some("UTF-8")), [true, false, false, true]);
    assert_eq!(flagged(&text, Some("windows-1252")), [false, true, false, true]);
    assert_eq!(flagged(&text, Some("ISO-8859-15")), [true, true, false, false]);
}

fn page_of(l: &MessageList, text: &str, offset: usize, limit: usize) -> Page {
    l.page(&Query { text: text.into(), ..Default::default() }, &Column::DEFAULT, offset, limit).unwrap()
}

/// A page holds the rows asked for, the cells of the columns, and where
/// each message is: the column and width of its MSH on its line, as the
/// editor selects them, and the tree segment.
#[test]
fn pages_give_rows_cells_and_where_each_message_is() {
    let l = list(ENGINE_LOG);
    let page = page_of(&l, "", 0, 50);
    assert_eq!((page.total, page.messages, page.offset, page.rows.len()), (3, 2, 0, 3));
    let PageRow::Message(first) = &page.rows[0] else { panic!("{:?}", page.rows[0]) };
    assert_eq!((first.index, first.line, first.last_line, first.col, first.seg_ordinal), (0, 1, 2, 0, 1));
    assert_eq!(first.width as usize, MSH_A.len());
    assert_eq!(first.cells.len(), Column::DEFAULT.len());
    assert_eq!(first.cells[3].value, "ADT^A01");
    assert_eq!(first.cells[7].value, "ROSSI, MARIO");
    assert_eq!(first.name, "ROSSI^MARIO");
    assert_eq!(first.cells[8].value, "2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:");
    let PageRow::Text(text) = &page.rows[1] else { panic!("{:?}", page.rows[1]) };
    assert_eq!((text.line, text.lines, text.preview.value.as_str()), (3, 1, "2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA"));
    let PageRow::Message(second) = &page.rows[2] else { panic!("{:?}", page.rows[2]) };
    let line = ENGINE_LOG.lines().nth(4).unwrap();
    assert_eq!(second.col as usize, line.find("MSH").unwrap());
    assert_eq!(second.width as usize, MSH_B.len());
    assert_eq!(second.seg_ordinal, 4);
    assert!(second.charset.is_none() && second.bad_header.is_none());
    // Pages of a view: from an offset, capped, past the end empty.
    assert_eq!(page_of(&l, "", 1, 1).rows.len(), 1);
    assert_eq!(page_of(&l, "", 3, 10).rows.len(), 0);
    assert_eq!(page_of(&l, "", 99, 10).rows.len(), 0);
    // The free text: messages only.
    let found = page_of(&l, "bianchi", 0, 10);
    assert_eq!((found.total, found.messages), (1, 1));
    assert!(matches!(&found.rows[0], PageRow::Message(m) if m.index == 1));
}

#[test]
fn a_page_holds_at_most_max_page_rows() {
    let s = sample(Style::Cr, MAX_PAGE + 20, 3);
    let l = build(s.text.as_bytes());
    let page = page_of(&l, "", 10, usize::MAX);
    assert_eq!(page.rows.len(), MAX_PAGE);
    assert_eq!(page.total, MAX_PAGE + 20);
}

/// The width of an MSH segment is in UTF-16 units, as the editor counts
/// columns; MLLP bytes after it are left out, a prefix before it too.
#[test]
fn the_msh_width_is_what_the_editor_selects() {
    let msh = "MSH|^~\\&|Ünïcödé|𝄞|C|D|20260302||ADT^A01|1|P|2.5";
    let text = format!("ÄÖ log: {msh}\u{1C}\r\u{0B}{msh}\u{1C}\r");
    let l = list(&text);
    let page = page_of(&l, "", 0, 10);
    let widths: Vec<_> = page.rows.iter().filter_map(|r| match r { PageRow::Message(m) => Some((m.col, m.width)), _ => None }).collect();
    let units = msh.encode_utf16().count() as u32;
    assert_eq!(widths, [("ÄÖ log: ".encode_utf16().count() as u32, units), (1, units)]);
}

/// Where a message is in a view: its row in file order (envelopes and
/// text before it counted), in a filtered view, or nowhere.
#[test]
fn a_message_is_located_in_the_view() {
    let l = list(ENGINE_LOG);
    let q = |text: &str| Query { text: text.into(), ..Default::default() };
    assert_eq!(l.locate(&q(""), 0).unwrap(), Some(0));
    assert_eq!(l.locate(&q(""), 1).unwrap(), Some(2), "after the text row");
    assert_eq!(l.locate(&q("bianchi"), 1).unwrap(), Some(0));
    assert_eq!(l.locate(&q("bianchi"), 0).unwrap(), None);
    assert_eq!(l.locate(&q(""), 7).unwrap(), None);
}

/// Unreadable headers and other charsets say why on their row.
#[test]
fn a_row_says_why_its_message_is_flagged() {
    let text = format!("{MSH_A}|||||ITA|8859/1\rPID|1\rMSH|^~\rPID|2\rMSH|^~\\&|A|B|C|D|1||ACK|3|P|2.5|||||ITA|UNICODE UTF-8\r");
    let l = build_decoded(text.as_bytes(), Some("ISO-8859-1"));
    let page = page_of(&l, "", 0, 10);
    let rows: Vec<&MessageRow> = page.rows.iter().filter_map(|r| match r { PageRow::Message(m) => Some(m), _ => None }).collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[0].charset.is_none() && rows[0].bad_header.is_none());
    assert!(rows[1].bad_header.as_deref().is_some_and(|r| r.contains("too short")), "{:?}", rows[1].bad_header);
    assert_eq!(rows[1].flags & flags::BAD_HEADER, flags::BAD_HEADER);
    assert_eq!(rows[2].charset.as_deref(), Some("UNICODE UTF-8"));
}

// --- Writing out ------------------------------------------------------------

/// Query by conditions in their text form, in an order.
fn query(conditions: &[&str], sort: Option<(&str, bool)>) -> Query {
    Query {
        conditions: conditions.iter().map(|c| c.parse().unwrap()).collect(),
        sort: sort.map(|(column, descending)| Sort { column: column.parse().unwrap(), descending }),
        ..Default::default()
    }
}

/// The messages shown, saved, are their slices of the text in the order
/// shown, each ended by the text's line ending: no log line, no prefix,
/// no text between messages.
#[test]
fn saving_writes_the_messages_shown_as_written_in_the_order_shown() {
    let l = list(FIVE);
    let slice = |i: usize| String::from_utf8(l.message_bytes(i).to_vec()).unwrap();
    let (text, count) = l.messages_shown(&query(&["MSH-9.1 = ORU"], Some(("date", true))));
    assert_eq!(count, 3);
    // M3 (2 March, late), M1 (2 March, morning), M5 (1 March).
    assert_eq!(text, format!("{}\r{}\r{}\r", slice(2), slice(0), slice(4)));
    assert_eq!(ids(&build(text.as_bytes())), ["M3", "M1", "M5"]);
    // With no filter every message, in the order of the file: a file of
    // messages and nothing else comes back as it was.
    let (all, count) = l.messages_shown(&Query::default());
    assert_eq!((all.as_str(), count), (FIVE, 5));
    // Nothing shown, nothing to write.
    assert_eq!(l.messages_shown(&query(&["MSH-10 = none"], None)), (String::new(), 0));

    let l = list(ENGINE_LOG);
    let (text, count) = l.messages_shown(&Query::default());
    assert_eq!(count, 2);
    assert_eq!(text, format!("{MSH_A}\nPID|1||12345^^^OSP^MR||ROSSI^MARIO||19800101|M\n{MSH_B}\nPID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F\n"));
    assert!(!text.contains("INFO"), "no log line or prefix");
    let (text, _) = l.messages_shown(&Query { text: "bianchi".into(), ..Default::default() });
    assert!(text.starts_with(MSH_B) && !text.contains("ROSSI"));
}

/// The messages are separated by the line ending they use in the text:
/// CR, CR LF or LF. A log that ends its own lines with LF and its
/// messages' segments with CR (Mirth) keeps CR.
#[test]
fn saved_messages_keep_the_line_ending_of_the_text() {
    for (style, eol) in [(Style::Cr, "\r"), (Style::CrLf, "\r\n"), (Style::Lf, "\n"), (Style::Mirth, "\r"), (Style::Cloverleaf, "\r")] {
        let s = sample(style, 30, 11);
        let l = build(s.text.as_bytes());
        assert_eq!(l.line_ending(), eol, "{style:?}");
        let (text, count) = l.messages_shown(&Query::default());
        assert_eq!(count, 30, "{style:?}");
        let expected: String = (0..l.len()).map(|i| format!("{}{eol}", String::from_utf8_lossy(l.message_bytes(i)))).collect();
        assert_eq!(text, expected, "{style:?}");
        if matches!(style, Style::Cr | Style::CrLf | Style::Lf) {
            assert_eq!(text, s.text, "{style:?}: a file of messages alone is written back as it was");
        }
    }
    assert_eq!(list(&format!("x\n{MSH_A}\r\nPID|1\r\n{MSH_B}")).line_ending(), "\r\n", "the messages', not the log's");
    assert_eq!(list(&format!("{MSH_A}\n{MSH_B}")).line_ending(), "\n");
    assert_eq!(list(MSH_A).line_ending(), "\r", "no line ending at all: CR");
}

/// Envelopes, log text and MLLP frame bytes stay out: a BTS would count
/// messages the new file does not hold. Read again, the file holds the
/// same messages and nothing else.
#[test]
fn saved_messages_hold_no_envelope_log_text_or_frame_bytes() {
    for style in [Style::Batch, Style::Mllp, Style::Mirth, Style::Rhapsody, Style::Iguana, Style::MixedDelimiters] {
        let s = sample(style, 120, 5);
        let l = build(s.text.as_bytes());
        let (text, count) = l.messages_shown(&Query::default());
        assert_eq!(count, s.ids.len(), "{style:?}");
        for unwanted in ["FHS|", "BHS|", "BTS|", "FTS|", "INFO", "Message 0-", "-----", "\u{0B}", "\u{1C}"] {
            assert!(!text.contains(unwanted), "{style:?}: {unwanted:?}");
        }
        let again = build(text.as_bytes());
        assert_eq!(ids(&again), s.ids, "{style:?}");
        assert!(again.others().is_empty(), "{style:?}: {:?}", rows(&again).iter().filter(|r| !r.starts_with('M')).collect::<Vec<_>>());
        assert!(!again.has_log(), "{style:?}");
        for i in 0..again.len() {
            assert_eq!(again.message_bytes(i), l.message_bytes(i), "{style:?} message {i}");
        }
    }
}

/// A message whose header cannot be read is a message of the list: saved
/// as it is, in its place, like the others.
#[test]
fn a_message_whose_header_cannot_be_read_is_saved_as_written() {
    let l = list(&format!("{MSH_A}\rPID|1\rMSH|^~\rPID|2\rOBX|1\r{MSH_B}\rPID|3\r"));
    assert!(l.entries()[1].bad_header());
    let (text, count) = l.messages_shown(&Query::default());
    assert_eq!(count, 3);
    assert_eq!(text, format!("{MSH_A}\rPID|1\rMSH|^~\rPID|2\rOBX|1\r{MSH_B}\rPID|3\r"));
    // The search finds it like any message; a condition on a field reads
    // it as empty, as in the panel.
    let (found, _) = l.messages_shown(&Query { text: "PID|2".into(), ..Default::default() });
    assert_eq!(found, "MSH|^~\rPID|2\rOBX|1\r");
    assert_eq!(l.messages_shown(&query(&["MSH-10 != \"\""], None)).1, 2);
}

/// What is written comes from a view of its own when the panel shows
/// another query: the panel's running scan is not stopped by it, and its
/// last view stays.
#[test]
fn writing_out_neither_stops_nor_replaces_the_panels_view() {
    let l = list(FIVE);
    let panel = query(&["MSH-9.1 = ORU"], None);
    let shown = l.view(&panel).unwrap();
    let generation = l.begin_request_for(&panel);
    let (_, count) = l.messages_shown(&query(&["PID-8 = F"], None));
    assert_eq!(count, 1);
    // The panel's scan goes on, and its view is still the one kept.
    assert!(l.compute_for(&panel, generation).is_ok());
    assert!(Arc::ptr_eq(&l.view(&panel).unwrap(), &shown));
    assert!(Arc::ptr_eq(&l.view_to_write(&panel), &shown), "the panel's own view, when it is of that query");
}

/// The CSV of `q` with `columns`, read back into rows of cells, and as
/// written.
fn csv_of(l: &MessageList, q: &Query, columns: &[&str], labels: &CsvLabels) -> (Vec<Vec<String>>, String) {
    let columns: Vec<Column> = columns.iter().map(|c| c.parse().unwrap()).collect();
    let (csv, rows) = l.csv(q, &columns, labels);
    assert!(csv.starts_with('\u{FEFF}'), "a byte-order mark first");
    let parsed = parse_csv(&csv['\u{FEFF}'.len_utf8()..]);
    // The header, the rows, and a blank row and the footer when filtered.
    assert!(parsed.len() > rows, "{rows} rows: {csv}");
    (parsed, csv)
}

/// A CSV reader for the tests: quoted cells, doubled quotes, line breaks
/// inside quotes; a blank line is a row of one empty cell.
fn parse_csv(csv: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = csv.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            (true, '"') => quoted = false,
            (true, c) => cell.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut cell)),
            (false, '\n') => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            (false, c) => cell.push(c),
        }
    }
    assert!(cell.is_empty() && row.is_empty(), "the last row ends with a line break");
    rows
}

/// Field columns are headed with the path and the catalogue's name, a
/// summary column with its title in the user's language (English when
/// none is given).
#[test]
fn the_csv_has_the_columns_shown_in_their_order_with_their_titles() {
    let l = list(FIVE);
    let labels = CsvLabels { titles: vec!["Nr.".into(), String::new(), "Typ".into(), String::new(), "Datum".into()], ..Default::default() };
    let (rows, _) = csv_of(&l, &Query::default(), &["number", "OBX-3.2", "type", "patient", "date", "ZXT-2"], &labels);
    assert_eq!(rows[0], ["Nr.", "OBX-3.2 Observation Identifier › Text", "Typ", "Patient", "Datum", "ZXT-2"]);
    assert_eq!(rows.len(), 6, "a header and five messages, no footer");
    assert_eq!(rows[1], ["1", "Hemoglobin", "ORU^R01", "ROSSI, MARIO", "20260302101501+0100", "42"]);
    assert_eq!(rows[2], ["2", "", "ADT^A01", "bianchi, ANNA", "20260303080000", ""]);
    // The default columns, in English when no title is given.
    let (rows, _) = csv_of(&l, &Query::default(), &["number", "line", "date", "type", "control", "sender", "patientId", "patient", "problems"], &CsvLabels::default());
    assert_eq!(rows[0], ["#", "Line", "Date/time", "Type", "Control ID", "Sender", "Patient ID", "Patient", "Problems"]);
    assert_eq!(rows[5], ["5", "15", "20260301", "ORU^R01", "M5", "LAB / HOSP", "", "", ""]);
}

/// Each cell holds the whole value (the panel cuts at 120 characters) and
/// is safe to open in a spreadsheet: a value that would be read as a
/// formula gets an apostrophe; a number stays a number.
#[test]
fn csv_cells_are_whole_and_never_formulas() {
    let long = "A".repeat(300);
    let text = format!(
        "MSH|^~\\&|=HYPERLINK(\"x\")|+F|R|F|20260302||ADT^A01|-1|P|2.5\rPID|1||@SUM(1)||{long}^\"Q\"\rOBX|1|NM|x||-2.5\r{MSH_B}\rPID|1||2\r"
    );
    let l = list(&text);
    let (rows, csv) = csv_of(&l, &Query::default(), &["control", "sender", "MSH-4", "patientId", "patient", "OBX-5"], &CsvLabels::default());
    assert_eq!(rows[1], ["-1", "'=HYPERLINK(\"x\") / +F", "'+F", "'@SUM(1)", format!("{long}, \"Q\"").as_str(), "-2.5"]);
    assert!(csv.contains("\"'=HYPERLINK(\"\"x\"\") / +F\""), "quotes doubled inside a quoted cell");
    assert_eq!(rows[1][4].chars().count(), 305, "not cut");
}

/// In the order of the file, unfiltered, envelope and text rows are rows of
/// the CSV as of the panel, in their place: the line as written, under the
/// first column that is not the line or ⚠, and its line number. Filtered or
/// sorted, only messages.
#[test]
fn the_csv_has_envelope_and_text_rows_only_in_the_order_of_the_file() {
    let batch = "FHS|^~\\&|LAB|HOSP|||20260302||batch.hl7\rBHS|^~\\&|LAB|HOSP|||20260302||||B77\r\
MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302101501||ORU^R01|1|P|2.5\rPID|1||1\r\
MSH|^~\\&|LAB|HOSP|EHR|CLIN|20260302101502||ORU^R01|2|P|2.5\rPID|1||2\rBTS|2\rFTS|1";
    let l = list(batch);
    let (rows, _) = csv_of(&l, &Query::default(), &["problems", "line", "number", "control"], &CsvLabels::default());
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[1], ["", "1", "FHS|^~\\&|LAB|HOSP|||20260302||batch.hl7", ""]);
    assert_eq!(rows[2], ["", "2", "BHS|^~\\&|LAB|HOSP|||20260302||||B77", ""]);
    assert_eq!(rows[3], ["", "3", "1", "1"]);
    assert_eq!(rows[5], ["", "7", "BTS|2", ""]);
    let (rows, _) = csv_of(&l, &query(&[], Some(("control", true))), &["number", "control"], &CsvLabels::default());
    assert_eq!(rows[1..], [["2", "2"], ["1", "1"]]);

    let l = list(ENGINE_LOG);
    let (rows, _) = csv_of(&l, &Query::default(), &["number", "control", "log"], &CsvLabels::default());
    assert_eq!(rows[2], ["2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA", "", ""]);
    assert_eq!(rows[3], ["2", "9002", "2026-03-02 10:15:04,010 INFO  [ADT_IN] Received:"]);
}

/// Searched or filtered, a blank row and then what the list was searched
/// and filtered by close the CSV: the filter in its text form, as the
/// panel writes it, in the user's words.
#[test]
fn the_csv_ends_with_the_search_and_the_filter() {
    let l = list(FIVE);
    let labels = CsvLabels { search: "Recherche".into(), filter: "Filtre".into(), ..Default::default() };
    let q = Query {
        text: " hemoglobin ".into(),
        conditions: vec!["MSH-9.1 = ORU".parse().unwrap(), "PID-5.1 [Aa] = ROSSI".parse().unwrap()],
        ..Default::default()
    };
    let (rows, csv) = csv_of(&l, &q, &["number", "control"], &labels);
    assert_eq!(rows[1..], [vec!["1", "M1"], vec![""], vec!["Recherche", "hemoglobin"], vec!["Filtre", "MSH-9.1 = ORU and PID-5.1 [Aa] = ROSSI"]]);
    assert!(csv.ends_with("\"Filtre\",\"MSH-9.1 = ORU and PID-5.1 [Aa] = ROSSI\"\n"));
    let (rows, _) = csv_of(&l, &Query { any: true, ..q.clone() }, &["number"], &CsvLabels::default());
    assert_eq!(rows.last().unwrap(), &["Filter", "MSH-9.1 = ORU or PID-5.1 [Aa] = ROSSI"]);
    // A search that could read as a formula is not one.
    let (rows, _) = csv_of(&l, &Query { text: "=1+1".into(), ..Default::default() }, &["number"], &CsvLabels::default());
    assert_eq!(rows.last().unwrap(), &["Search", "'=1+1"]);
}

/// The ⚠ column says why a message is marked, in the user's words.
#[test]
fn the_csv_says_why_a_message_is_marked() {
    let text = format!("MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5|||||ITA|8859/1\rPID|1\rMSH|^~\rPID|2\rMSH|^~\\&|A|B|C|D|1||ADT^A01|3|P|2.5|||||ITA|UNICODE UTF-8\r");
    let l = build_decoded(text.as_bytes(), Some("ISO-8859-1"));
    let labels = CsvLabels { bad_header: "Illeggibile: {reason}".into(), other_charset: "Dichiara {charset}".into(), ..Default::default() };
    let (rows, _) = csv_of(&l, &Query::default(), &["number", "problems"], &labels);
    assert_eq!(rows[1], ["1", ""]);
    assert!(rows[2][1].starts_with("Illeggibile: ") && rows[2][1].contains("too short"), "{}", rows[2][1]);
    assert_eq!(rows[3], ["3", "Dichiara UNICODE UTF-8"]);
}

/// The filter's text form is one in the backend and the panel: both are
/// checked against the same cases.
#[test]
fn the_filter_text_form_is_the_panels() {
    #[derive(serde::Deserialize)]
    struct Case {
        conditions: Vec<Condition>,
        any: bool,
        text: String,
    }
    let cases: Vec<Case> = serde_json::from_str(include_str!("../../../../tests/fixtures/message-list-filter-text.json")).unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let q = Query { conditions: case.conditions, any: case.any, ..Default::default() };
        assert_eq!(q.filter_text(), case.text);
        // Each condition reads back from its part of the text.
        let and_or = if q.any { " or " } else { " and " };
        if q.conditions.iter().all(|c| !c.value.contains(and_or)) && !q.conditions.is_empty() {
            let back: Vec<Condition> = case.text.split(and_or).map(|c| c.parse().unwrap()).collect();
            assert_eq!(back.iter().map(Condition::to_string).collect::<Vec<_>>(), q.conditions.iter().map(Condition::to_string).collect::<Vec<_>>());
        }
    }
}

/// Times for saving the messages shown and exporting the rows as CSV on
/// about 64 MB / 50,000 messages, written to a file as the commands do.
/// Run alone, in release:
/// `cargo test --release --lib list_output_benchmark -- --ignored --nocapture`
#[test]
#[ignore]
fn list_output_benchmark() {
    use crate::parser::hl7::charset::encode_output;
    use crate::utils::atomic_write::write_atomic;
    let dir = std::env::temp_dir().join(format!("bl-list-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out");
    let time = |f: &mut dyn FnMut()| {
        let start = std::time::Instant::now();
        f();
        start.elapsed().as_secs_f64() * 1000.0
    };
    let columns: Vec<Column> = Column::DEFAULT.iter().cloned().chain(["OBX-3.2".parse().unwrap(), "OBX-5".parse().unwrap()]).collect();
    for style in [Style::Cr, Style::Mirth] {
        let s = sample(style, 50_000, 64);
        let l = build(s.text.as_bytes());
        let filtered = query(&["OBX-3 ~ 718-7"], Some(("date", true)));
        for (name, q) in [("all", Query::default()), ("OBX-3 ~ 718-7, by date", filtered)] {
            let (mut saved, mut csv) = ((0, 0), (0, 0));
            let save_ms = time(&mut || {
                let (text, n) = l.messages_shown(&q);
                write_atomic(&out, text.as_bytes()).unwrap();
                saved = (n, text.len());
            });
            let latin_ms = time(&mut || {
                let (text, _) = l.messages_shown(&q);
                write_atomic(&out, &encode_output(&text, "windows-1252")).unwrap();
            });
            let csv_ms = time(&mut || {
                let (text, n) = l.csv(&q, &columns, &CsvLabels::default());
                write_atomic(&out, text.as_bytes()).unwrap();
                csv = (n, text.len());
            });
            println!(
                "{style:?} {:.1} MiB, {name}: save {} messages ({:.1} MiB) {save_ms:.0} ms, in Windows-1252 {latin_ms:.0} ms | CSV of {} rows, 12 columns ({:.1} MiB) {csv_ms:.0} ms",
                s.text.len() as f64 / 1_048_576.0,
                saved.0,
                saved.1 as f64 / 1_048_576.0,
                csv.0,
                csv.1 as f64 / 1_048_576.0,
            );
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}
