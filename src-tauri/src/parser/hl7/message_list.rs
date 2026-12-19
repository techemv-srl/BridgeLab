//! The list of messages in a text that holds many of them: an interface
//! engine's log, an FHS/BHS batch file, an MLLP capture, an export.
//!
//! [`build`] reads the text once, line by line (CR, LF and CR LF each end a
//! line, as in the editor), and finds where each message starts and ends
//! and what lies between messages: batch envelopes and log text. For each
//! message it keeps offsets into the text, not copies: its span and lines,
//! the log line or prefix it came with, and the fields the list shows
//! (MSH-3 to MSH-12, and PID-3 and PID-5 of the first PID). Filters and
//! sorting ([`Query`], [`MessageList::view`]) read the text through those
//! offsets, without parsing a message into segments. The messages a view
//! shows can be written to a file of their own, and its rows as CSV
//! ([`MessageList::messages_shown`], [`MessageList::csv`]).
//!
//! How the boundaries are drawn:
//! - A line that is an MSH header (past MLLP frame bytes and blanks) opens
//!   a message. So does the first `MSH` with a declaration the parser
//!   accepts in a line that is not a segment, after a character that is
//!   not a letter or a digit: an engine log writes "… Received: MSH|^~\&|…".
//!   The text before it is the message's log prefix. Lines that look like
//!   segments are never searched: `MSH|` inside OBX-5 opens nothing.
//! - A message runs to its last line that looks like a segment (a segment
//!   type, then the message's field separator or the end of the line).
//!   Other lines in between stay in it, as the parser reads them; those
//!   after it are text between messages.
//! - FHS and BHS headers and BTS and FTS trailers close the message before
//!   them and belong to none: they are envelope rows.
//! - An MSH header whose declaration the parser refuses, or that has none
//!   (`MSH` alone on its line), still opens a message, flagged, so that it
//!   shows in the list instead of being merged into the one before.
//! - Blank lines count for nothing. Of the text between two messages, the
//!   last line before a message without a prefix is its log line (a log
//!   writes "Received:" on the line before the message); the rest is one
//!   text row.
//! - Each message is read with the delimiters its own MSH declares.
//! - The text is decoded with one charset (the first header's); a message
//!   whose MSH-18 declares another is flagged, not decoded again.
//!
//! [`several_messages`] tells, without building anything, whether a text
//! holds more than one message: a text of one message, the usual case,
//! costs a pass over its lines and no copy.
//!
//! Pure: no Tauri types, so the CLI can build on it.

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use memchr::{memchr, memchr2, memmem};
use serde::Serialize;

use super::charset::{declared_charset, label_for_hl7};
use super::delimiters::Delimiters;
use super::grid::MAX_CELL_CHARS;
use super::interpret::unescape;
use super::lexer::{is_blank_byte, is_frame_byte, message_start};

mod output;
mod page;
mod query;

pub use output::CsvLabels;
pub use page::{EnvelopeRow, MessageRow, Page, PageRow, TextRow, MAX_PAGE};
pub use query::{Column, Condition, FieldPath, Op, Query, RowRef, Sort, Superseded, View};

#[cfg(test)]
pub(crate) mod samples;
#[cfg(test)]
mod tests;

const BOM: &[u8] = b"\xEF\xBB\xBF";

/// What an entry's `flags` can say.
pub mod flags {
    /// The MSH declares delimiters the parser refuses: the message cannot
    /// be read, its columns are empty ([`super::MessageList::bad_header_reason`]
    /// says why).
    pub const BAD_HEADER: u8 = 1;
    /// MSH-18 names another charset than the one the text was decoded with.
    pub const OTHER_CHARSET: u8 = 2;
    /// The log text is on the MSH line, before the header, not on a line
    /// of its own.
    pub const LOG_PREFIX: u8 = 4;
    /// The flags the list's ⚠ column shows.
    pub const PROBLEMS: u8 = BAD_HEADER | OTHER_CHARSET;
}

/// A byte range of the text in 32 bits: the list keeps a dozen of them per
/// message, for tens of thousands of messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Span32 {
    pub start: u32,
    pub end: u32,
}

impl Span32 {
    fn new(start: usize, end: usize) -> Self {
        Self { start: start as u32, end: end as u32 }
    }

    pub fn range(self) -> std::ops::Range<usize> {
        self.start as usize..self.end as usize
    }

    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// The fields whose spans each entry keeps, for the list's columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Summary {
    /// MSH-3
    SendingApplication,
    /// MSH-4
    SendingFacility,
    /// MSH-5
    ReceivingApplication,
    /// MSH-6
    ReceivingFacility,
    /// MSH-7
    DateTime,
    /// MSH-9
    MessageType,
    /// MSH-10
    ControlId,
    /// MSH-12
    Version,
    /// PID-3 of the first PID
    PatientId,
    /// PID-5 of the first PID
    PatientName,
}

