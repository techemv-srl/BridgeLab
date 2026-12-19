//! Filters and sorting over a [`MessageList`].
//!
//! A condition names a field in the notation of the tree's labels (`PID-8`,
//! `PID-3(2)`, `PID-3(2).1`, `PID-5.1.1`) and compares it the way the
//! plugin rules do: with the message's own delimiters, after the escapes
//! are resolved (`O\T\BRIEN` contains `&`), MSH-1 and MSH-2 as written.
//! - A positive operator holds when at least one occurrence of the segment
//!   and one repetition of the field (or the one named) match; a negative
//!   one is its negation. `PID-8 != F` holds for every message in which no
//!   PID-8 is F, messages without a PID included.
//! - A field that is not there is empty.
//! - `=` compares the whole value: `MSH-9 = ORU^R01` does not find
//!   `ORU^R01^ORU_R01`; `MSH-9 ^= ORU^R01` or `MSH-9.1 = ORU` do.
//! - Case does not count unless the condition asks it to (the panel's Aa
//!   button; `[Aa]` between the field and the operator in the text form).
//! - A value searched is written with the usual separators, `^` between
//!   components, `~` between repetitions, `&` between subcomponents: in a
//!   message that declares others, they stand for its own. `MSH-9 ^=
//!   ORU^R01` finds `ORU#R01` in a message whose component separator is
//!   `#`. MSH-1 and MSH-2 are compared as written.
//! - `>`, `>=`, `<` and `<=` compare by the field's data type in the
//!   catalogue of the message's own version. A date or time (DT, DTM, TS)
//!   is cut to the length of the value searched, so `MSH-7 <= 20260302`
//!   takes in the whole of 2 March, and its time zone is ignored. A number
//!   (NM, SI, OBX-5 when OBX-2 says NM or SN) compares as a number, whole:
//!   `OBX-5 < 20` does not take in 100. Any other type compares as numbers
//!   when both values are numbers, else as text, never cut. An empty value
//!   is in no range.
//!
//! Scans stop when a newer request for the same list starts (see
//! [`MessageList::view`]).

use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;
use std::sync::atomic::Ordering as AtomicOrdering;
use std::sync::Arc;

use memchr::{memchr, memchr2};
use serde::{Deserialize, Serialize};

use super::{flags, nth_piece, Entry, MessageList, Summary};
use crate::parser::hl7::delimiters::is_header_type;
use crate::parser::hl7::export::is_plain_number;
use crate::parser::hl7::interpret::unescape;
use crate::parser::hl7::lexer::is_frame_byte;
use crate::parser::hl7::schema;

/// How many messages a scan reads between checks for a newer request.
const CHECK_EVERY: usize = 1024;

/// A field, or a part of one: `SEG-field[(repetition)][.component[.subcomponent]]`,
/// every number from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FieldPath {
    segment: [u8; 3],
    pub field: u32,
    /// One repetition; all of them when `None`.
    pub repetition: Option<u32>,
    pub component: Option<u32>,
    pub subcomponent: Option<u32>,
}

impl FieldPath {
    /// The segment type, upper case.
    pub fn segment(&self) -> &str {
        // Three ASCII letters or digits, checked when parsed.
        std::str::from_utf8(&self.segment).unwrap_or_default()
    }

    /// MSH-1 and MSH-2 (FHS, BHS alike) are the delimiters themselves: read
    /// as written, never split.
    fn is_delimiter_field(&self) -> bool {
        is_header_type(&self.segment) && self.field <= 2
    }
}

impl FromStr for FieldPath {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || {
            format!(
                "'{}' is not a field path: write SEG-field, with (repetition), .component and .subcomponent if needed, as in PID-8, PID-3(2).1 or PID-5.1.1",
                s.trim()
            )
        };
        let t = s.trim().as_bytes();
        if t.len() < 5 || !t[0].is_ascii_alphabetic() || !t[1].is_ascii_alphanumeric() || !t[2].is_ascii_alphanumeric() || t[3] != b'-' {
            return Err(bad());
        }
        let segment = [t[0].to_ascii_uppercase(), t[1].to_ascii_uppercase(), t[2].to_ascii_uppercase()];
        let mut rest = &t[4..];
        let field = take_number(&mut rest).ok_or_else(bad)?;
        let mut repetition = None;
        if let Some(r) = rest.strip_prefix(b"(") {
            rest = r;
            repetition = Some(take_number(&mut rest).ok_or_else(bad)?);
            rest = rest.strip_prefix(b")").ok_or_else(bad)?;
        }
        let mut component = None;
        let mut subcomponent = None;
        if let Some(r) = rest.strip_prefix(b".") {
            rest = r;
            component = Some(take_number(&mut rest).ok_or_else(bad)?);
            if let Some(r) = rest.strip_prefix(b".") {
                rest = r;
                subcomponent = Some(take_number(&mut rest).ok_or_else(bad)?);
            }
        }
        if !rest.is_empty() {
            return Err(bad());
        }
        Ok(Self { segment, field, repetition, component, subcomponent })
    }
}

/// A number from 1 at the start of `rest`, consumed.
fn take_number(rest: &mut &[u8]) -> Option<u32> {
    let n = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let value: u32 = std::str::from_utf8(&rest[..n]).ok()?.parse().ok()?;
    *rest = &rest[n..];
    (value > 0).then_some(value)
}

impl fmt::Display for FieldPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.segment(), self.field)?;
        if let Some(r) = self.repetition {
            write!(f, "({r})")?;
        }
        if let Some(c) = self.component {
            write!(f, ".{c}")?;
        }
        if let Some(s) = self.subcomponent {
            write!(f, ".{s}")?;
        }
        Ok(())
    }
}

impl TryFrom<String> for FieldPath {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl From<FieldPath> for String {
    fn from(p: FieldPath) -> String {
        p.to_string()
    }
}

/// How a condition compares a field with its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Op {
    /// `=`: the whole value is equal.
    Eq,
    /// `!=`: not `=`.
    Ne,
    /// `~`: the value contains it.
    Contains,
    /// `!~`: not `~`.
    NotContains,
    /// `^=`: the value starts with it.
    StartsWith,
    /// `in`: the value is one of a comma-separated list.
    In,
    /// `= ""`: the value is empty or absent.
    Empty,
    /// `!= ""`: not empty.
    NotEmpty,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `<`
    Lt,
    /// `<=`
    Le,
}

