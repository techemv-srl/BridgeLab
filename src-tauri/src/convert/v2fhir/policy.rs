//! The converter's decisions where the guide states a condition in words.
//!
//! About one row in twelve of the shipped maps applies "if in context of an
//! encounter", "if a ServiceRequest needs to be created for the receiver",
//! "if system". The guide leaves these to the implementer; this table is
//! BridgeLab's answer, one entry per text. A text not in the table is never
//! applied, and a test fails while any shipped text is missing, so new
//! data cannot silently change what converts.

use super::model::{Cond, Operand, SrcRef};
use super::options::{ConvertOptions, Dg1Context};

/// When a row with a narrative condition applies.
#[derive(Debug, Clone)]
pub(crate) enum Policy {
    Always,
    Never,
    /// As an option says.
    Option(fn(&ConvertOptions) -> bool),
    /// When this condition holds (the words say something computable).
    When(Cond),
    /// The HD the row reads names its namespace with a universal ID FHIR
    /// can use as a system URI (ISO OID, UUID, URI): the identifier gets a
    /// `system`, not an assigner.
    HdIsSystem,
    /// The opposite: the HD names an organization.
    HdIsOrganization,
    /// The number read is above zero.
    Positive,
    /// The element hosting the data type repeats (a second HumanName for
    /// "Called By" needs a place).
    HostRepeats,
    /// Provenance is wanted, and MSH-4 names the sending facility.
    SourceFacility,
}

fn seg_ref(seg: &str, f: u32) -> SrcRef {
    SrcRef { seg: Some(seg.into()), f: Some(f), ..Default::default() }
}

fn not_valued(seg: &str, f: u32) -> Cond {
    Cond::Not(Box::new(Cond::Valued(Operand::Ref(seg_ref(seg, f)))))
}

/// The policy for a narrative condition; None for a text the converter
/// has no decision for (the row never applies).
pub(crate) fn policy(text: &str) -> Option<Policy> {
    use Policy::*;
    Some(match text {
        // MSH: where the message comes from, and the original message.
        "If there is a source in MSH-4, or known based on the configuration." => SourceFacility,
        "when you do not hold on to/persist the v2 message in a data store" => Option(|o| o.embed_source),
        "If the software does not represent the original source system" | "If the software does represent not the original source system" => {
            Option(|o| !o.sft_is_source)
        }
        "If the software represents the original source system" => Option(|o| o.sft_is_source),
        // PID-33/34 (last update): the computable condition is enough.
        "One  may drop PID-33 from the condition if PID-34 Last Update Facility is still sufficient without a date." => Always,
        // DG1: one context, chosen by option.
        "If in context of the patient" => Option(|o| o.dg1_context == Dg1Context::Patient),
        "If in context of an encounter" => Option(|o| o.dg1_context == Dg1Context::Encounter),
        "If in context of a episode of care" => Option(|o| o.dg1_context == Dg1Context::EpisodeOfCare),
        // ORU: the ServiceRequest is optional, and what it carries with it.
        "If a ServiceRequest needs to be created for the receiver." => Option(|o| o.create_service_request),
        "If OBR-29.1 is also valued, implementation needs to decide which one to use."
        | "If OBR-29.2 is also valued, implementation needs to decide which one to use." => Always,
        "If ORC-4 data type \"EI\" is used" => Always,
        "If ORC-4 data type \"EIP\" is used" => Never,
        "If this does not represent fasting status" => Always,
        // OBR-2 and OBR-3 identify the report when the ORC does not.
        "If ORC-2 of the same ORC/OBR pair is not valued OR there is ORC segment in the current ORDER_OBSERVATION segment group" => When(not_valued("ORC", 2)),
        "If ORC-3 of the same ORC/OBR pair is not valued OR there is ORC segment in the current ORDER_OBSERVATION segment group" => When(not_valued("ORC", 3)),
        "If the placer number is also the accession identifier." => Never,
        // PRT: participants other than deleted ones.
        "If PRT-2 is valued to \"D\", delete, then the implementer needs to consider whether to create a Device with Device.status = \"inactive\"." => {
            When(Cond::Not(Box::new(Cond::Eq(Operand::Ref(seg_ref("PRT", 2)), Operand::Lit("D".into())))))
        }
        "If only person information" => Always,
        "If it represents a HRF or AIDC" => Never,
        "If not an HRF or AIDC" => Always,
        // Implementation-specific uses the converter does not make.
        "The FHIR location will depend on the nature of the data being exchanged and how the systems use next of kin data" => Never,
        "When the ROL includes entries with roles in Table HL70443 other than \"PP\", then they may be candidates for CareTeam, but not all.  That is implementation specific." => Never,
        "Depending on ROL-3" => Never,
        "If person level VIP" => Never,
        // OBX: the computable condition picks the Observation or its
        // components; text values become one valueString.
        "Based on profiles, such as Vital Signs, certain observations are represented on the Observation, while others on its components.  No computable guidance available yet." => Always,
        "Any markup in ST, FT or TX data may not present properly given that valueString is a string data type" => Always,
        "If none of the other observations in OBX-5 are not derived from the documentation included"
        | "If none of the other observations in OBX-5 are not derived from the documentation referenced" => Always,
        "And if other observation in OBX-5 are derived from the documentation included"
        | "And if other observation in OBX-5 are derived from the documentation being referenced" => Never,
        // AL1-4: severity of the reaction, not criticality.
        "If severity was not used equivalent to criticality" => Always,
        "If severity was used equivalent to criticality" => Never,
        // SSN: the US meaning of PID-19 (the guide's system is us-ssn).
        "If in the US and various other jurisdictions" => Always,
        "If outside the US for certain jurisdictions" => Never,
        // Data types.
        "If mapped to FHIR, use Code System and Display" => Always,
        "If not in http://hl7.org/implement/standards/fhir/identifier-registry.html then determine whether organization or system" => HdIsOrganization,
        "If organization" => HdIsOrganization,
        "If system" => HdIsSystem,
        "If positive" => Positive,
        "if the resource attribute using the HumanName datatype allows for multiple names" => HostRepeats,
        _ => return None,
    })
}

