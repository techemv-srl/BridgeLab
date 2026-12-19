//! Pages of a view, as the list panel draws them: a row for each message,
//! envelope line or run of text, with the cells of the columns asked for.
//! The panel asks for the pages that come into view, a few hundred rows at
//! a time, never for the whole list.

use memchr::memchr2;
use serde::Serialize;

use super::query::{path_name, Column, FieldPath, Query, RowRef, Superseded};
use super::{flags, utf16_len, Cell, EnvelopeFields, MessageList, OtherKind};
use crate::parser::hl7::lexer::is_frame_byte;

/// The most rows one page holds.
pub const MAX_PAGE: usize = 1000;

/// Rows `offset..` of the view a query selects.
#[derive(Debug, Clone, Serialize)]
pub struct Page {
    /// Rows in the whole view.
    pub total: usize,
    /// How many of them are messages.
    pub messages: usize,
    pub offset: usize,
    pub rows: Vec<PageRow>,
    /// One for each column asked for: the catalogue's name of a field the
    /// user added, empty for the others (see [`MessageList::column_names`]).
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageRow {
    Message(MessageRow),
    Envelope(EnvelopeRow),
    Text(TextRow),
}

/// A message: where it is in the text, and its cells.
#[derive(Debug, Clone, Serialize)]
pub struct MessageRow {
    /// Its index among the list's messages, from 0: the number shown is
    /// one more.
    pub index: u32,
    /// 0-based lines of its MSH and of its last segment.
    pub line: u32,
    pub last_line: u32,
    /// Column of the `M` and length of the MSH segment on its line, in
    /// UTF-16 units: what the editor selects.
    pub col: u32,
    pub width: u32,
    /// The MSH's segment when the whole text is parsed as one message: the
    /// tree node to select.
    pub seg_ordinal: u32,
    /// See [`flags`].
    pub flags: u8,
    /// One cell for each column asked for, in that order.
    pub cells: Vec<Cell>,
    /// PID-5(1) as it reads, which the patient column shows reordered.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What MSH-18 declares, when that is another charset than the text's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charset: Option<String>,
    /// Why the header cannot be read, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bad_header: Option<String>,
}

/// An FHS, BHS, BTS or FTS line.
#[derive(Debug, Clone, Serialize)]
pub struct EnvelopeRow {
    /// Its index among the list's envelope and text rows.
    pub other: u32,
    pub envelope: OtherKind,
    pub line: u32,
    #[serde(flatten)]
    pub fields: EnvelopeFields,
}

/// Lines of text between messages.
#[derive(Debug, Clone, Serialize)]
pub struct TextRow {
    pub other: u32,
    pub line: u32,
    pub last_line: u32,
    /// Lines that are not blank.
    pub lines: u32,
    /// Its first line.
    pub preview: Cell,
}

impl MessageList {
    /// Up to `limit` rows (at most [`MAX_PAGE`]) of the view `query`
    /// selects, from row `offset`, with the cells of `columns`.
    pub fn page(&self, query: &Query, columns: &[Column], offset: usize, limit: usize) -> Result<Page, Superseded> {
        let view = self.view(query)?;
        let end = view.len().min(offset.saturating_add(limit.min(MAX_PAGE)));
        let rows = (offset.min(end)..end).filter_map(|r| view.get(r)).map(|r| self.page_row(r, columns)).collect();
        Ok(Page { total: view.len(), messages: view.messages(), offset, rows, names: self.column_names(columns) })
    }

    /// The catalogue's name of each field path column (`OBR-4.2`: "Universal
    /// Service Identifier › Text"), in the version of the list's first
    /// message that can be read; empty for the summary columns, which have
    /// names of their own.
    pub fn column_names(&self, columns: &[Column]) -> Vec<String> {
        let version = self.entries().iter().position(|e| !e.bad_header()).map(|i| self.cell(i, &Column::Version).value).unwrap_or_default();
        columns
            .iter()
            .map(|c| match c {
                Column::Path(p) => path_name(p, &version),
                _ => String::new(),
            })
            .collect()
    }

    /// The row of message `index` in the view `query` selects, if it is in it.
    pub fn locate(&self, query: &Query, index: usize) -> Result<Option<usize>, Superseded> {
        let view = self.view(query)?;
        let row = view.iter().position(|r| r == RowRef::Message(index));
        Ok(row)
    }

    fn page_row(&self, row: RowRef, columns: &[Column]) -> PageRow {
        match row {
            RowRef::Message(i) => PageRow::Message(self.message_row(i, columns)),
            RowRef::Other(j) => {
                let other = &self.others()[j];
                match other.kind {
                    OtherKind::Text => PageRow::Text(TextRow {
                        other: j as u32,
                        line: other.line,
                        last_line: other.last_line,
                        lines: other.lines,
                        preview: self.text_preview(j),
                    }),
                    kind => PageRow::Envelope(EnvelopeRow {
                        other: j as u32,
                        envelope: kind,
                        line: other.line,
                        fields: self.envelope_fields(j),
                    }),
                }
            }
        }
    }

    fn message_row(&self, index: usize, columns: &[Column]) -> MessageRow {
        let entry = &self.entries()[index];
        let path = |p: &str| p.parse::<FieldPath>().expect("a valid path");
        let name = if columns.contains(&Column::Patient) { self.path_value(index, &path("PID-5(1)")).0 } else { String::new() };
        let charset = (entry.flags & flags::OTHER_CHARSET != 0).then(|| self.path_value(index, &path("MSH-18(1).1")).0);
        MessageRow {
            index: index as u32,
            line: entry.line,
            last_line: entry.last_line,
            col: entry.col,
            width: self.msh_width(index),
            seg_ordinal: entry.seg_ordinal,
            flags: entry.flags,
            cells: columns.iter().map(|c| self.cell(index, c)).collect(),
            name,
            charset,
            bad_header: self.bad_header_reason(index),
        }
    }

    /// The length of message `index`'s MSH segment in UTF-16 units: its
    /// line, without the MLLP bytes that may end it.
    fn msh_width(&self, index: usize) -> u32 {
        let bytes = self.message_bytes(index);
        let line = &bytes[..memchr2(b'\r', b'\n', bytes).unwrap_or(bytes.len())];
        let end = line.iter().rposition(|&b| !is_frame_byte(b)).map_or(0, |p| p + 1);
        utf16_len(&line[..end])
    }
}