impl Op {
    pub fn symbol(self) -> &'static str {
        match self {
            Op::Eq | Op::Empty => "=",
            Op::Ne | Op::NotEmpty => "!=",
            Op::Contains => "~",
            Op::NotContains => "!~",
            Op::StartsWith => "^=",
            Op::In => "in",
            Op::Gt => ">",
            Op::Ge => ">=",
            Op::Lt => "<",
            Op::Le => "<=",
        }
    }

    /// The positive operator a negative one negates, and whether it does.
    fn positive(self) -> (Op, bool) {
        match self {
            Op::Ne => (Op::Eq, true),
            Op::NotContains => (Op::Contains, true),
            Op::NotEmpty => (Op::Empty, true),
            op => (op, false),
        }
    }

    fn is_range(self) -> bool {
        matches!(self, Op::Gt | Op::Ge | Op::Lt | Op::Le)
    }

    /// Whether a value that compares `o` with the one searched passes.
    fn accepts(self, o: Ordering) -> bool {
        match self {
            Op::Gt => o == Ordering::Greater,
            Op::Ge => o != Ordering::Less,
            Op::Lt => o == Ordering::Less,
            Op::Le => o != Ordering::Greater,
            _ => false,
        }
    }
}

/// One condition: `PID-8 = F`, `MSH-9 ^= ORU`, `OBX-3 ~ 718-7`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Condition {
    pub path: FieldPath,
    pub op: Op,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub case_sensitive: bool,
}

impl Condition {
    /// `=` and `!=` with nothing to compare with are "empty" and "not empty".
    pub fn new(path: FieldPath, op: Op, value: impl Into<String>) -> Self {
        let value = value.into();
        let op = match op {
            Op::Eq if value.is_empty() => Op::Empty,
            Op::Ne if value.is_empty() => Op::NotEmpty,
            op => op,
        };
        Self { path, op, value, case_sensitive: false }
    }

    pub fn case_sensitive(mut self) -> Self {
        self.case_sensitive = true;
        self
    }
}

/// How the text form says that case counts: between the field and the
/// operator, where nothing else can stand, so that the value stays free
/// text (`PID-5.1 [Aa] = ROSSI`). The panel's button shows the same `Aa`.
pub const CASE_FLAG: &str = "[Aa]";

/// The canonical text form, `PID-8 = F`: what the CSV footer and "Copy
/// filter" write, and what [`Condition::from_str`] reads back. An empty
/// value, or one with blanks at either end, is quoted (`PID-19 = ""`), a
/// quote inside doubled. A condition in which case counts has
/// [`CASE_FLAG`] after its field.
impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self.op {
            Op::Empty | Op::NotEmpty => "",
            _ => self.value.as_str(),
        };
        write!(f, "{}", self.path)?;
        if self.case_sensitive {
            write!(f, " {CASE_FLAG}")?;
        }
        let quoted = value.is_empty() || value.starts_with('"') || value.trim() != value;
        if quoted {
            write!(f, " {} \"{}\"", self.op.symbol(), value.replace('"', "\"\""))
        } else {
            write!(f, " {} {}", self.op.symbol(), value)
        }
    }
}

impl FromStr for Condition {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let path_end = s.find(|c: char| c.is_whitespace() || "=!~^<>".contains(c)).unwrap_or(s.len());
        let path: FieldPath = s[..path_end].parse()?;
        let mut rest = s[path_end..].trim_start();
        let case_sensitive = rest.get(..CASE_FLAG.len()).is_some_and(|f| f.eq_ignore_ascii_case(CASE_FLAG));
        if case_sensitive {
            rest = rest[CASE_FLAG.len()..].trim_start();
        }
        const SYMBOLS: [(&str, Op); 9] = [
            ("!=", Op::Ne),
            ("!~", Op::NotContains),
            ("^=", Op::StartsWith),
            (">=", Op::Ge),
            ("<=", Op::Le),
            ("=", Op::Eq),
            ("~", Op::Contains),
            (">", Op::Gt),
            ("<", Op::Lt),
        ];
        let (op, value) = match SYMBOLS.iter().find(|(symbol, _)| rest.starts_with(symbol)) {
            Some((symbol, op)) => (*op, &rest[symbol.len()..]),
            None if rest.starts_with("in") && rest[2..].starts_with(char::is_whitespace) => (Op::In, &rest[2..]),
            None => {
                return Err(format!(
                    "'{s}' has no operator after the field: use =, !=, ~, !~, ^=, in, >, >=, < or <="
                ))
            }
        };
        let value = value.trim();
        let value = match value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
            Some(inner) if value.len() >= 2 => inner.replace("\"\"", "\""),
            _ => value.to_string(),
        };
        Ok(Condition { case_sensitive, ..Condition::new(path, op, value) })
    }
}

/// A column of the list: a summary one, or a field path the user added.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Column {
    /// The message's number in file order.
    Number,
    /// Its MSH line, from 1.
    Line,
    /// MSH-7, as written.
    DateTime,
    /// MSH-9.1^MSH-9.2
    Type,
    /// MSH-10
    ControlId,
    /// MSH-3.1 / MSH-4.1
    Sender,
    /// PID-3(1).1
    PatientId,
    /// PID-5(1): "FAMILY, Given"
    Patient,
    /// The log line or prefix.
    Log,
    /// The flags (unreadable header, other charset): the cell is empty.
    Problems,
    /// MSH-5.1 / MSH-6.1
    Receiver,
    /// MSH-12.1
    Version,
    /// How many segments.
    Segments,
    /// Any field: the first value, and how many more.
    Path(FieldPath),
}

impl Column {
    /// The columns the list shows unless told otherwise.
    pub const DEFAULT: [Column; 10] = [
        Column::Number,
        Column::Line,
        Column::DateTime,
        Column::Type,
        Column::ControlId,
        Column::Sender,
        Column::PatientId,
        Column::Patient,
        Column::Log,
        Column::Problems,
    ];

