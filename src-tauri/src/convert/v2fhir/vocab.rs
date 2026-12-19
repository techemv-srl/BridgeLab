//! Codes: the guide's concept maps, the HL7 coding system names (table
//! 0396) as FHIR system URIs, and the required value sets the converter
//! checks copied codes against.

use super::model::{Coding, ConceptMap, MappingSet};

/// The translation of a v2 code: the concept map's codings for it, or what
/// went wrong.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lookup<'a> {
    Found(&'a [Coding]),
    /// The map has no translation for the code (in its coding system).
    Miss,
    /// The guide marks the code `IF NOT MAPPED ERROR`.
    Error,
}

/// A concept map with its codes indexed by code alone, for codes sent
/// without their coding system (the common case for HL7 tables).
pub(crate) struct Vocab<'a> {
    map: &'a ConceptMap,
    /// Code → its key (`F` → `HL70001|F`); the first in key order for a
    /// code listed under two systems.
    by_code: std::collections::HashMap<&'a str, &'a str>,
}

impl<'a> Vocab<'a> {
    pub fn new(map: &'a ConceptMap) -> Vocab<'a> {
        let mut by_code = std::collections::HashMap::new();
        for key in map.codes.keys() {
            if let Some((_, code)) = key.rsplit_once('|') {
                by_code.entry(code).or_insert(key.as_str());
            }
        }
        Vocab { map, by_code }
    }

    /// Translate `code`, sent in coding system `system` (CWE.3; empty when
    /// the message names none).
    ///
    /// A map lists codes under the HL7 table they come from (`HL70001|F`).
    /// A code sent without a system is looked up by code alone; with one,
    /// only under that system, so that a local code that happens to equal
    /// an HL7 one is not translated as if it were.
    pub fn lookup(&self, system: &str, code: &str) -> Lookup<'a> {
        let code = code.trim();
        let system = system.trim();
        let key = if system.is_empty() { self.by_code.get(code).map(|k| k.to_string()) } else { Some(format!("{system}|{code}")) };
        if let Some((key, codings)) = key.and_then(|k| self.map.codes.get_key_value(&k)) {
            if self.map.errors.iter().any(|e| e == key) {
                return Lookup::Error;
            }
            return Lookup::Found(codings);
        }
        let error = self.map.errors.iter().any(|e| {
            if system.is_empty() {
                e.rsplit_once('|').is_some_and(|(_, c)| c == code)
            } else {
                *e == format!("{system}|{code}")
            }
        });
        if error {
            Lookup::Error
        } else {
            Lookup::Miss
        }
    }
}

/// The FHIR system URI for an HL7 coding system name: `HL70001` is HL7
/// table 0001, a table 0396 name (`LN`) is looked up in BridgeLab's table,
/// and a value that is already a URI (it has a scheme) is kept. None for a
/// local or unknown name (`L`, `99ZZZ`), which FHIR cannot name.
pub(crate) fn system_uri(set: &MappingSet, name: &str) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        return None;
    }
    if n.contains(':') && !n.contains(char::is_whitespace) {
        return Some(n.to_string());
    }
    if let Some(table) = n.strip_prefix("HL7").filter(|t| t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit())) {
        return Some(format!("http://terminology.hl7.org/CodeSystem/v2-{table}"));
    }
    set.coding_systems.get(n).cloned()
}

/// The codes of the required value sets that rows copying the message's
/// value carry (`bind`). Only these value sets occur in the shipped data;
/// a test keeps the list complete.
pub(crate) fn in_value_set(value_set: &str, code: &str) -> Option<bool> {
    let url = value_set.split('|').next().unwrap_or(value_set);
    match url {
        "http://hl7.org/fhir/ValueSet/quantity-comparator" => Some(matches!(code, "<" | "<=" | ">=" | ">")),
        // BCP 13 media types: type "/" subtype, with optional parameters.
        "http://hl7.org/fhir/ValueSet/mimetypes" => Some(is_media_type(code)),
        _ => None,
    }
}

