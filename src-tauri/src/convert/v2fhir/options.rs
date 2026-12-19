//! What a conversion can be asked to do differently.

use serde::{Deserialize, Serialize};

/// The `Bundle.type` of the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BundleType {
    /// A FHIR message, MessageHeader first: what the guide maps MSH to.
    #[default]
    Message,
    Collection,
    /// Every entry with a POST request, for a server to store.
    Transaction,
}

impl BundleType {
    pub fn code(self) -> &'static str {
        match self {
            BundleType::Message => "message",
            BundleType::Collection => "collection",
            BundleType::Transaction => "transaction",
        }
    }
}

/// How resource ids are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdMode {
    /// Derived from the message and the resource: the same message always
    /// gives the same Bundle, so results can be compared and stored as
    /// expected output.
    #[default]
    Deterministic,
    /// Random UUIDs (version 4).
    Random,
}

/// The time zone of a v2 time that carries no offset, when MSH-7 has none
/// either.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeZone {
    /// The computer's own time zone (with its daylight saving rules).
    #[default]
    Local,
    /// A fixed offset in minutes east of UTC: `+01:00` is 60.
    Offset(i32),
}

impl TimeZone {
    /// `local`, or an offset written `+01:00`, `-0500`, `Z`.
    pub fn parse(text: &str) -> Option<TimeZone> {
        let t = text.trim();
        if t.eq_ignore_ascii_case("local") {
            return Some(TimeZone::Local);
        }
        if t == "Z" || t.eq_ignore_ascii_case("utc") {
            return Some(TimeZone::Offset(0));
        }
        let (sign, rest) = match t.as_bytes().first()? {
            b'+' => (1, &t[1..]),
            b'-' => (-1, &t[1..]),
            _ => return None,
        };
        let digits: String = rest.chars().filter(|c| *c != ':').collect();
        if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let (h, m): (i32, i32) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
        if h > 14 || m > 59 || (h == 14 && m > 0) {
            return None;
        }
        Some(TimeZone::Offset(sign * (h * 60 + m)))
    }
}

/// Which resource a DG1 (diagnosis) segment becomes; the guide leaves it
/// to the context the diagnosis is sent in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dg1Context {
    /// A Condition about the patient.
    #[default]
    Patient,
    /// A diagnosis of the Encounter (with its Condition).
    Encounter,
    /// A diagnosis of an EpisodeOfCare. The guide's map gives the episode
    /// no status, which R4 requires: it is written `active` (a diagnosis is
    /// sent for an episode under way), with a `required_fallback` note, as
    /// for a Coverage's status.
    EpisodeOfCare,
}

/// Options of a conversion. The defaults are what the app and the CLI use
/// unless told otherwise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvertOptions {
    pub bundle_type: BundleType,
    pub ids: IdMode,
    pub timezone: TimeZone,
    /// Which message of a text holding several (0-based).
    pub message_index: usize,
    /// The Provenance resources the guide maps MSH and EVN to.
    pub include_provenance: bool,
    /// ORU: the ServiceRequest the guide creates only "if a ServiceRequest
    /// needs to be created for the receiver"; it carries the ordering
    /// provider (ORC-12, OBR-16).
    pub create_service_request: bool,
    pub dg1_context: Dg1Context,
    /// The SFT segment describes the system the message comes from, not
    /// software it went through.
    pub sft_is_source: bool,
    /// Put the original message, base64-encoded, in the Provenance (it
    /// holds all of the message's personal data, and doubles its size).
    /// The message is the text converted, encoded as UTF-8 whatever
    /// character set MSH-18 names (`x-application/hl7-v2+er7;
    /// charset=utf-8`): the bytes of a file in another character set are
    /// decoded before conversion.
    pub embed_source: bool,
    /// The time of the conversion (`Provenance.recorded`), as a FHIR
    /// instant; the current time when absent. Fixed in tests.
    pub now: Option<String>,
    /// The version the converter Device reports; this build's when absent.
    /// Fixed in tests, so expected output survives a release.
    pub converter_version: Option<String>,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        ConvertOptions {
            bundle_type: BundleType::Message,
            ids: IdMode::Deterministic,
            timezone: TimeZone::Local,
            message_index: 0,
            include_provenance: true,
            create_service_request: false,
            dg1_context: Dg1Context::Patient,
            sft_is_source: false,
            embed_source: false,
            now: None,
            converter_version: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_zones_parse_in_the_usual_spellings() {
        assert_eq!(TimeZone::parse("local"), Some(TimeZone::Local));
        assert_eq!(TimeZone::parse("+01:00"), Some(TimeZone::Offset(60)));
        assert_eq!(TimeZone::parse("-0530"), Some(TimeZone::Offset(-330)));
        assert_eq!(TimeZone::parse("Z"), Some(TimeZone::Offset(0)));
        assert_eq!(TimeZone::parse("+14:00"), Some(TimeZone::Offset(840)));
        for bad in ["+15:00", "0100", "+1:00", "+01:60", "Europe/Rome", ""] {
            assert_eq!(TimeZone::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn options_read_from_json_with_defaults() {
        let o: ConvertOptions = serde_json::from_str(r#"{"bundle_type":"collection","timezone":{"offset":60}}"#).unwrap();
        assert_eq!(o.bundle_type, BundleType::Collection);
        assert_eq!(o.timezone, TimeZone::Offset(60));
        assert!(o.include_provenance && !o.create_service_request);
    }
}