/// MSH fields kept, in [`Summary`] order.
const MSH_SUMMARY: [usize; 8] = [3, 4, 5, 6, 7, 9, 10, 12];

/// One message of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The message's bytes: from the `M` of its MSH to the end of its last
    /// segment (MLLP end-block bytes after it left out). Parsed alone, this
    /// slice is the message.
    pub start: u32,
    pub end: u32,
    /// 0-based lines of its MSH and of its last segment, as the editor
    /// numbers them.
    pub line: u32,
    pub last_line: u32,
    /// Column of the `M` on its line in UTF-16 units, as the editor counts
    /// them: more than 0 after a log prefix or an MLLP start byte.
    pub col: u32,
    /// Which segment the MSH line is when the whole text is parsed as one
    /// message (the parser makes a segment of every line that is not
    /// blank): the tree node to select for this message.
    pub seg_ordinal: u32,
    /// Segments of the message alone: its lines that are not blank.
    pub segments: u32,
    /// The log line or prefix that came with the message; empty for none.
    pub log: Span32,
    fields: [Span32; 10],
    /// Field, component, repetition, escape and subcomponent separators
    /// its MSH declares (only the field separator for an unreadable one).
    pub delimiters: [u8; 5],
    /// See [`flags`].
    pub flags: u8,
}

impl Entry {
    pub fn range(&self) -> std::ops::Range<usize> {
        self.start as usize..self.end as usize
    }

    /// The span of a summary field; empty when the message lacks it.
    pub fn summary(&self, field: Summary) -> Span32 {
        self.fields[field as usize]
    }

    pub fn bad_header(&self) -> bool {
        self.flags & flags::BAD_HEADER != 0
    }

    fn delimiters(&self) -> Delimiters {
        let [field, component, repetition, escape, subcomponent] = self.delimiters;
        Delimiters { field, component, repetition, escape, subcomponent }
    }
}

/// What a row that is not a message holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OtherKind {
    /// File header
    Fhs,
    /// Batch header
    Bhs,
    /// Batch trailer
    Bts,
    /// File trailer
    Fts,
    /// Lines of text between messages that are no message's log line.
    Text,
}

/// A row between messages: a batch envelope line, or text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Other {
    pub kind: OtherKind,
    /// The envelope line, or the text from its first line's first
    /// character to its last line's last one (blanks at either end left out).
    pub start: u32,
    pub end: u32,
    pub line: u32,
    pub last_line: u32,
    /// Lines that are not blank (1 for an envelope).
    pub lines: u32,
    /// Messages before it: where it sits among them in the file.
    pub before: u32,
    /// The delimiters in force: an FHS or BHS declares its own, a trailer
    /// is read with those of the last header.
    pub delimiters: [u8; 5],
}

impl Other {
    pub fn range(&self) -> std::ops::Range<usize> {
        self.start as usize..self.end as usize
    }

    pub fn is_envelope(&self) -> bool {
        self.kind != OtherKind::Text
    }
}

/// The fields of an envelope row worth showing: the date of an FHS or BHS
/// (field 7), the batch ID of a BHS (BHS-11), the message count a BTS or
/// FTS declares (field 1). Empty when absent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct EnvelopeFields {
    pub date: String,
    pub batch_id: String,
    pub count: String,
}

/// One cell of the list: the value as it reads (escapes resolved), cut to
/// [`MAX_CELL_CHARS`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Cell {
    pub value: String,
    /// How many more values a field path column found (other occurrences
    /// or repetitions with a value): shown as "+N".
    pub more: u32,
    /// The value was longer and has been cut.
    pub cut: bool,
}

/// The messages of a text, with what lies between them (see the module
/// documentation). It keeps its own copy of the text it describes: it is
/// never out of step with it, and a changed text makes a new list.
pub struct MessageList {
    text: Arc<[u8]>,
    entries: Vec<Entry>,
    others: Vec<Other>,
    /// Counts requests for views: a scan stops when a request for another
    /// query starts.
    generation: AtomicU64,
    /// The query of the latest request and its generation: a request for
    /// the same query while its scan runs shares that generation instead of
    /// stopping the scan.
    latest: Mutex<Option<(Query, u64)>>,
    /// The last view computed and the query it answers: the frontend asks
    /// for page after page of the same one.
    cache: Mutex<Option<(Query, Arc<View>)>>,
}

/// The boundaries [`build`] finds, without a copy of the text: for a
/// caller that keeps the text itself.
#[derive(Debug, Clone, Default)]
pub struct Boundaries {
    /// The messages, in file order.
    pub entries: Vec<Entry>,
    /// Envelope and text rows, in file order.
    pub others: Vec<Other>,
}

/// The list of the messages in `text` (UTF-8, as decoded on input).
pub fn build(text: &[u8]) -> MessageList {
    build_decoded(text, None)
}

