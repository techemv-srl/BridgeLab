//! What the list writes out: the messages a view shows, as a file of
//! messages (the panel's Export → *Save the messages shown to a new file*),
//! and its rows as CSV (*Export the list as CSV*). Both take the whole view
//! in its order (see [`MessageList::view_to_write`]) and read the list's
//! own copy of the text: the frontend sends no text.

use memchr::memchr2;
use serde::Deserialize;

use super::query::{Column, FieldPath, Query, RowRef};
use super::{flags, MessageList};
use crate::parser::hl7::export::csv_cell;

/// The words of a CSV that are in the user's language: the frontend gives
/// them. Missing ones are in English.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CsvLabels {
    /// One for each column, in order: its header as the panel names it. A
    /// field column's header is its path and the catalogue's name for it,
    /// whatever is given here.
    pub titles: Vec<String>,
    /// The ⚠ column of a message whose header cannot be read: `{reason}`
    /// stands for why.
    pub bad_header: String,
    /// The ⚠ column of a message whose MSH-18 names another charset than
    /// the text's: `{charset}` stands for the one it names.
    pub other_charset: String,
    /// The names of the rows under the table that say what the list was
    /// filtered by.
    pub filter: String,
    pub search: String,
}

impl Default for CsvLabels {
    fn default() -> Self {
        Self {
            titles: Vec::new(),
            bad_header: "The header cannot be read: {reason}".into(),
            other_charset: "MSH-18 declares {charset}, not the charset the text was read in.".into(),
            filter: "Filter".into(),
            search: "Search".into(),
        }
    }
}

/// A summary column's header when none is given: the panel's English one.
fn english_title(column: &Column) -> &'static str {
    match column {
        Column::Number => "#",
        Column::Line => "Line",
        Column::DateTime => "Date/time",
        Column::Type => "Type",
        Column::ControlId => "Control ID",
        Column::Sender => "Sender",
        Column::PatientId => "Patient ID",
        Column::Patient => "Patient",
        Column::Log => "Log line",
        Column::Problems => "Problems",
        Column::Receiver => "Receiver",
        Column::Version => "Version",
        Column::Segments => "Segments",
        Column::Path(_) => "",
    }
}

/// One CSV row: every cell quoted and safe from formulas, as the other
/// CSV exports write them.
fn push_row<'a>(out: &mut String, cells: impl IntoIterator<Item = &'a str>) {
    for (k, cell) in cells.into_iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push_str(&csv_cell(cell));
    }
    out.push('\n');
}

