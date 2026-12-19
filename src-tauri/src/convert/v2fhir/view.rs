//! Reading values out of a parsed v2 message for conversion.
//!
//! The parser keeps byte ranges (segment, field, repetition, component,
//! subcomponent); this module walks them as one kind of node, [`Val`], at
//! any of the three value levels, so that a data type map applies the same
//! way to a field repetition (whose parts are components) and to a
//! component (whose parts are subcomponents). Below a subcomponent there is
//! nothing to split: its first part is itself, as HL7 reads a simple value
//! sent where a composite is expected.

use encoding_rs::Encoding;

use crate::parser::hl7::delimiters::Delimiters;
use crate::parser::hl7::escape::{to_text, KeptEscape};
use crate::parser::hl7::message::{ComponentIndex, FieldIndex, Hl7Message, RepetitionIndex, Span};

use super::report::Position;

/// The HL7 null: the field is sent, and empty on purpose.
pub(crate) const HL7_NULL: &str = "\"\"";

/// The message, with what reading its values needs.
pub(crate) struct View<'m> {
    pub msg: &'m Hl7Message,
    pub delimiters: Delimiters,
    /// MSH-18's character set, for `\X…\` escapes.
    pub charset: Option<&'static Encoding>,
}

impl<'m> View<'m> {
    pub fn new(msg: &'m Hl7Message) -> View<'m> {
        let mut view = View { msg, delimiters: msg.delimiters, charset: None };
        if let Some(msh) = msg.segments.iter().position(|s| s.segment_type == "MSH") {
            // MSH-18 may repeat (code extension sets); the first value is
            // the message's default character set.
            let name = view.field(msh, 18).and_then(|f| f.first_valued()).map(|r| r.first_raw().to_string());
            view.charset = name.as_deref().and_then(crate::parser::hl7::charset::encoding_for_hl7);
        }
        view
    }

    pub fn segment_type(&self, index: usize) -> &'m str {
        &self.msg.segments[index].segment_type
    }

    /// A field of a segment, 1-based (MSH-1 is the field separator).
    pub fn field(&self, segment: usize, field: u32) -> Option<FieldView<'m>> {
        if field == 0 {
            return None;
        }
        let seg = self.msg.segments.get(segment)?;
        let f = seg.fields.get(field as usize - 1).filter(|f| f.position == field as usize)?;
        Some(FieldView {
            raw: &self.msg.raw,
            field: f,
            segment: segment as u32,
            number: field as u16,
            delimiter_field: is_delimiter_field(&seg.segment_type, field),
            separators: [self.delimiters.component, self.delimiters.subcomponent],
        })
    }

    /// The text of a value with its escapes resolved, and the escapes kept.
    pub fn text_of(&self, raw: &str) -> (String, Vec<KeptEscape>) {
        to_text(raw, &self.delimiters, self.charset)
    }
}

/// MSH-1 and MSH-2 (and their FHS/BHS twins) are the delimiters themselves.
fn is_delimiter_field(segment_type: &str, field: u32) -> bool {
    matches!(segment_type, "MSH" | "FHS" | "BHS") && field <= 2
}

/// One field of a segment occurrence.
#[derive(Clone, Copy)]
pub(crate) struct FieldView<'m> {
    raw: &'m [u8],
    field: &'m FieldIndex,
    segment: u32,
    number: u16,
    delimiter_field: bool,
    /// The component and subcomponent separators, which split a value but
    /// are no part of it.
    separators: [u8; 2],
}