/// The list of the messages in `text`, which was decoded from a file with
/// the charset `decoded_as` names (an `encoding_rs` label, or `UTF-8`): the
/// messages whose MSH-18 names another are flagged. `None` when that is not
/// known (pasted text, a tab restored with its edits): the charset is then
/// taken to be the one the first header declares, as decoding chooses it.
pub fn build_decoded(text: &[u8], decoded_as: Option<&str>) -> MessageList {
    let found = boundaries_decoded(text, decoded_as);
    let text: Arc<[u8]> = Arc::from(&text[..text.len().min(u32::MAX as usize)]);
    MessageList::new(text, found)
}

/// Where the messages of `text` are, and what lies between them.
pub fn boundaries(text: &[u8]) -> Boundaries {
    boundaries_decoded(text, None)
}

fn boundaries_decoded(text: &[u8], decoded_as: Option<&str>) -> Boundaries {
    // Offsets are kept in 32 bits: far beyond the largest text BridgeLab
    // opens (64 MB). Anything past 4 GiB is left out.
    let text = &text[..text.len().min(u32::MAX as usize)];
    let mut builder = Builder::new(text, decoded_as);
    let mut pos = 0;
    let mut line = 0u32;
    while pos < text.len() {
        // One pass for either terminator, as the parser does: searching for
        // CR and LF separately is quadratic on a file that uses only one.
        let end = memchr2(b'\r', b'\n', &text[pos..]).map_or(text.len(), |p| pos + p);
        builder.line(pos, end, line);
        pos = if text[end..].starts_with(b"\r\n") { end + 2 } else { end + 1 };
        line += 1;
    }
    builder.finish()
}

/// Whether `text` holds two messages or more, as [`build`] would count
/// them, found without building the list: a pass over the lines that
/// stops at the second message, with no copy and no field read. The text
/// of a single message, the usual case, pays only this.
pub fn several_messages(text: &[u8]) -> bool {
    let text = &text[..text.len().min(u32::MAX as usize)];
    let msh = memmem::Finder::new(b"MSH");
    let mut found = 0;
    // Segments are recognised by a field separator, as Builder::line does:
    // the open message's, else the last readable header's.
    let mut context = b'|';
    let mut open: Option<u8> = None;
    let mut pos = 0;
    while pos < text.len() {
        let end = memchr2(b'\r', b'\n', &text[pos..]).map_or(text.len(), |p| pos + p);
        let s = if pos == 0 && text.starts_with(BOM) { BOM.len() } else { pos };
        let line = &text[s..end];
        if let Some(lead) = line.iter().position(|&b| !is_blank_byte(b)) {
            let content = &line[lead..];
            let readable = || Delimiters::from_msh(content).is_ok();
            match header_kind(content) {
                Some(None) => {
                    found += 1;
                    open = Some(declared_field(content, context));
                    if readable() {
                        context = content[3];
                    }
                }
                Some(Some(_)) => {
                    open = None;
                    if readable() {
                        context = content[3];
                    }
                }
                None if trailer_kind(content).is_some() => open = None,
                None => {
                    let head = line.iter().position(|&b| !is_frame_byte(b)).unwrap_or(0);
                    let tail = line.iter().rposition(|&b| !is_frame_byte(b)).map_or(0, |p| p + 1);
                    let body = &line[head..tail.max(head)];
                    if !is_segment_like(body, open.unwrap_or(context)) {
                        // As Builder::prefixed_msh.
                        let prefixed = msh.find_iter(line).find(|&m| {
                            m > 0 && !line[m - 1].is_ascii_alphanumeric() && Delimiters::from_msh(&line[m..]).is_ok()
                        });
                        if let Some(m) = prefixed {
                            found += 1;
                            open = Some(line[m + 3]);
                            context = line[m + 3];
                        }
                    }
                }
            }
            if found >= 2 {
                return true;
            }
        }
        pos = if text[end..].starts_with(b"\r\n") { end + 2 } else { end + 1 };
    }
    false
}

/// Whether `text` starts with a header (MSH, FHS or BHS) past what the
/// parser skips before one (a byte-order mark, blanks, MLLP start bytes):
/// whether the parser can read it as a whole. An engine log starts with a
/// line of its own, and does not.
pub fn starts_with_header(text: &[u8]) -> bool {
    header_kind(&text[message_start(text)..]).is_some()
}

/// Where a parser can start reading `text` as a whole: 0 when it starts
/// with a header ([`starts_with_header`]); otherwise the first header the
/// list finds, a batch header before the first message or the first
/// message's MSH, past the log text before it (an engine log that starts
/// with a line of its own, or with the log prefix of its first MSH).
/// `None` when the text holds no header.
pub fn first_header(text: &[u8]) -> Option<usize> {
    if starts_with_header(text) {
        return Some(0);
    }
    let found = boundaries(text);
    let message = found.entries.first().map(|e| e.start as usize);
    let envelope = found
        .others
        .iter()
        .find(|o| matches!(o.kind, OtherKind::Fhs | OtherKind::Bhs) && o.before == 0)
        .map(|o| o.start as usize);
    message.into_iter().chain(envelope).min()
}