    const IDS: [(&'static str, Column); 13] = [
        ("number", Column::Number),
        ("line", Column::Line),
        ("date", Column::DateTime),
        ("type", Column::Type),
        ("control", Column::ControlId),
        ("sender", Column::Sender),
        ("patientId", Column::PatientId),
        ("patient", Column::Patient),
        ("log", Column::Log),
        ("problems", Column::Problems),
        ("receiver", Column::Receiver),
        ("version", Column::Version),
        ("segments", Column::Segments),
    ];
}

impl FromStr for Column {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match Column::IDS.iter().find(|(id, _)| *id == s) {
            Some((_, c)) => Ok(c.clone()),
            None => s.parse().map(Column::Path),
        }
    }
}

impl fmt::Display for Column {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Column::Path(p) => write!(f, "{p}"),
            c => f.write_str(Column::IDS.iter().find(|(_, k)| k == c).map_or("", |(id, _)| id)),
        }
    }
}

impl TryFrom<String> for Column {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl From<Column> for String {
    fn from(c: Column) -> String {
        c.to_string()
    }
}

/// An order for the rows: by a column, either way.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Sort {
    pub column: Column,
    #[serde(default)]
    pub descending: bool,
}

/// What to show: the messages that hold the free text (in the message or
/// its log line, case ignored) and meet all the conditions (any of them,
/// with `any`), in the order asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Query {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    #[serde(default)]
    pub any: bool,
    /// File order when `None`.
    #[serde(default)]
    pub sort: Option<Sort>,
}

impl Query {
    pub fn is_filtered(&self) -> bool {
        !self.text.trim().is_empty() || !self.conditions.is_empty()
    }

    /// The conditions in their text form, joined by `and` when all must
    /// hold and by `or` when any may: `PID-8 = F and MSH-9 ^= ORU`. Empty
    /// for none. The free text and the order are not part of it. The panel
    /// writes the same under the conditions (`filterText` in the frontend's
    /// message-list.ts, checked against the same cases); the CSV export
    /// writes it under the rows.
    pub fn filter_text(&self) -> String {
        let and_or = if self.any { " or " } else { " and " };
        self.conditions.iter().map(Condition::to_string).collect::<Vec<_>>().join(and_or)
    }

    /// Ascending by number is the order of the file.
    fn in_file_order(&self) -> bool {
        self.sort.as_ref().is_none_or(|s| s.column == Column::Number && !s.descending)
    }
}

/// A row of a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowRef {
    /// Index into [`MessageList::entries`].
    Message(usize),
    /// Index into [`MessageList::others`].
    Other(usize),
}

/// Marks a row of a view that is not a message.
const OTHER_ROW: u32 = 1 << 31;

/// The rows a [`Query`] selects, in its order: four bytes a row. Envelope
/// and text rows are in it only in file order with no filter: they mean
/// something only where they are in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    rows: Vec<u32>,
    messages: usize,
}

impl View {
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// How many of the rows are messages.
    pub fn messages(&self) -> usize {
        self.messages
    }

    pub fn get(&self, row: usize) -> Option<RowRef> {
        self.rows.get(row).map(|&r| unpack(r))
    }

    pub fn iter(&self) -> impl Iterator<Item = RowRef> + '_ {
        self.rows.iter().map(|&r| unpack(r))
    }

    #[cfg(test)]
    pub(crate) fn capacity(&self) -> usize {
        self.rows.capacity()
    }
}

fn unpack(r: u32) -> RowRef {
    if r & OTHER_ROW != 0 {
        RowRef::Other((r & !OTHER_ROW) as usize)
    } else {
        RowRef::Message(r as usize)
    }
}

/// A newer request for the same list started: this one's answer would be
/// thrown away, so the scan stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Superseded;

impl fmt::Display for Superseded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a newer request for the same list replaced this one")
    }
}

impl std::error::Error for Superseded {}

/// One value a path selects in a message.
pub(super) struct Hit<'a> {
    value: &'a [u8],
    /// The segment line it is in.
    segment: &'a [u8],
    /// MSH-1 or MSH-2: read as written.
    raw: bool,
}

/// How a range operator compares a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Date,
    Number,
    /// OBX-5 when OBX-2 is SN: the number is the second component.
    StructuredNumber,
    Other,
}

/// The data type of what `path` selects in a message of `version`, from
/// that version's catalogue; for OBX-5, the type OBX-2 names.
fn kind_of(path: &FieldPath, version: &str, obx2: &str) -> Kind {
    let catalogue = schema::for_declared(version);
    let mut data_type = if path.segment == *b"OBX" && path.field == 5 {
        obx2.to_string()
    } else {
        match catalogue.field(path.segment(), path.field as usize) {
            Some(f) => f.data_type.clone(),
            None => return Kind::Other,
        }
    };
    if data_type == "SN" && path.component.is_none() {
        return Kind::StructuredNumber;
    }
    let mut first_of_ts = false;
    for position in [path.component, path.subcomponent].into_iter().flatten() {
        match catalogue.component(&data_type, position as usize) {
            Some(c) => {
                first_of_ts = data_type == "TS" && position == 1;
                data_type = c.data_type.clone();
            }
            // The first component of a value with none is the value.
            None if position == 1 && catalogue.composite(&data_type).is_none() => {}
            None => return Kind::Other,
        }
    }
    match data_type.as_str() {
        "DT" | "DTM" | "TS" => Kind::Date,
        // Before v2.5, TS.1 is typed ST: it is the date all the same.
        _ if first_of_ts => Kind::Date,
        "NM" | "SI" => Kind::Number,
        _ => Kind::Other,
    }
}

/// A number as HL7 writes one (NM): an optional sign, digits, a decimal
/// point. Not `1e3`, `inf` or `NaN`.
fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    if is_plain_number(s) {
        s.parse().ok()
    } else {
        None
    }
}

/// The date and time at the start of a message's value: digits and the
/// fraction's point, up to a time zone (`+0100`) or a component separator.
fn leading_date(s: &str) -> &str {
    let s = s.trim_start();
    &s[..s.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count()]
}