/// The system URI an HD names (HD.2 with its type HD.3), when FHIR can
/// use it as one: an ISO OID (`urn:oid:`), a UUID (`urn:uuid:`) or a URI.
/// A namespace ID alone (HD.1) or a DNS name is an organization's name, not
/// a system.
pub(crate) fn hd_system(universal_id: &str, universal_id_type: &str) -> Option<String> {
    let id = universal_id.trim();
    if id.is_empty() || id.contains(char::is_whitespace) {
        return None;
    }
    match universal_id_type.trim() {
        "ISO" if id.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) => Some(format!("urn:oid:{id}")),
        "UUID" if id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') => Some(format!("urn:uuid:{}", id.to_ascii_lowercase())),
        "URI" if id.contains(':') => Some(id.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::v2fhir::data::mappings;
    use crate::convert::v2fhir::model::Node;

    /// Every narrative condition of the shipped data has a decision.
    #[test]
    fn every_shipped_narrative_has_a_policy() {
        let set = mappings();
        let mut texts = Vec::new();
        fn walk<'a>(nodes: &'a [Node], out: &mut Vec<(&'a str, &'a str)>) {
            for n in nodes {
                match n {
                    Node::Segment(s) => out.extend(s.rows.iter().filter_map(|r| r.narr.as_deref().map(|t| (r.o.as_str(), t)))),
                    Node::Group(g) => walk(&g.items, out),
                }
            }
        }
        for m in set.messages.values() {
            walk(&m.structure, &mut texts);
        }
        for map in set.segments.values().chain(set.datatypes.values()) {
            texts.extend(map.rows.iter().filter_map(|r| r.narr.as_deref().map(|t| (r.o.as_str(), t))));
        }
        assert!(texts.len() > 90, "{}", texts.len());
        for (origin, text) in texts {
            assert!(policy(text).is_some(), "{origin}: no policy for {text:?}");
        }
        assert!(policy("something new").is_none());
    }

    #[test]
    fn hd_names_a_system_only_with_a_usable_universal_id() {
        assert_eq!(hd_system("1.2.840.114350", "ISO").as_deref(), Some("urn:oid:1.2.840.114350"));
        assert_eq!(hd_system("A1B2C3D4-0000-1111-2222-333344445555", "UUID").as_deref(), Some("urn:uuid:a1b2c3d4-0000-1111-2222-333344445555"));
        assert_eq!(hd_system("http://example.org/mrn", "URI").as_deref(), Some("http://example.org/mrn"));
        assert_eq!(hd_system("1.2.x", "ISO"), None);
        assert_eq!(hd_system("example.org", "DNS"), None);
        assert_eq!(hd_system("", "ISO"), None);
    }
}