/// Lines in a row that belong to no message (yet).
#[derive(Debug, Clone, Copy, Default)]
struct Run {
    count: u32,
    first: LineRef,
    /// The line before `last`, when there are two or more.
    prev: LineRef,
    last: LineRef,
}

impl Run {
    fn push(&mut self, line: LineRef) {
        if self.count == 0 {
            self.first = line;
        }
        self.prev = self.last;
        self.last = line;
        self.count += 1;
    }
}

/// A non-blank line, its blanks at either end left out.
#[derive(Debug, Clone, Copy, Default)]
struct LineRef {
    start: u32,
    end: u32,
    line: u32,
}

/// The message being read.
struct Open {
    entry: Entry,
    /// Lines after its last segment that are not segments: they stay in the
    /// message if another segment follows, else they are text after it.
    tail: Run,
    /// Non-blank lines since its MSH, the MSH included.
    lines: u32,
    has_pid: bool,
}

struct Builder<'t> {
    text: &'t [u8],
    entries: Vec<Entry>,
    others: Vec<Other>,
    open: Option<Open>,
    /// Text since the last message or envelope.
    pending: Run,
    /// Non-blank lines so far: the segment ordinal of the next one.
    nonblank: u32,
    /// The delimiters of the last header read, for the lines outside any
    /// message (a BTS, a stray segment).
    context: [u8; 5],
    /// The charset the text was decoded with: the one the caller names, or
    /// failing that the one named by the MSH-18 of the first line starting
    /// with MSH (`Some(None)` once that line is seen and declares none).
    decoded_as: Option<Option<String>>,
    /// Messages that declare a charset in MSH-18, and its span.
    declared: Vec<(u32, Span32)>,
    msh: memmem::Finder<'static>,
}

impl<'t> Builder<'t> {
    fn new(text: &'t [u8], decoded_as: Option<&str>) -> Self {
        Self {
            text,
            entries: Vec::new(),
            others: Vec::new(),
            open: None,
            pending: Run::default(),
            nonblank: 0,
            context: *b"|^~\\&",
            decoded_as: decoded_as.map(|label| Some(label.to_string())),
            declared: Vec::new(),
            msh: memmem::Finder::new(b"MSH"),
        }
    }

    /// One line: `start..end`, without its terminator.
    fn line(&mut self, start: usize, end: usize, no: u32) {
        let text = self.text;
        // The editor does not show a byte-order mark: the first line starts
        // past it, for the columns as for the parser.
        let s = if start == 0 && text.starts_with(BOM) { BOM.len() } else { start };
        let line = &text[s..end];
        let Some(lead) = line.iter().position(|&b| !is_blank_byte(b)) else {
            return;
        };
        let ordinal = self.nonblank;
        self.nonblank += 1;
        // The charset was chosen from the first MSH at the start of a line
        // (charset::decode_input): only such a line can name it.
        if self.decoded_as.is_none() && line.starts_with(b"MSH") {
            self.decoded_as = Some(declared_charset(line));
        }
        let at = s + lead;
        let content = &text[at..end];
        // MLLP end-block bytes after a segment are not part of it.
        let body_end = s + line.iter().rposition(|&b| !is_frame_byte(b)).map_or(0, |p| p + 1);
        let trimmed_end = s + line.iter().rposition(|&b| !is_blank_byte(b)).map_or(0, |p| p + 1);
        let here = LineRef { start: at as u32, end: trimmed_end as u32, line: no };

        if let Some(kind) = header_kind(content) {
            self.close();
            match kind {
                Some(envelope) => self.envelope(envelope, at, body_end, no),
                None => self.open_message(at, s, body_end, no, ordinal, false),
            }
            return;
        }
        if let Some(kind) = trailer_kind(content) {
            self.close();
            self.envelope(kind, at, body_end, no);
            return;
        }
        // Past the MLLP start bytes, but not the spaces: " PID|" is not a
        // segment to the parser either.
        let head = s + line.iter().position(|&b| !is_frame_byte(b)).unwrap_or(0);
        let body = &text[head..body_end.max(head)];
        let field = self.open.as_ref().map_or(self.context[0], |o| o.entry.delimiters[0]);
        if is_segment_like(body, field) {
            if self.open.is_some() {
                self.segment(head, body_end, no);
            } else {
                self.pending.push(here);
            }
            return;
        }
        if let Some(m) = self.prefixed_msh(s, end) {
            self.close();
            self.open_message(m, s, body_end, no, ordinal, true);
            return;
        }
        match &mut self.open {
            Some(open) => {
                open.lines += 1;
                open.tail.push(here);
            }
            None => self.pending.push(here),
        }
    }

    /// The first `MSH` in a line that opens a message after a log prefix:
    /// after a character that is not a letter or a digit, and declaring
    /// delimiters the parser accepts.
    fn prefixed_msh(&self, s: usize, end: usize) -> Option<usize> {
        let text = self.text;
        self.msh
            .find_iter(&text[s..end])
            .map(|p| s + p)
            .find(|&m| m > s && !text[m - 1].is_ascii_alphanumeric() && Delimiters::from_msh(&text[m..]).is_ok())
    }