/// The value searched by a date comparison, as HL7 digits: `20260302`,
/// `20260302101501.5+0100` (zone dropped), or the ISO forms people type,
/// `2026-03-02`, `2026-03-02T10:15`, `2026-03-02 10:15:01`. `None` for
/// anything else: then nothing matches.
fn search_date(s: &str) -> Option<String> {
    let s = s.trim();
    let digits = leading_date(s);
    let rest = &s[digits.len()..];
    // HL7 writes a zone as +ZZZZ; ISO also as +hh and +hh:mm. Only the
    // former after HL7 digits: "2026-03" is a month, not 2026 in zone -03.
    let hl7_zone = |z: &str| z.len() == 5 && z.starts_with(['+', '-']) && z[1..].bytes().all(|b| b.is_ascii_digit());
    let zone = |z: &str| {
        let z = z.as_bytes();
        matches!(z.first(), Some(b'+' | b'-'))
            && matches!(z.len(), 3 | 5 | 6)
            && z[1..].iter().enumerate().all(|(i, b)| b.is_ascii_digit() || (z.len() == 6 && i == 2 && *b == b':'))
    };
    if digits.starts_with(|c: char| c.is_ascii_digit()) && (rest.is_empty() || hl7_zone(rest)) {
        return Some(digits.to_string());
    }
    // YYYY-MM[-DD[(T| )hh[:mm[:ss[.f]]]]][zone]
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    for (k, (len, separators)) in [(4, ""), (2, "-"), (2, "-"), (2, "T "), (2, ":"), (2, ":")].into_iter().enumerate() {
        if k > 0 {
            match b.get(i) {
                Some(c) if separators.as_bytes().contains(c) => i += 1,
                _ if k == 1 => return None,
                _ => break,
            }
        }
        let group = b.get(i..i + len).filter(|g| g.iter().all(u8::is_ascii_digit))?;
        out.push_str(std::str::from_utf8(group).ok()?);
        i += len;
    }
    if out.len() == 14 && b.get(i) == Some(&b'.') {
        let fraction = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        out.push_str(&s[i..i + 1 + fraction]);
        i += 1 + fraction;
    }
    let rest = &s[i..];
    (rest.is_empty() || rest == "Z" || zone(rest)).then_some(out)
}

/// `s` with case folded, unless case counts.
fn fold(s: &str, case_sensitive: bool) -> Cow<'_, str> {
    if case_sensitive || !s.bytes().any(|b| b.is_ascii_uppercase() || b >= 0x80) {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.to_lowercase())
    }
}

/// Whether `needle` (lower case ASCII) is in `hay`, case ignored.
fn find_ascii_caseless(hay: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else { return true };
    let (lower, upper) = (first.to_ascii_lowercase(), first.to_ascii_uppercase());
    let mut from = 0;
    while let Some(p) = memchr2(lower, upper, &hay[from..]) {
        let at = from + p;
        if hay.len() - at < needle.len() {
            return false;
        }
        if hay[at..at + needle.len()].eq_ignore_ascii_case(needle) {
            return true;
        }
        from = at + 1;
    }
    false
}

/// The free text searched for, case folded.
struct TextSearch(String);

impl TextSearch {
    fn found_in(&self, hay: &[u8]) -> bool {
        if self.0.is_ascii() {
            find_ascii_caseless(hay, self.0.as_bytes())
        } else {
            String::from_utf8_lossy(hay).to_lowercase().contains(&self.0)
        }
    }
}

/// MSH-12 and OBX-2 as written, and the kind of value they make a path select.
type KnownKind = (Box<[u8]>, Box<[u8]>, Kind);

/// The separators a value searched is written with: component, repetition,
/// subcomponent.
const USUAL_SEPARATORS: [u8; 3] = [b'^', b'~', b'&'];

/// The component, repetition and subcomponent separators of a message.
fn separators(entry: &Entry) -> [u8; 3] {
    [entry.delimiters[1], entry.delimiters[2], entry.delimiters[4]]
}

/// `value`, written with the usual separators, with those of a message
/// that declares `to` instead.
fn with_separators(value: &str, to: [u8; 3]) -> String {
    value
        .chars()
        .map(|c| match USUAL_SEPARATORS.iter().position(|&u| c == u as char) {
            Some(k) => to[k] as char,
            None => c,
        })
        .collect()
}

/// The value searched and the `in` items, as one message reads them.
struct Needles {
    needle: String,
    items: Vec<String>,
}

/// A condition ready to test messages with.
struct Test<'q> {
    path: &'q FieldPath,
    /// The positive operator; `negated` turns the answer round.
    op: Op,
    negated: bool,
    case_sensitive: bool,
    /// The value searched and the `in` items, case folded unless case
    /// counts, with the usual separators.
    usual: Needles,
    /// Whether they hold a separator at all: if not, they read the same in
    /// every message.
    has_separator: bool,
    /// The same with the separators of messages that declare others: a
    /// handful of entries for a whole file.
    written: RefCell<Vec<([u8; 3], Needles)>>,
    date: Option<String>,
    number: Option<f64>,
    /// The kind of value the path selects, per version (and per OBX-2 for
    /// OBX-5): a handful of entries for a whole file.
    kinds: RefCell<Vec<KnownKind>>,
}

impl<'q> Test<'q> {
    fn new(c: &'q Condition) -> Self {
        let (op, negated) = c.op.positive();
        let needle = fold(&c.value, c.case_sensitive).into_owned();
        let items: Vec<String> = match op {
            Op::In => needle.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect(),
            _ => Vec::new(),
        };
        let (date, number) = if op.is_range() { (search_date(&c.value), number(&c.value)) } else { (None, None) };
        let needle = if op.is_range() { needle.trim().to_string() } else { needle };
        let has_separator = needle.bytes().chain(items.iter().flat_map(|i| i.bytes())).any(|b| USUAL_SEPARATORS.contains(&b));
        Self {
            path: &c.path,
            op,
            negated,
            case_sensitive: c.case_sensitive,
            usual: Needles { needle, items },
            has_separator,
            written: RefCell::new(Vec::new()),
            date,
            number,
            kinds: RefCell::new(Vec::new()),
        }
    }