/// The media type HL7 v2 names with a type of data (table 0191: ED.2,
/// RP.3) and a subtype (table 0291: ED.3, RP.4): `AP` and `PDF` are
/// `application/pdf`. A subtype that is a media type already is kept;
/// the common image and document subtypes name theirs whatever the type
/// says. None when the two name no media type.
pub(crate) fn v2_media_type(type_of_data: &str, subtype: &str) -> Option<String> {
    // Type and subtype are case-insensitive and written in lower case;
    // parameters are kept as sent (a multipart boundary is case-sensitive).
    let raw = subtype.trim();
    let (sub, params) = match raw.split_once(';') {
        Some((main, params)) => (main.trim().to_ascii_lowercase(), format!(";{params}")),
        None => (raw.to_ascii_lowercase(), String::new()),
    };
    if sub.contains('/') {
        let media = format!("{sub}{params}");
        return is_media_type(&media).then_some(media);
    }
    let known = match sub.as_str() {
        "pdf" => Some("application/pdf"),
        "postscript" => Some("application/postscript"),
        "octet-stream" => Some("application/octet-stream"),
        "dicom" => Some("application/dicom"),
        "jpeg" | "jpg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "png" => Some("image/png"),
        "tiff" | "tif" => Some("image/tiff"),
        _ => None,
    };
    if let Some(k) = known {
        return Some(format!("{k}{params}"));
    }
    let top = match type_of_data.trim().to_ascii_uppercase().as_str() {
        "AP" | "APPLICATION" => "application",
        "IM" | "NS" | "SI" | "IMAGE" => "image",
        "TX" | "TEXT" | "FT" => "text",
        "AU" | "AUDIO" => "audio",
        "VIDEO" => "video",
        "MULTIPART" => "multipart",
        // A sender writing the media type's own halves (`application`,
        // `pdf`) is read the same way.
        _ => return None,
    };
    // Text with no subtype is plain text.
    if sub.is_empty() {
        return (top == "text").then(|| "text/plain".to_string());
    }
    let media = format!("{top}/{sub}{params}");
    is_media_type(&media).then_some(media)
}

fn is_media_type(code: &str) -> bool {
    let token = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&b));
    let main = code.split(';').next().unwrap_or("").trim();
    match main.split_once('/') {
        Some((t, s)) => token(t) && token(s),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::v2fhir::data::mappings;

    #[test]
    fn media_type_parameters_keep_their_case() {
        let boundary = "multipart/mixed; boundary=AaB03x";
        assert_eq!(v2_media_type("", boundary).as_deref(), Some(boundary));
        assert_eq!(v2_media_type("", "Multipart/Mixed; boundary=AaB03x").as_deref(), Some(boundary));
        assert_eq!(v2_media_type("MULTIPART", "mixed; boundary=AaB03x").as_deref(), Some(boundary));
        assert_eq!(v2_media_type("AP", "PDF").as_deref(), Some("application/pdf"));
        assert_eq!(v2_media_type("TX", "").as_deref(), Some("text/plain"));
    }

    #[test]
    fn codes_translate_with_or_without_their_system() {
        let sex = Vocab::new(&mappings().vocab["AdministrativeSex"]);
        assert!(matches!(sex.lookup("", "F"), Lookup::Found(c) if c[0].c == "female"));
        assert!(matches!(sex.lookup("HL70001", "M"), Lookup::Found(c) if c[0].c == "male"));
        assert_eq!(sex.lookup("L", "F"), Lookup::Miss);
        assert_eq!(sex.lookup("", "X"), Lookup::Miss);
    }

    #[test]
    fn coding_system_names_become_uris() {
        let set = mappings();
        assert_eq!(system_uri(set, "LN").as_deref(), Some("http://loinc.org"));
        assert_eq!(system_uri(set, "HL70078").as_deref(), Some("http://terminology.hl7.org/CodeSystem/v2-0078"));
        assert_eq!(system_uri(set, "http://snomed.info/sct").as_deref(), Some("http://snomed.info/sct"));
        assert_eq!(system_uri(set, "99LOCAL"), None);
        assert_eq!(system_uri(set, "L"), None);
    }

    /// Every value set a shipped row asks the converter to check is one it
    /// knows.
    #[test]
    fn every_bound_row_has_its_value_set() {
        let set = mappings();
        for map in set.segments.values().chain(set.datatypes.values()) {
            for row in &map.rows {
                if let Some(vs) = &row.bind {
                    assert!(in_value_set(vs, "x").is_some(), "{}: no codes for {vs}", row.o);
                }
            }
        }
        assert_eq!(in_value_set("http://hl7.org/fhir/ValueSet/quantity-comparator|4.0.1", "<="), Some(true));
        assert_eq!(in_value_set("http://hl7.org/fhir/ValueSet/quantity-comparator|4.0.1", "="), Some(false));
        assert_eq!(in_value_set("http://hl7.org/fhir/ValueSet/mimetypes|4.0.1", "application/pdf"), Some(true));
        assert_eq!(in_value_set("http://hl7.org/fhir/ValueSet/mimetypes|4.0.1", "PDF"), Some(false));
    }
}