    fn segment(&mut self, head: usize, body_end: usize, no: u32) {
        let text = self.text;
        let Some(open) = self.open.as_mut() else { return };
        open.lines += 1;
        open.tail = Run::default();
        let entry = &mut open.entry;
        entry.end = body_end as u32;
        entry.last_line = no;
        entry.segments = open.lines;
        let body = &text[head..body_end];
        let field = entry.delimiters[0];
        if !open.has_pid && body.starts_with(b"PID") && entry.flags & flags::BAD_HEADER == 0 {
            open.has_pid = true;
            each_piece(body, field, 5, |k, from, to| match k {
                3 => entry.fields[Summary::PatientId as usize] = Span32::new(head + from, head + to),
                5 => entry.fields[Summary::PatientName as usize] = Span32::new(head + from, head + to),
                _ => {}
            });
        }
    }

    fn open_message(&mut self, m: usize, s: usize, body_end: usize, no: u32, ordinal: u32, prefixed: bool) {
        let text = self.text;
        let mut entry_flags = 0;
        let mut log = Span32::default();
        if prefixed {
            let prefix = trim_span(text, s, m);
            if !prefix.is_empty() {
                log = prefix;
                entry_flags |= flags::LOG_PREFIX;
            }
        }
        // A message without a prefix takes the last line of text before it
        // as its log line; the rest is a text row.
        let pending = std::mem::take(&mut self.pending);
        if pending.count > 0 {
            if log.is_empty() {
                log = Span32::new(pending.last.start as usize, pending.last.end as usize);
                if pending.count > 1 {
                    self.text_row(pending.first, pending.prev, pending.count - 1);
                }
            } else {
                self.text_row(pending.first, pending.last, pending.count);
            }
        }

        let mut fields = [Span32::default(); 10];
        let delimiters = match Delimiters::from_msh(&text[m..]) {
            Ok(d) => {
                let delimiters = [d.field, d.component, d.repetition, d.escape, d.subcomponent];
                // Split on the field separator, the MSH line is "MSH", MSH-2,
                // MSH-3…: MSH-n is piece n - 1.
                let index = self.entries.len() as u32;
                let declared = &mut self.declared;
                each_piece(&text[m..body_end], d.field, 17, |k, from, to| {
                    if let Some(i) = MSH_SUMMARY.iter().position(|&n| n == k + 1) {
                        fields[i] = Span32::new(m + from, m + to);
                    } else if k + 1 == 18 && to > from {
                        declared.push((index, Span32::new(m + from, m + to)));
                    }
                });
                self.context = delimiters;
                delimiters
            }
            Err(_) => {
                entry_flags |= flags::BAD_HEADER;
                [declared_field(&text[m..body_end.max(m)], self.context[0]), 0, 0, 0, 0]
            }
        };
        self.open = Some(Open {
            entry: Entry {
                start: m as u32,
                end: body_end.max(m) as u32,
                line: no,
                last_line: no,
                col: utf16_len(&text[s..m]),
                seg_ordinal: ordinal,
                segments: 1,
                log,
                fields,
                delimiters,
                flags: entry_flags,
            },
            tail: Run::default(),
            lines: 1,
            has_pid: false,
        });
    }

    fn envelope(&mut self, kind: OtherKind, at: usize, body_end: usize, no: u32) {
        let pending = std::mem::take(&mut self.pending);
        if pending.count > 0 {
            self.text_row(pending.first, pending.last, pending.count);
        }
        let delimiters = match kind {
            OtherKind::Fhs | OtherKind::Bhs => match Delimiters::from_msh(&self.text[at..]) {
                Ok(d) => {
                    self.context = [d.field, d.component, d.repetition, d.escape, d.subcomponent];
                    self.context
                }
                Err(_) => [declared_field(&self.text[at..body_end.max(at)], self.context[0]), 0, 0, 0, 0],
            },
            _ => self.context,
        };
        self.others.push(Other {
            kind,
            start: at as u32,
            end: body_end.max(at) as u32,
            line: no,
            last_line: no,
            lines: 1,
            before: self.entries.len() as u32,
            delimiters,
        });
    }

    fn text_row(&mut self, first: LineRef, last: LineRef, count: u32) {
        self.others.push(Other {
            kind: OtherKind::Text,
            start: first.start,
            end: last.end,
            line: first.line,
            last_line: last.line,
            lines: count,
            before: self.entries.len() as u32,
            delimiters: self.context,
        });
    }

    /// The message being read ends at its last segment; the lines after it
    /// become text before whatever comes next.
    fn close(&mut self) {
        if let Some(open) = self.open.take() {
            self.entries.push(open.entry);
            self.pending = open.tail;
        }
    }