    fn holds(&self, list: &MessageList, index: usize) -> bool {
        let entry = &list.entries[index];
        let mut seen = false;
        let mut found = false;
        list.each_value(index, self.path, |hit| {
            seen = true;
            found = self.test(list, entry, &hit);
            !found
        });
        // A field that is not there is empty.
        if !seen {
            found = !self.op.is_range() && self.test_text("", &self.usual);
        }
        found != self.negated
    }

    /// Calls `f` with the value searched as `entry`'s message reads it:
    /// with its own separators, unless `hit` is MSH-1 or MSH-2, read as
    /// written.
    fn needles<R>(&self, entry: &Entry, hit: &Hit, f: impl FnOnce(&Needles) -> R) -> R {
        let to = separators(entry);
        if !self.has_separator || hit.raw || to == USUAL_SEPARATORS {
            return f(&self.usual);
        }
        let mut written = self.written.borrow_mut();
        let at = match written.iter().position(|(s, _)| *s == to) {
            Some(at) => at,
            None => {
                let needles = Needles {
                    needle: with_separators(&self.usual.needle, to),
                    items: self.usual.items.iter().map(|i| with_separators(i, to)).collect(),
                };
                written.push((to, needles));
                written.len() - 1
            }
        };
        f(&written[at].1)
    }

    fn test(&self, list: &MessageList, entry: &Entry, hit: &Hit) -> bool {
        if !self.op.is_range() {
            let value = list.read(entry, hit);
            return self.needles(entry, hit, |n| self.test_text(&value, n));
        }
        let kind = self.kind(list, entry, hit);
        let value = match kind {
            Kind::StructuredNumber => {
                let second = nth_piece(hit.value, entry.delimiters[1], 1).unwrap_or_default();
                list.read(entry, &Hit { value: second, ..*hit })
            }
            _ => list.read(entry, hit),
        };
        self.needles(entry, hit, |n| self.compare(kind, &value, &n.needle)).is_some_and(|o| self.op.accepts(o))
    }

    fn test_text(&self, value: &str, n: &Needles) -> bool {
        let value = fold(value, self.case_sensitive);
        match self.op {
            Op::Empty => value.is_empty(),
            Op::Eq => *value == *n.needle,
            Op::Contains => value.contains(n.needle.as_str()),
            Op::StartsWith => value.starts_with(n.needle.as_str()),
            Op::In => n.items.iter().any(|i| *i == *value),
            _ => false,
        }
    }

    /// How a message's value compares with the one searched (`needle`, as
    /// that message reads it); `None` when they cannot be compared (an
    /// empty value, a date that is no date).
    fn compare(&self, kind: Kind, value: &str, needle: &str) -> Option<Ordering> {
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        match kind {
            Kind::Date => {
                let searched = self.date.as_deref()?;
                let digits = leading_date(value);
                if !digits.starts_with(|c: char| c.is_ascii_digit()) {
                    return None;
                }
                Some(digits.as_bytes()[..digits.len().min(searched.len())].cmp(searched.as_bytes()))
            }
            Kind::Number | Kind::StructuredNumber => number(value)?.partial_cmp(&self.number?),
            Kind::Other => match (number(value), self.number) {
                (Some(v), Some(s)) => v.partial_cmp(&s),
                _ => Some(fold(value, self.case_sensitive).as_ref().cmp(needle)),
            },
        }
    }

    fn kind(&self, list: &MessageList, entry: &Entry, hit: &Hit) -> Kind {
        let version = &list.text[entry.summary(Summary::Version).range()];
        let obx2: &[u8] = if self.path.segment == *b"OBX" && self.path.field == 5 {
            let field = nth_piece(hit.segment, entry.delimiters[0], 2).unwrap_or_default();
            nth_piece(field, entry.delimiters[1], 0).unwrap_or_default().trim_ascii()
        } else {
            b""
        };
        let mut kinds = self.kinds.borrow_mut();
        if let Some(&(_, _, kind)) = kinds.iter().find(|(v, o, _)| **v == *version && **o == *obx2) {
            return kind;
        }
        let kind = kind_of(
            self.path,
            &String::from_utf8_lossy(version),
            &String::from_utf8_lossy(obx2).to_ascii_uppercase(),
        );
        kinds.push((version.into(), obx2.into(), kind));
        kind
    }
}

/// A query ready to test messages with.
struct Compiled<'q> {
    text: Option<TextSearch>,
    tests: Vec<Test<'q>>,
    any: bool,
}

impl<'q> Compiled<'q> {
    fn new(query: &'q Query) -> Self {
        let text = query.text.trim();
        Self {
            text: (!text.is_empty()).then(|| TextSearch(text.to_lowercase())),
            tests: query.conditions.iter().map(Test::new).collect(),
            any: query.any,
        }
    }

    fn matches(&self, list: &MessageList, index: usize) -> bool {
        if let Some(text) = &self.text {
            let entry = &list.entries[index];
            if !text.found_in(&list.text[entry.range()]) && !text.found_in(&list.text[entry.log.range()]) {
                return false;
            }
        }
        if self.tests.is_empty() {
            true
        } else if self.any {
            self.tests.iter().any(|t| t.holds(list, index))
        } else {
            self.tests.iter().all(|t| t.holds(list, index))
        }
    }
}

/// A sort key. Empty values go last whichever way the column is sorted;
/// in a field path column, numbers go before text.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Number(u64),
    Real(Real),
    Text(String),
    Empty,
}

/// A number as HL7 writes one, ordered (never NaN: see [`number`]).
#[derive(Debug, Clone, Copy)]
struct Real(f64);