impl<'m> FieldView<'m> {
    /// Repetition `n` (1-based).
    pub fn rep(&self, n: usize) -> Option<Val<'m>> {
        let r = self.field.repetitions.get(n.checked_sub(1)?)?;
        let position = Position::field(self.segment, self.number, n as u16);
        Some(Val { raw: self.raw, node: Node::Rep(r, self.delimiter_field), position, separators: self.separators })
    }

    /// The repetitions that hold a value (the HL7 null `""` counts), with
    /// their numbers.
    pub fn valued_reps(&self) -> impl Iterator<Item = (usize, Val<'m>)> + '_ {
        (1..=self.field.repetitions.len()).filter_map(|n| self.rep(n)).filter(|v| v.is_sent()).map(|v| (v.position.repetition as usize, v))
    }

    /// How many repetitions hold a value (`LST.COUNT`).
    pub fn count(&self) -> usize {
        self.valued_reps().filter(|(_, v)| v.is_valued()).count()
    }

    /// The `k`-th repetition holding a value (1-based), with its number.
    /// Empty and HL7 null repetitions are skipped, so `a~b`, `~a~b`, `a~~b`
    /// and `""~a~b` all have `a` first and `b` second: the converter numbers
    /// a field's instances this way, never by where a value sits.
    pub fn nth_valued(&self, k: usize) -> Option<(usize, Val<'m>)> {
        self.valued_reps().filter(|(_, v)| v.is_valued()).nth(k.checked_sub(1)?)
    }

    /// The first repetition holding a value (see [`FieldView::nth_valued`]).
    pub fn first_valued(&self) -> Option<Val<'m>> {
        self.nth_valued(1).map(|(_, v)| v)
    }
}

#[derive(Clone, Copy)]
enum Node<'m> {
    /// A field repetition; `true` for MSH-1/MSH-2, which are not split.
    Rep(&'m RepetitionIndex, bool),
    Comp(&'m ComponentIndex),
    Sub(Span),
    /// A part the message does not send.
    Empty,
}

/// A value at any level: a field repetition, a component or a subcomponent.
#[derive(Clone, Copy)]
pub(crate) struct Val<'m> {
    raw: &'m [u8],
    node: Node<'m>,
    pub position: Position,
    separators: [u8; 2],
}

impl<'m> Val<'m> {
    fn span(&self) -> Option<Span> {
        match self.node {
            Node::Rep(r, _) => Some(r.span),
            Node::Comp(c) => Some(c.span),
            Node::Sub(s) => Some(s),
            Node::Empty => None,
        }
    }