    fn finish(mut self) -> Boundaries {
        self.close();
        let pending = std::mem::take(&mut self.pending);
        if pending.count > 0 {
            self.text_row(pending.first, pending.last, pending.count);
        }
        self.flag_other_charsets();
        // The index lives as long as the list: no room kept for growth.
        self.entries.shrink_to_fit();
        self.others.shrink_to_fit();
        Boundaries { entries: self.entries, others: self.others }
    }

    /// Flags the messages whose MSH-18 names another charset than the one
    /// the text was decoded with. That one is named by the first line that
    /// starts with MSH; failing that (an MLLP capture, a log), by the first
    /// message. ASCII is in every charset BridgeLab reads: never flagged.
    fn flag_other_charsets(&mut self) {
        if self.declared.is_empty() {
            return;
        }
        let text = self.text;
        let value = |e: &Entry, span: Span32| -> String {
            let raw = &text[span.range()];
            let raw = raw.split(|&b| b == e.delimiters[2]).next().unwrap_or(raw);
            let raw = raw.split(|&b| b == e.delimiters[1]).next().unwrap_or(raw);
            String::from_utf8_lossy(raw).trim().to_string()
        };
        let reference = match self.decoded_as.take() {
            Some(found) => found,
            None => self.declared.first().filter(|(i, _)| *i == 0).map(|&(i, span)| value(&self.entries[i as usize], span)),
        };
        // Text in Latin letters that is not UTF-8 and declares nothing is
        // read as Windows-1252, the superset of ISO-8859-1 that "Latin-1"
        // files written on Windows hold: for this check the two are one.
        let normalize = |name: &str| {
            let label = label_for_hl7(name).unwrap_or_else(|| name.to_ascii_uppercase());
            if label.eq_ignore_ascii_case("windows-1252") { "ISO-8859-1".to_string() } else { label }
        };
        let reference = reference.as_deref().filter(|r| !r.is_empty()).map_or_else(|| "UTF-8".to_string(), normalize);
        let mut last: Option<(String, bool)> = None;
        for &(i, span) in &self.declared {
            let entry = &mut self.entries[i as usize];
            let name = value(entry, span);
            if name.is_empty() {
                continue;
            }
            // Most files declare the same name in every message.
            let other = match &last {
                Some((n, other)) if *n == name => *other,
                _ => {
                    let label = normalize(&name);
                    let other = !label.eq_ignore_ascii_case("ASCII") && !label.eq_ignore_ascii_case(&reference);
                    last = Some((name, other));
                    other
                }
            };
            if other {
                entry.flags |= flags::OTHER_CHARSET;
            }
        }
    }
}

/// Whether `content` (a line past its leading blanks, or a text from the
/// start of a line) is a header: MSH, FHS or BHS, upper case as the parser
/// reads them, followed by a field separator (any byte that is not a
/// letter, a digit or white space), or alone on its line (blanks aside).
/// A bare `MSH` is the header of a message whose delimiters are missing,
/// as `MSH|` is: a message that cannot be read, not a segment of the one
/// before (a bare BTS or FTS is a trailer, likewise).
/// `Some(None)` for MSH, `Some(Some(kind))` for an envelope.
fn header_kind(content: &[u8]) -> Option<Option<OtherKind>> {
    let kind = match content.get(..3)? {
        b"MSH" => None,
        b"FHS" => Some(OtherKind::Fhs),
        b"BHS" => Some(OtherKind::Bhs),
        _ => return None,
    };
    let header = match content.get(3) {
        None | Some(b'\r' | b'\n') => true,
        Some(&b) if b.is_ascii_whitespace() => {
            let rest = &content[3..];
            let end = memchr2(b'\r', b'\n', rest).unwrap_or(rest.len());
            rest[..end].iter().all(|&b| is_blank_byte(b))
        }
        Some(&b) => !b.is_ascii_alphanumeric(),
    };
    header.then_some(kind)
}

/// The field separator a header at the start of `header` declares: the
/// byte after its type, or `fallback` when there is none (a bare `MSH`,
/// whose following segments are read with the separator in use).
fn declared_field(header: &[u8], fallback: u8) -> u8 {
    match header.get(3) {
        Some(&b) if !b.is_ascii_whitespace() && !is_blank_byte(b) => b,
        _ => fallback,
    }
}

/// Whether `content` is a batch or file trailer: BTS or FTS alone, or
/// followed by a field separator.
fn trailer_kind(content: &[u8]) -> Option<OtherKind> {
    let kind = match content.get(..3)? {
        b"BTS" => OtherKind::Bts,
        b"FTS" => OtherKind::Fts,
        _ => return None,
    };
    let after = content.get(3).copied();
    after.is_none_or(|b| !b.is_ascii_alphanumeric() && !b.is_ascii_whitespace()).then_some(kind)
}

/// Whether a line (past its MLLP start bytes) looks like a segment of a
/// message whose field separator is `field`: a segment type (an upper-case
/// letter, then two upper-case letters or digits) followed by the field
/// separator or the end of the line.
fn is_segment_like(body: &[u8], field: u8) -> bool {
    let type_char = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit();
    body.len() >= 3
        && body[0].is_ascii_uppercase()
        && type_char(body[1])
        && type_char(body[2])
        && (body.len() == 3 || body[3] == field)
}