impl PartialEq for Real {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Real {}

impl PartialOrd for Real {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Real {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The kind of value a field path column holds, per version: a handful of
/// entries for a whole sort.
type ColumnKinds = Vec<(Box<[u8]>, Kind)>;

/// MSH-7 as a number of 14 digits (YYYYMMDDHHMMSS, zeros for what it
/// leaves out), its zone ignored: dates of different precisions sort
/// together.
fn date_key(raw: &[u8]) -> Option<u64> {
    let raw = raw.trim_ascii_start();
    let n = raw.iter().take_while(|b| b.is_ascii_digit()).count().min(14);
    if n == 0 {
        return None;
    }
    raw[..n].iter().chain(std::iter::repeat(&b'0')).take(14).try_fold(0u64, |acc, b| acc.checked_mul(10)?.checked_add(u64::from(b - b'0')))
}

impl MessageList {
    /// Calls `f` with each value `path` selects in message `index`, in
    /// order, until it returns false. Nothing for a message without that
    /// segment, or whose header cannot be read.
    pub(super) fn each_value(&self, index: usize, path: &FieldPath, mut f: impl FnMut(Hit<'_>) -> bool) {
        let entry = &self.entries[index];
        if entry.bad_header() {
            return;
        }
        let field_separator = entry.delimiters[0];
        let bytes = &self.text[entry.range()];
        let mut pos = 0;
        while pos < bytes.len() {
            let end = memchr2(b'\r', b'\n', &bytes[pos..]).map_or(bytes.len(), |p| pos + p);
            let line = &bytes[pos..end];
            let head = line.iter().position(|&b| !is_frame_byte(b)).unwrap_or(line.len());
            let tail = line.iter().rposition(|&b| !is_frame_byte(b)).map_or(head, |p| p + 1);
            let body = &line[head..tail.max(head)];
            if body.starts_with(&path.segment)
                && (body.len() == 3 || body[3] == field_separator)
                && !values_in(entry, body, path, &mut f)
            {
                return;
            }
            // A message has one MSH, its first line: another MSH line would
            // have started a message of its own. The rest need not be read.
            if path.segment == *b"MSH" {
                return;
            }
            pos = if bytes[end..].starts_with(b"\r\n") { end + 2 } else { end + 1 };
        }
    }

    /// A value as it reads: escapes resolved, except in MSH-1 and MSH-2.
    fn read(&self, entry: &Entry, hit: &Hit) -> String {
        let text = String::from_utf8_lossy(hit.value);
        if hit.raw {
            text.into_owned()
        } else {
            unescape(&text, &entry.delimiters())
        }
    }

    /// The first value `path` selects in message `index`, and how many of
    /// the others are not empty (other occurrences, other repetitions).
    pub(super) fn path_value(&self, index: usize, path: &FieldPath) -> (String, u32) {
        let entry = &self.entries[index];
        let mut first = None;
        let mut more = 0;
        self.each_value(index, path, |hit| {
            match first {
                None => first = Some(self.read(entry, &hit)),
                Some(_) if !hit.value.is_empty() => more += 1,
                Some(_) => {}
            }
            true
        });
        (first.unwrap_or_default(), more)
    }

    /// The rows `query` selects, in its order.
    ///
    /// A call for another query than the latest one, not answered from the
    /// cache, is a newer request: a scan still running for an older one
    /// (the user typed another letter) stops within [`CHECK_EVERY`]
    /// messages and returns [`Superseded`]. Calls for the same query (a
    /// page and the row of a message, asked for at once) do not stop each
    /// other. The last view is kept: the next page of the same query is not
    /// computed again.
    pub fn view(&self, query: &Query) -> Result<Arc<View>, Superseded> {
        if let Some((cached, view)) = self.cache.lock().unwrap().as_ref() {
            if cached == query {
                return Ok(view.clone());
            }
        }
        let generation = self.begin_for(query);
        let view = Arc::new(self.compute(query, Some(generation))?);
        let mut cache = self.cache.lock().unwrap();
        // A newer request may have finished first: the cache keeps its view.
        if self.generation.load(AtomicOrdering::SeqCst) == generation {
            *cache = Some((query.clone(), view.clone()));
        }
        Ok(view)
    }

    /// Starts a request: any scan running for an earlier one stops.
    fn begin(&self) -> u64 {
        self.generation.fetch_add(1, AtomicOrdering::SeqCst) + 1
    }

    /// Starts a request for `query`, or joins the latest one when it is for
    /// the same query and nothing newer has started since.
    fn begin_for(&self, query: &Query) -> u64 {
        let mut latest = self.latest.lock().unwrap();
        if let Some((q, generation)) = latest.as_ref() {
            if q == query && *generation == self.generation.load(AtomicOrdering::SeqCst) {
                return *generation;
            }
        }
        let generation = self.begin();
        *latest = Some((query.clone(), generation));
        generation
    }

    /// The rows `query` selects, for a writer of the whole view (a file of
    /// the messages, a CSV): the panel's own view when it is of that query,
    /// else one computed apart. That one neither stops a scan of the panel's
    /// nor is stopped by one: the user may type in the search box while a
    /// list of 50,000 messages is written.
    pub fn view_to_write(&self, query: &Query) -> Arc<View> {
        if let Some((cached, view)) = self.cache.lock().unwrap().as_ref() {
            if cached == query {
                return view.clone();
            }
        }
        Arc::new(self.compute(query, None).expect("a scan without a generation runs to the end"))
    }

    /// The rows `query` selects. With a `generation`, the scan stops once a
    /// newer request has started; without one, it runs to the end.
    fn compute(&self, query: &Query, generation: Option<u64>) -> Result<View, Superseded> {
        let live = || generation.is_none_or(|g| self.generation.load(AtomicOrdering::Relaxed) == g);
        if !query.is_filtered() && query.in_file_order() {
            return Ok(self.file_order());
        }
        let compiled = Compiled::new(query);
        let mut rows = Vec::new();
        for index in 0..self.entries.len() {
            if index % CHECK_EVERY == 0 && !live() {
                return Err(Superseded);
            }
            if compiled.matches(self, index) {
                rows.push(index as u32);
            }
        }
        match &query.sort {
            Some(sort) if sort.column == Column::Number => {
                if sort.descending {
                    rows.reverse();
                }
            }
            Some(sort) => {
                let mut keyed = Vec::with_capacity(rows.len());
                let mut kinds = ColumnKinds::new();
                for (n, &index) in rows.iter().enumerate() {
                    if n % CHECK_EVERY == 0 && !live() {
                        return Err(Superseded);
                    }
                    keyed.push((self.sort_key(index as usize, &sort.column, &mut kinds), index));
                }
                // Stable: rows with equal keys keep the order of the file.
                keyed.sort_by(|(a, _), (b, _)| match (a, b) {
                    (Key::Empty, Key::Empty) => Ordering::Equal,
                    (Key::Empty, _) => Ordering::Greater,
                    (_, Key::Empty) => Ordering::Less,
                    _ if sort.descending => b.cmp(a),
                    _ => a.cmp(b),
                });
                rows = keyed.into_iter().map(|(_, index)| index).collect();
            }
            None => {}
        }
        rows.shrink_to_fit();
        let messages = rows.len();
        Ok(View { rows, messages })
    }

    /// Every row in file order: messages, envelopes and text.
    fn file_order(&self) -> View {
        let mut rows = Vec::with_capacity(self.entries.len() + self.others.len());
        let mut others = self.others.iter().enumerate().peekable();
        for index in 0..self.entries.len() {
            while let Some((j, _)) = others.next_if(|(_, o)| o.before as usize <= index) {
                rows.push(j as u32 | OTHER_ROW);
            }
            rows.push(index as u32);
        }
        rows.extend(others.map(|(j, _)| j as u32 | OTHER_ROW));
        View { rows, messages: self.entries.len() }
    }

    fn sort_key(&self, index: usize, column: &Column, kinds: &mut ColumnKinds) -> Key {
        let entry = &self.entries[index];
        match column {
            Column::Number => Key::Number(index as u64),
            Column::Line => Key::Number(entry.line.into()),
            Column::Segments => Key::Number(entry.segments.into()),
            Column::Problems => Key::Number((entry.flags & flags::PROBLEMS).into()),
            Column::DateTime => date_key(&self.text[entry.summary(Summary::DateTime).range()]).map_or(Key::Empty, Key::Number),
            // A field the user added sorts by its data type, as the range
            // operators compare it: a date on 14 digits, a number as a
            // number (100 after 20), anything else as text, numbers first.
            Column::Path(path) => {
                let (value, _) = self.path_value(index, path);
                let value = value.trim();
                if value.is_empty() {
                    return Key::Empty;
                }
                let text = || Key::Text(fold(value, false).into_owned());
                match self.path_kind(index, path, kinds) {
                    Kind::Date => date_key(value.as_bytes()).map_or_else(text, Key::Number),
                    _ => number(value).map_or_else(text, |n| Key::Real(Real(n))),
                }
            }
            column => {
                let (value, _) = self.column_value(index, column);
                if value.is_empty() {
                    Key::Empty
                } else {
                    Key::Text(fold(&value, false).into_owned())
                }
            }
        }
    }

    /// The kind of value `path` selects in message `index`, from the
    /// catalogue of its version (OBX-5, whose type each OBX-2 names, is
    /// "other": its numbers still sort as numbers).
    fn path_kind(&self, index: usize, path: &FieldPath, kinds: &mut ColumnKinds) -> Kind {
        let version = &self.text[self.entries[index].summary(Summary::Version).range()];
        if let Some(&(_, kind)) = kinds.iter().find(|(v, _)| **v == *version) {
            return kind;
        }
        let kind = match kind_of(path, &String::from_utf8_lossy(version), "") {
            Kind::StructuredNumber => Kind::Other,
            kind => kind,
        };
        kinds.push((version.into(), kind));
        kind
    }

    #[cfg(test)]
    pub(crate) fn begin_request(&self) -> u64 {
        self.begin()
    }

    #[cfg(test)]
    pub(crate) fn begin_request_for(&self, query: &Query) -> u64 {
        self.begin_for(query)
    }

    #[cfg(test)]
    pub(crate) fn compute_for(&self, query: &Query, generation: u64) -> Result<View, Superseded> {
        self.compute(query, Some(generation))
    }
}

/// The catalogue's name for what `path` selects in a message of `version`:
/// the field's, then its component's and subcomponent's (`Universal
/// Service Identifier › Text`); empty for a field the catalogue does not
/// know (a Z-segment).
pub(super) fn path_name(path: &FieldPath, version: &str) -> String {
    let catalogue = schema::for_declared(version);
    let Some(field) = catalogue.field(path.segment(), path.field as usize) else {
        return String::new();
    };
    let mut names = vec![field.name.as_str()];
    let mut data_type = field.data_type.as_str();
    for position in [path.component, path.subcomponent].into_iter().flatten() {
        match catalogue.component(data_type, position as usize) {
            Some(c) => {
                names.push(&c.name);
                data_type = &c.data_type;
            }
            None => break,
        }
    }
    names.join(" › ")
}

impl MessageList {
    /// `value` as message `index` reads it, with the usual separators
    /// (`^`, `~`, `&`) in place of its own: the way a value searched is
    /// written. `None` when it holds one of the usual separators as data
    /// (a `^` in a message whose component separator is `#`): written so,
    /// it would stand for that message's separator, and find another value.
    fn with_usual_separators(&self, index: usize, value: String) -> Option<String> {
        let own = separators(&self.entries[index]);
        if own == USUAL_SEPARATORS {
            return Some(value);
        }
        value
            .chars()
            .map(|c| match own.iter().position(|&o| c == o as char) {
                Some(k) => Some(USUAL_SEPARATORS[k] as char),
                None if USUAL_SEPARATORS.iter().any(|&u| c == u as char) => None,
                None => Some(c),
            })
            .collect()
    }

