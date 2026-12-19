//! What a conversion tells its user besides the Bundle: notes, and the
//! message's values that did not make it into the Bundle, with why.
//!
//! Codes are stable identifiers (the app translates them); `message` is an
//! English rendering with the parameters filled in, for the CLI and logs.

use std::collections::BTreeMap;

use serde::Serialize;

/// A place in the v2 message. Numbers are 1-based as HL7 writes them,
/// except `segment_index`, the segment's 0-based position in the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Position {
    pub segment_index: u32,
    pub field: u16,
    pub repetition: u16,
    pub component: u16,
    pub subcomponent: u16,
}

impl Position {
    pub fn segment(segment_index: u32) -> Position {
        Position { segment_index, field: 0, repetition: 0, component: 0, subcomponent: 0 }
    }

    pub fn field(segment_index: u32, field: u16, repetition: u16) -> Position {
        Position { segment_index, field, repetition, component: 0, subcomponent: 0 }
    }

    /// Whether `other` is this position or inside it.
    pub fn contains(&self, other: &Position) -> bool {
        self.segment_index == other.segment_index
            && (self.field == 0 || self.field == other.field)
            && (self.repetition == 0 || self.repetition == other.repetition)
            && (self.component == 0 || self.component == other.component)
            && (self.subcomponent == 0 || self.subcomponent == other.subcomponent)
    }

    /// The position one level up (a component's field repetition…).
    pub fn parent(&self) -> Option<Position> {
        let mut p = *self;
        if p.subcomponent != 0 {
            p.subcomponent = 0;
        } else if p.component != 0 {
            p.component = 0;
        } else if p.repetition != 0 {
            p.repetition = 0;
        } else if p.field != 0 {
            p.field = 0;
        } else {
            return None;
        }
        Some(p)
    }
}

/// A hasher for [`Position`] keys: the converter keeps a few sets and maps
/// of positions per value of the message, and SipHash's resistance to
/// chosen keys buys nothing for positions the converter makes itself.
#[derive(Default, Clone, Copy)]
pub(crate) struct PositionHasher(u64);

impl std::hash::Hasher for PositionHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b as u64);
        }
    }
    fn write_u16(&mut self, n: u16) {
        self.write_u64(n as u64);
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

pub(crate) type PositionMap<V> = std::collections::HashMap<Position, V, std::hash::BuildHasherDefault<PositionHasher>>;
pub(crate) type PositionSet = std::collections::HashSet<Position, std::hash::BuildHasherDefault<PositionHasher>>;

/// A position with the segment's type, as reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    #[serde(flatten)]
    pub position: Position,
    /// `PID`.
    pub segment: String,
}

impl Location {
    /// `PID-3[2].4.1`: the HL7 way of naming the place.
    pub fn label(&self) -> String {
        let p = &self.position;
        let mut s = self.segment.clone();
        if p.field != 0 {
            s.push_str(&format!("-{}", p.field));
            if p.repetition > 1 {
                s.push_str(&format!("[{}]", p.repetition));
            }
            if p.component != 0 {
                s.push_str(&format!(".{}", p.component));
                if p.subcomponent != 0 {
                    s.push_str(&format!(".{}", p.subcomponent));
                }
            }
        }
        s
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// Something the user should know about the conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    pub code: &'static str,
    pub severity: Severity,
    pub params: BTreeMap<&'static str, String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
}

/// Why a valued element of the message is not in the Bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// The segment has no place in the message's structure, or no map.
    SegmentNotInMap,
    /// The guide maps nothing from this field or component.
    FieldNotMappedByIg,
    /// The guide maps it to an extension it does not define.
    IgExtensionUndefined,
    /// The guide's row for it could not be used (path, type, expression…).
    DroppedByQuality,
    /// The guide maps it only under a condition the message does not meet.
    ConditionFalse,
    /// The guide maps it under a condition stated in words, which the
    /// converter's policy (or the options) leaves off.
    NarrativePolicyOff,
    /// The code has no translation where FHIR needs one.
    VocabMiss,
    /// The value is not valid for its FHIR type (an impossible date, a
    /// number that is not one, a code outside a required value set).
    InvalidValue,
    /// It went into a resource or element FHIR could not accept without
    /// something the message does not have.
    RequiredMissing,
    /// The HL7 null `""`.
    Hl7Null,
    /// The element it maps to holds one value, already taken (by an earlier
    /// repetition, or another field).
    SingleValueTaken,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Reason::SegmentNotInMap => "segment_not_in_map",
            Reason::FieldNotMappedByIg => "field_not_mapped_by_ig",
            Reason::IgExtensionUndefined => "ig_extension_undefined",
            Reason::DroppedByQuality => "dropped_by_quality",
            Reason::ConditionFalse => "condition_false",
            Reason::NarrativePolicyOff => "narrative_policy_off",
            Reason::VocabMiss => "vocab_miss",
            Reason::InvalidValue => "invalid_value",
            Reason::RequiredMissing => "required_missing",
            Reason::Hl7Null => "hl7_null",
            Reason::SingleValueTaken => "single_value_taken",
        }
    }

    /// Which of two reasons recorded for one place says more: a value
    /// that was tried and refused beats a map that never applied, which
    /// beats a field the guide does not map.
    pub fn rank(self) -> u8 {
        match self {
            Reason::InvalidValue | Reason::VocabMiss | Reason::RequiredMissing | Reason::SingleValueTaken => 6,
            Reason::Hl7Null => 5,
            Reason::DroppedByQuality | Reason::IgExtensionUndefined => 4,
            Reason::NarrativePolicyOff => 3,
            Reason::ConditionFalse => 2,
            Reason::SegmentNotInMap => 1,
            Reason::FieldNotMappedByIg => 0,
        }
    }
}

/// A valued element of the message that is not in the Bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotConverted {
    pub location: Location,
    /// `PID-18 Patient Account Number`, from the v2 catalogue of the
    /// message's version, when it names the field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub reason: Reason,
    /// Why, in words: the dropped row's reason, the condition, the value
    /// refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The value as the message has it (escapes resolved). Personal data:
    /// a report written to a file should leave it out unless asked.
    pub value: String,
    /// Set IDs and the delimiter fields: technical values nobody expects
    /// in FHIR. A viewer hides them by default.
    pub technical: bool,
}

/// Counts about the conversion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Stats {
    /// Bundle entries by resource type.
    pub resources: BTreeMap<String, usize>,
    pub entries: usize,
    pub segments: usize,
    /// Entries merged into an identical one.
    pub deduplicated: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_contain_their_parts_and_label_like_hl7() {
        let field = Position::field(2, 3, 2);
        let comp = Position { component: 4, ..field };
        assert!(field.contains(&comp) && !comp.contains(&field));
        assert!(Position::segment(2).contains(&comp));
        assert!(!Position::segment(1).contains(&comp));
        assert_eq!(comp.parent(), Some(field));
        let loc = Location { position: Position { subcomponent: 1, ..comp }, segment: "PID".into() };
        assert_eq!(loc.label(), "PID-3[2].4.1");
        assert_eq!(Location { position: Position::field(0, 9, 1), segment: "MSH".into() }.label(), "MSH-9");
    }
}