/// Calls `f(k, from, to)` for each piece `k` (from 0) of `line` split on
/// `sep`, up to piece `last`.
fn each_piece(line: &[u8], sep: u8, last: usize, mut f: impl FnMut(usize, usize, usize)) {
    let mut from = 0;
    for k in 0..=last {
        let to = memchr(sep, &line[from..]).map_or(line.len(), |p| from + p);
        f(k, from, to);
        if to == line.len() {
            break;
        }
        from = to + 1;
    }
}

/// Piece `k` (from 0) of `line` split on `sep`, if there is one.
fn nth_piece(line: &[u8], sep: u8, k: usize) -> Option<&[u8]> {
    let mut from = 0;
    for _ in 0..k {
        from += memchr(sep, &line[from..])? + 1;
    }
    let to = memchr(sep, &line[from..]).map_or(line.len(), |p| from + p);
    Some(&line[from..to])
}

/// `start..end` without blanks (or a byte-order mark) at either end.
fn trim_span(text: &[u8], mut start: usize, mut end: usize) -> Span32 {
    loop {
        while start < end && is_blank_byte(text[start]) {
            start += 1;
        }
        if text[start..end].starts_with(BOM) {
            start += BOM.len();
        } else {
            break;
        }
    }
    while end > start && is_blank_byte(text[end - 1]) {
        end -= 1;
    }
    Span32::new(start, end)
}

/// Length of UTF-8 text in UTF-16 units: what the editor's columns count.
fn utf16_len(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0xBF => 0,
            0xF0.. => 2,
            _ => 1,
        })
        .sum()
}

/// `text` cut to [`MAX_CELL_CHARS`] characters.
fn cut_cell(value: String, more: u32) -> Cell {
    match value.char_indices().nth(MAX_CELL_CHARS) {
        Some((at, _)) => Cell { value: value[..at].to_string(), more, cut: true },
        None => Cell { value, more, cut: false },
    }
}

impl MessageList {
    fn new(text: Arc<[u8]>, found: Boundaries) -> Self {
        Self {
            text,
            entries: found.entries,
            others: found.others,
            generation: AtomicU64::new(0),
            latest: Mutex::new(None),
            cache: Mutex::new(None),
        }
    }

    /// The text the list describes.
    pub fn text(&self) -> &[u8] {
        &self.text
    }

    /// How many messages: envelopes and text rows do not count.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Envelope and text rows, in file order.
    pub fn others(&self) -> &[Other] {
        &self.others
    }

    pub fn envelopes(&self) -> usize {
        self.others.iter().filter(|o| o.is_envelope()).count()
    }

    pub fn text_rows(&self) -> usize {
        self.others.len() - self.envelopes()
    }

    /// Whether any message came with a log line or prefix: the list shows
    /// that column only then.
    pub fn has_log(&self) -> bool {
        self.entries.iter().any(|e| !e.log.is_empty())
    }

    /// Message `index` as it is in the text: parsed alone, it is the message.
    pub fn message_bytes(&self, index: usize) -> &[u8] {
        &self.text[self.entries[index].range()]
    }

    /// The message whose lines include `line` (0-based), if any: text
    /// between messages is in none.
    pub fn message_at_line(&self, line: u32) -> Option<usize> {
        let after = self.entries.partition_point(|e| e.line <= line);
        let index = after.checked_sub(1)?;
        (self.entries[index].last_line >= line).then_some(index)
    }

    /// The message to read for the editor's caret on `line` (0-based):
    /// the one whose lines include it; on a line between two messages the
    /// next one, whose log line it may be; past the last message, the last.
    /// `None` for a list of no message.
    pub fn message_for_line(&self, line: u32) -> Option<usize> {
        let after = self.entries.partition_point(|e| e.line <= line);
        match after.checked_sub(1) {
            Some(index) if self.entries[index].last_line >= line => Some(index),
            _ if after < self.entries.len() => Some(after),
            _ => self.entries.len().checked_sub(1),
        }
    }

    /// The first and last line of every message, for finding the message
    /// under the editor's cursor without asking again.
    pub fn line_map(&self) -> (Vec<u32>, Vec<u32>) {
        (self.entries.iter().map(|e| e.line).collect(), self.entries.iter().map(|e| e.last_line).collect())
    }

    /// The column of every message's `M` on its first line (UTF-16 units),
    /// in file order: past a log prefix or an MLLP start byte.
    pub fn columns(&self) -> Vec<u32> {
        self.entries.iter().map(|e| e.col).collect()
    }