    /// The condition "Filter by this value" adds for message `index`'s
    /// cell in `column`: the field the column shows, equal to the message's
    /// value (empty: "is empty"), written with the usual separators.
    /// - Type: `MSH-9 ^= ADT^A01` (the trigger event's structure, MSH-9.3,
    ///   may follow), or `MSH-9.1 = ACK` without an event.
    /// - Sender and receiver: the application (MSH-3.1, MSH-5.1), or the
    ///   facility when the application is empty.
    /// - Patient: the family name, PID-5.1; patient ID: PID-3.1.
    ///
    /// `None` for a column that is no field (number, line, segments, the
    /// flags, the log line), for a message whose header cannot be read, and
    /// for a value no condition can name (see [`Self::with_usual_separators`]).
    pub fn cell_condition(&self, index: usize, column: &Column) -> Option<Condition> {
        if self.entries.get(index)?.bad_header() {
            return None;
        }
        let path = |p: &str| p.parse::<FieldPath>().expect("a valid path");
        let first = |p: &str| self.with_usual_separators(index, self.path_value(index, &path(p)).0);
        let equal = |p: &str, value: String| Condition::new(path(p), Op::Eq, value);
        let either = |(a, a_value): (&str, &str), (b, b_value): (&str, &str)| -> Option<Condition> {
            let (v, w) = (first(a_value)?, first(b_value)?);
            Some(if v.is_empty() && !w.is_empty() { equal(b, w) } else { equal(a, v) })
        };
        Some(match column {
            Column::DateTime => equal("MSH-7", first("MSH-7")?),
            Column::Type => {
                let (kind, event) = (first("MSH-9(1).1")?, first("MSH-9(1).2")?);
                if event.is_empty() {
                    equal("MSH-9.1", kind)
                } else {
                    Condition::new(path("MSH-9"), Op::StartsWith, format!("{kind}^{event}"))
                }
            }
            Column::ControlId => equal("MSH-10", first("MSH-10")?),
            Column::Sender => either(("MSH-3.1", "MSH-3(1).1"), ("MSH-4.1", "MSH-4(1).1"))?,
            Column::Receiver => either(("MSH-5.1", "MSH-5(1).1"), ("MSH-6.1", "MSH-6(1).1"))?,
            Column::Version => equal("MSH-12.1", first("MSH-12(1).1")?),
            Column::PatientId => equal("PID-3.1", first("PID-3(1).1")?),
            Column::Patient => equal("PID-5.1", first("PID-5(1).1")?),
            Column::Path(p) => {
                let (value, _) = self.path_value(index, p);
                let value = if p.is_delimiter_field() { value } else { self.with_usual_separators(index, value)? };
                Condition::new(*p, Op::Eq, value)
            }
            Column::Number | Column::Line | Column::Segments | Column::Problems | Column::Log => return None,
        })
    }
}

/// The values `path` selects in one segment line (`body`), given to `f`
/// until it returns false; false then.
fn values_in(entry: &Entry, body: &[u8], path: &FieldPath, f: &mut impl FnMut(Hit<'_>) -> bool) -> bool {
    let [field_separator, component, repetition, _, subcomponent] = entry.delimiters;
    let header = is_header_type(&path.segment);
    // MSH-1 is the separator after "MSH"; split on it, the line is "MSH",
    // MSH-2, MSH-3…, while another segment's is "PID", PID-1, PID-2…
    let field = match (header, path.field) {
        (true, 1) => body.get(3..4),
        (true, n) => nth_piece(body, field_separator, n as usize - 1),
        (false, n) => nth_piece(body, field_separator, n as usize),
    }
    .unwrap_or_default();
    if path.is_delimiter_field() {
        return f(Hit { value: field, segment: body, raw: true });
    }
    // The component, or subcomponent, of one repetition.
    fn select<'a>(rep: &'a [u8], path: &FieldPath, component: u8, subcomponent: u8) -> &'a [u8] {
        let mut v = rep;
        if let Some(c) = path.component {
            v = nth_piece(v, component, c as usize - 1).unwrap_or_default();
        }
        if let Some(s) = path.subcomponent {
            v = nth_piece(v, subcomponent, s as usize - 1).unwrap_or_default();
        }
        v
    }
    let select = |rep| select(rep, path, component, subcomponent);
    if let Some(r) = path.repetition {
        let rep = nth_piece(field, repetition, r as usize - 1).unwrap_or_default();
        return f(Hit { value: select(rep), segment: body, raw: false });
    }
    let mut from = 0;
    loop {
        let to = memchr(repetition, &field[from..]).map_or(field.len(), |p| from + p);
        if !f(Hit { value: select(&field[from..to]), segment: body, raw: false }) {
            return false;
        }
        if to == field.len() {
            return true;
        }
        from = to + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_accepts_what_hl7_writes_only() {
        for (s, n) in [("5", 5.0), ("5.", 5.0), (".5", 0.5), ("-.5", -0.5), ("+5", 5.0), (" 13.5 ", 13.5)] {
            assert_eq!(number(s), Some(n), "{s}");
        }
        for s in ["", "1e3", "inf", "NaN", "5,5", "<5", "."] {
            assert_eq!(number(s), None, "{s}");
        }
    }

    #[test]
    fn dates_searched_are_hl7_digits_or_iso() {
        let d = |s: &str| search_date(s);
        assert_eq!(d("20260302").as_deref(), Some("20260302"));
        assert_eq!(d(" 202603021015 ").as_deref(), Some("202603021015"));
        assert_eq!(d("20260302101501.5+0100").as_deref(), Some("20260302101501.5"), "zone dropped");
        assert_eq!(d("20260302-0500").as_deref(), Some("20260302"));
        assert_eq!(d("2026").as_deref(), Some("2026"));
        assert_eq!(d("2026-03-02").as_deref(), Some("20260302"));
        assert_eq!(d("2026-03").as_deref(), Some("202603"));
        assert_eq!(d("2026-03-02T10:15").as_deref(), Some("202603021015"));
        assert_eq!(d("2026-03-02 10:15:01.25Z").as_deref(), Some("20260302101501.25"));
        assert_eq!(d("2026-03-02T10:15:01+01:00").as_deref(), Some("20260302101501"));
        for s in ["", "March", "02/03/2026", "2026-3-2", "2026-03-02X", "20260302 garbage"] {
            assert_eq!(d(s), None, "{s}");
        }
    }

    #[test]
    fn dates_sort_on_fourteen_digits() {
        assert_eq!(date_key(b"20260302"), Some(20260302000000));
        assert_eq!(date_key(b"20260302101501.1234+0100"), Some(20260302101501));
        assert_eq!(date_key(b"202603021015019999"), Some(20260302101501));
        assert_eq!(date_key(b""), None);
        assert_eq!(date_key(b"^x"), None);
    }

    #[test]
    fn caseless_search_finds_ascii_in_any_text() {
        assert!(find_ascii_caseless(b"PID|1||x||Rossi^MARIO", b"mario"));
        assert!(find_ascii_caseless("Müller MARIO".as_bytes(), b"mario"));
        assert!(!find_ascii_caseless(b"MARI", b"mario"));
        assert!(find_ascii_caseless(b"718-7", b"718-7"));
        assert!(find_ascii_caseless(b"anything", b""));
    }
}