    /// The value as sent, delimiters and escapes included.
    pub fn raw(&self) -> &'m str {
        self.span().map(|s| s.as_str(self.raw)).unwrap_or("")
    }

    /// Part `n` (1-based) one level down: a component of a repetition, a
    /// subcomponent of a component. A subcomponent's first part is itself.
    pub fn part(&self, n: u32) -> Val<'m> {
        let mut position = self.position;
        let node = match self.node {
            Node::Rep(_, true) if n == 1 => return *self,
            Node::Rep(r, false) => r.components.get(n as usize - 1).map(Node::Comp).unwrap_or(Node::Empty),
            // A component without subcomponents is its own first part, at
            // its own position: what a report of its leaves names.
            Node::Comp(c) if c.subcomponents.is_empty() && n == 1 => return *self,
            Node::Comp(c) if c.subcomponents.is_empty() => Node::Empty,
            Node::Comp(c) => c.subcomponents.get(n as usize - 1).map(|s| Node::Sub(s.span)).unwrap_or(Node::Empty),
            Node::Sub(_) if n == 1 => return *self,
            _ => Node::Empty,
        };
        match self.node {
            Node::Rep(..) => position.component = n as u16,
            Node::Comp(_) => position.subcomponent = n as u16,
            _ => {}
        }
        Val { raw: self.raw, node, position, separators: self.separators }
    }

    /// The first simple value inside: what a primitive reads from a
    /// composite (TS.1 of a TS, the identifier of a CWE).
    pub fn first(&self) -> Val<'m> {
        match self.node {
            Node::Rep(_, false) => self.part(1).first(),
            Node::Comp(c) if !c.subcomponents.is_empty() => self.part(1),
            _ => *self,
        }
    }

    /// The raw text of the first simple value.
    pub fn first_raw(&self) -> &'m str {
        self.first().raw()
    }

    /// Whether the message sends anything here, the HL7 null included: a
    /// character that is neither blank nor a separator splitting the value.
    pub fn is_sent(&self) -> bool {
        let Some(span) = self.span() else { return false };
        let bytes = &self.raw[span.start..span.end];
        match self.node {
            // MSH-1 and MSH-2 are separators, and their own value.
            Node::Rep(_, true) => bytes.iter().any(|b| !b.is_ascii_whitespace()),
            _ => bytes.iter().any(|b| !b.is_ascii_whitespace() && !self.separators.contains(b)),
        }
    }

    /// The HL7 null `""`: sent, and empty on purpose.
    pub fn is_null(&self) -> bool {
        self.raw().trim() == HL7_NULL
    }

    /// Whether there is a value to convert: sent and not the HL7 null.
    pub fn is_valued(&self) -> bool {
        self.is_sent() && !self.is_null()
    }

    /// Every leaf that holds a value, with its position: what a report of
    /// unconverted values walks.
    pub fn valued_leaves(&self, out: &mut Vec<Val<'m>>) {
        match self.node {
            Node::Rep(r, false) => {
                for n in 1..=r.components.len() as u32 {
                    self.part(n).valued_leaves(out);
                }
            }
            Node::Comp(c) if !c.subcomponents.is_empty() => {
                for n in 1..=c.subcomponents.len() as u32 {
                    self.part(n).valued_leaves(out);
                }
            }
            Node::Empty => {}
            _ => {
                if self.is_sent() {
                    out.push(*self);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::hl7::lexer::Hl7Lexer;

    fn parse(s: &str) -> Hl7Message {
        Hl7Lexer::new().parse(s.as_bytes().to_vec()).unwrap()
    }

    #[test]
    fn values_split_into_parts_at_every_level() {
        let msg = parse("MSH|^~\\&|A|B|||||ADT^A01|1|P|2.5\rPID|1||123^^^HOSP&1.2.3&ISO^MR~456||DOE^JOHN|\"\"|^^");
        let v = View::new(&msg);
        let pid3 = v.field(1, 3).unwrap();
        assert_eq!(pid3.count(), 2);
        let rep = pid3.rep(1).unwrap();
        assert_eq!(rep.part(1).raw(), "123");
        let hd = rep.part(4);
        assert_eq!(hd.part(2).raw(), "1.2.3");
        assert_eq!(hd.part(3).position, Position { segment_index: 1, field: 3, repetition: 1, component: 4, subcomponent: 3 });
        // A simple value's first part is itself, at its own position;
        // others are empty.
        assert_eq!(rep.part(1).part(1).raw(), "123");
        assert_eq!(rep.part(1).part(1).position, rep.part(1).position);
        assert!(!rep.part(1).part(2).is_sent());
        assert_eq!(pid3.rep(2).unwrap().first_raw(), "456");
        // The HL7 null is sent but not valued; only delimiters is not sent.
        let pid6 = v.field(1, 6).unwrap().rep(1).unwrap();
        assert!(pid6.is_sent() && pid6.is_null() && !pid6.is_valued());
        assert!(!v.field(1, 7).unwrap().rep(1).unwrap().is_sent());
        assert!(v.field(1, 8).is_none());
        // MSH-2 is one value, delimiters and all.
        assert_eq!(v.field(0, 2).unwrap().rep(1).unwrap().first_raw(), "^~\\&");
        assert_eq!(v.field(0, 9).unwrap().rep(1).unwrap().part(2).raw(), "A01");
        let mut leaves = Vec::new();
        rep.valued_leaves(&mut leaves);
        let raws: Vec<&str> = leaves.iter().map(|l| l.raw()).collect();
        assert_eq!(raws, ["123", "HOSP", "1.2.3", "ISO", "MR"]);
    }
}