    /// The line of each segment of message `index`, counted from its MSH
    /// line: the parser skips blank lines, so segment N is not always line
    /// N. Matches the editor's `segmentLineIndexes` on the message's text.
    pub fn segment_lines(&self, index: usize) -> Vec<u32> {
        let bytes = self.message_bytes(index);
        let mut out = Vec::new();
        let mut pos = 0;
        let mut line = 0;
        while pos < bytes.len() {
            let end = memchr2(b'\r', b'\n', &bytes[pos..]).map_or(bytes.len(), |p| pos + p);
            if !bytes[pos..end].iter().all(|&b| is_blank_byte(b)) {
                out.push(line);
            }
            pos = if bytes[end..].starts_with(b"\r\n") { end + 2 } else { end + 1 };
            line += 1;
        }
        out
    }

    /// Why message `index` has an unreadable header, if it does.
    pub fn bad_header_reason(&self, index: usize) -> Option<String> {
        let entry = &self.entries[index];
        if !entry.bad_header() {
            return None;
        }
        Delimiters::from_msh(&self.text[entry.start as usize..]).err()
    }

    /// The fields worth showing on envelope row `index` (of [`Self::others`]).
    pub fn envelope_fields(&self, index: usize) -> EnvelopeFields {
        let other = &self.others[index];
        let line = &self.text[other.range()];
        let field = other.delimiters[0];
        // FHS-n and BHS-n are counted like MSH-n: piece n - 1.
        let get = |piece: usize| nth_piece(line, field, piece).map(|v| String::from_utf8_lossy(v).into_owned()).unwrap_or_default();
        match other.kind {
            OtherKind::Fhs => EnvelopeFields { date: get(6), ..Default::default() },
            OtherKind::Bhs => EnvelopeFields { date: get(6), batch_id: get(10), ..Default::default() },
            OtherKind::Bts | OtherKind::Fts => EnvelopeFields { count: get(1), ..Default::default() },
            OtherKind::Text => EnvelopeFields::default(),
        }
    }

    /// The first line of text row `index` (of [`Self::others`]), cut for a cell.
    pub fn text_preview(&self, index: usize) -> Cell {
        let bytes = &self.text[self.others[index].range()];
        let first = memchr2(b'\r', b'\n', bytes).map_or(bytes, |p| &bytes[..p]);
        cut_cell(String::from_utf8_lossy(first).into_owned(), 0)
    }

    /// The log line or prefix of message `index`.
    pub fn log_text(&self, index: usize) -> String {
        String::from_utf8_lossy(&self.text[self.entries[index].log.range()]).into_owned()
    }

    /// Message `index`'s cell in `column`.
    pub fn cell(&self, index: usize, column: &Column) -> Cell {
        let (value, more) = self.column_value(index, column);
        cut_cell(value, more)
    }

    /// Message `index`'s value in `column`, uncut, and how many more values
    /// a field path found.
    fn column_value(&self, index: usize, column: &Column) -> (String, u32) {
        let entry = &self.entries[index];
        let delimiters = entry.delimiters();
        let read = |bytes: &[u8]| unescape(&String::from_utf8_lossy(bytes), &delimiters);
        let field = |f: Summary| &self.text[entry.summary(f).range()];
        // Component `c` (from 1) of the first repetition, or its
        // subcomponent `sub`: split before the escapes are resolved, so
        // that an escaped `\T\` is not taken for a separator.
        let part = |f: Summary, c: usize, sub: Option<usize>| -> String {
            let first = nth_piece(field(f), delimiters.repetition, 0).unwrap_or_default();
            let mut value = nth_piece(first, delimiters.component, c - 1).unwrap_or_default();
            if let Some(sub) = sub {
                value = nth_piece(value, delimiters.subcomponent, sub - 1).unwrap_or_default();
            }
            read(value)
        };
        let component = |f: Summary, c: usize| part(f, c, None);
        let pair = |a: String, b: String, between: &str| match (a.is_empty(), b.is_empty()) {
            (false, false) => format!("{a}{between}{b}"),
            (false, true) => a,
            _ => b,
        };
        let value = match column {
            Column::Number => (index + 1).to_string(),
            Column::Line => (entry.line + 1).to_string(),
            Column::Segments => entry.segments.to_string(),
            Column::Problems => String::new(),
            Column::Log => self.log_text(index),
            Column::DateTime => read(field(Summary::DateTime)),
            Column::Type => pair(component(Summary::MessageType, 1), component(Summary::MessageType, 2), "^"),
            Column::ControlId => read(field(Summary::ControlId)),
            Column::Sender => pair(component(Summary::SendingApplication, 1), component(Summary::SendingFacility, 1), " / "),
            Column::Receiver => pair(component(Summary::ReceivingApplication, 1), component(Summary::ReceivingFacility, 1), " / "),
            Column::Version => component(Summary::Version, 1),
            Column::PatientId => component(Summary::PatientId, 1),
            Column::Patient => {
                // "FAMILY, Given": the surname is the first subcomponent of
                // XPN.1 from v2.5 on (FN).
                pair(part(Summary::PatientName, 1, Some(1)), component(Summary::PatientName, 2), ", ")
            }
            Column::Path(path) => return self.path_value(index, path),
        };
        (value, 0)
    }
}