impl MessageList {
    /// The line ending the text's messages use: the one that ends the first
    /// message's MSH line (a log may end its own lines with another), else
    /// the first in the text; CR, which ends HL7 segments, for a text that
    /// has none.
    pub fn line_ending(&self) -> &'static str {
        let text = self.text();
        let from = self.entries().first().map_or(0, |e| e.start as usize);
        let at = memchr2(b'\r', b'\n', &text[from..]).map(|p| from + p).or_else(|| memchr2(b'\r', b'\n', text));
        match at {
            Some(p) if text[p..].starts_with(b"\r\n") => "\r\n",
            Some(p) if text[p] == b'\n' => "\n",
            _ => "\r",
        }
    }

    /// What *Save the messages shown* writes: the messages `query` shows, in
    /// its order, each as it is in the text (from its MSH to its last
    /// segment) and ended by the text's line ending; and how many.
    ///
    /// No log line or prefix, no text between messages, no batch envelope:
    /// a BTS or FTS would declare a count the file no longer holds. A
    /// message whose header cannot be read is written too, as it is: the
    /// list shows it as a message, and the file keeps it to be mended.
    pub fn messages_shown(&self, query: &Query) -> (String, usize) {
        let view = self.view_to_write(query);
        let eol = self.line_ending();
        let shown = || {
            view.iter().filter_map(|r| match r {
                RowRef::Message(i) => Some(i),
                RowRef::Other(_) => None,
            })
        };
        let len = shown().map(|i| self.entries()[i].range().len() + eol.len()).sum();
        let mut out = String::with_capacity(len);
        let mut count = 0;
        for i in shown() {
            // The text is UTF-8 (decoded on input), and a message is cut at
            // line ends, never inside a character.
            out.push_str(&String::from_utf8_lossy(self.message_bytes(i)));
            out.push_str(eol);
            count += 1;
        }
        (out, count)
    }

    /// What *Export the list as CSV* writes: the rows `query` selects, in its
    /// order, with `columns` in theirs, and how many rows. UTF-8 with a
    /// byte-order mark (spreadsheets read accented letters right only with
    /// it), a header row, a row for each row of the view, and, when the
    /// list is searched or filtered, a blank row and then a row for each:
    /// `"Search","rossi"`, `"Filter","PID-8 = F and MSH-9 ^= ORU"` (the
    /// filter's text form, as the panel writes it).
    ///
    /// Each cell holds the whole value, not the panel's cut to 120
    /// characters: that cut keeps a row on one line of the panel, while the
    /// CSV is read by a spreadsheet or a program, which need the value
    /// itself. A field column holds the first value of the field, as the
    /// panel does; MSH-7 is as written, the way the filters compare it.
    /// The ⚠ column says why a message is marked.
    ///
    /// In the order of the file, unfiltered, envelope and text rows are
    /// among the rows, as in the panel: the line as written (the text's
    /// first line) under the first column that is not the line or ⚠, and
    /// its line number under *Line*.
    pub fn csv(&self, query: &Query, columns: &[Column], labels: &CsvLabels) -> (String, usize) {
        let view = self.view_to_write(query);
        let names = self.column_names(columns);
        let headers: Vec<String> = columns
            .iter()
            .enumerate()
            .map(|(k, column)| match column {
                Column::Path(path) => format!("{path} {}", names[k]).trim_end().to_string(),
                _ => labels.titles.get(k).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| english_title(column).to_string()),
            })
            .collect();
        let mut out = String::from("\u{FEFF}");
        push_row(&mut out, headers.iter().map(String::as_str));
        let text_at = columns.iter().position(|c| !matches!(c, Column::Line | Column::Problems));
        let mut cells: Vec<String> = Vec::with_capacity(columns.len());
        for row in view.iter() {
            cells.clear();
            match row {
                RowRef::Message(i) => {
                    for column in columns {
                        cells.push(match column {
                            Column::Problems => self.problems(i, labels),
                            column => self.column_value(i, column).0,
                        });
                    }
                }
                RowRef::Other(j) => {
                    let other = &self.others()[j];
                    let bytes = &self.text()[other.range()];
                    let first = memchr2(b'\r', b'\n', bytes).map_or(bytes, |p| &bytes[..p]);
                    for (k, column) in columns.iter().enumerate() {
                        cells.push(match column {
                            Column::Line => (other.line + 1).to_string(),
                            _ if Some(k) == text_at => String::from_utf8_lossy(first).into_owned(),
                            _ => String::new(),
                        });
                    }
                }
            }
            push_row(&mut out, cells.iter().map(String::as_str));
        }
        let search = query.text.trim();
        let filter = query.filter_text();
        if !search.is_empty() || !filter.is_empty() {
            out.push('\n');
            if !search.is_empty() {
                push_row(&mut out, [labels.search.as_str(), search]);
            }
            if !filter.is_empty() {
                push_row(&mut out, [labels.filter.as_str(), filter.as_str()]);
            }
        }
        (out, view.len())
    }

    /// Why message `index` is marked (the ⚠ column), in the user's words.
    fn problems(&self, index: usize, labels: &CsvLabels) -> String {
        let mut out = Vec::new();
        if let Some(reason) = self.bad_header_reason(index) {
            out.push(labels.bad_header.replace("{reason}", &reason));
        }
        if self.entries()[index].flags & flags::OTHER_CHARSET != 0 {
            let path: FieldPath = "MSH-18(1).1".parse().expect("a valid path");
            out.push(labels.other_charset.replace("{charset}", &self.path_value(index, &path).0));
        }
        out.join(" ")
    }
}
