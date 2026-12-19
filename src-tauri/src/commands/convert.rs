//! HL7 v2 to FHIR R4 in the app (Pro): the message in the store, converted
//! with the HL7 v2-to-FHIR implementation guide's maps (see
//! `convert::v2fhir`), returned as a pretty-printed Bundle with the report.
//!
//! The conversion itself is part of the headless core, which the free CLI
//! uses without reading a licence; only this command checks one.

use std::collections::BTreeMap;

use serde::Serialize;
use tauri::State;

use crate::convert::v2fhir::{self, ConversionResult, ConvertError, ConvertOptions, SupportedMessage};
use crate::licensing::feature_gate;
use crate::message_store::MessageStore;
use crate::parser::hl7::charset;
use crate::parser::hl7::delimiters::Delimiters;
use crate::parser::hl7::lexer::message_start;
use crate::parser::hl7::message_list::{self, flags, Entry};

/// The licence feature that unlocks the conversion in the app.
pub const FEATURE: &str = "v2_to_fhir";

/// Why a message was not converted: a stable code the frontend translates,
/// its parameters, and an English message. The supported messages come
/// with `unsupported`, for the dialog that lists them.
#[derive(Debug, Clone, Serialize)]
pub struct ConvertRefusal {
    pub code: &'static str,
    pub params: BTreeMap<&'static str, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub supported: Vec<SupportedMessage>,
    pub message: String,
}

impl ConvertRefusal {
    fn new(code: &'static str, params: &[(&'static str, String)], message: String) -> Self {
        ConvertRefusal { code, params: params.iter().cloned().collect(), supported: Vec::new(), message }
    }

    /// The licence check's refusal: its text is the usual
    /// `UPGRADE_REQUIRED:<feature>:<tier>:…`, which the frontend turns into
    /// the upgrade dialog.
    fn upgrade(message: String) -> Self {
        ConvertRefusal::new("upgrade_required", &[], message)
    }
}

impl std::fmt::Display for ConvertRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<ConvertError> for ConvertRefusal {
    fn from(e: ConvertError) -> Self {
        let message = e.to_string();
        match e {
            ConvertError::NotHl7 { message: why } => ConvertRefusal::new("not_hl7", &[("detail", why)], message),
            ConvertError::NoSuchMessage { index, count } => {
                ConvertRefusal::new("no_such_message", &[("index", (index + 1).to_string()), ("count", count.to_string())], message)
            }
            ConvertError::Unsupported { message_type, structure, .. } => ConvertRefusal {
                supported: v2fhir::supported(),
                ..ConvertRefusal::new("unsupported", &[("type", message_type), ("structure", structure)], message)
            },
        }
    }
}

/// Which message of the text was converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MessageAt {
    /// From 0, as the message list numbers the messages of the text.
    pub index: usize,
    /// The messages the text holds, as the message list counts them.
    pub count: usize,
    /// The line (0-based) of its MSH in the text.
    pub line: u32,
    /// Which segment its MSH is when the whole text is parsed as one
    /// message: the tree's segment number of the message's MSH.
    pub seg_ordinal: u32,
    /// Column of the `M` of its MSH on that line, in UTF-16 units as the
    /// editor counts them: past an MLLP start byte or a log prefix.
    pub col: u32,
    /// Where the whole text parsed as one message (the tree of a text read
    /// whole) reads this message otherwise than alone. `prefixed`: its MSH
    /// line starts with a log prefix, a segment of another type there.
    /// `own_delimiters`: it declares other delimiters than the text's
    /// first header, whose delimiters split every line there.
    pub prefixed: bool,
    pub own_delimiters: bool,
}

impl MessageAt {
    fn of(raw: &[u8], index: usize, count: usize, entry: &Entry) -> Self {
        let whole = Delimiters::from_msh(&raw[message_start(raw)..]).ok().map(|d| [d.field, d.component, d.repetition, d.escape, d.subcomponent]);
        MessageAt {
            index,
            count,
            line: entry.line,
            seg_ordinal: entry.seg_ordinal,
            col: entry.col,
            prefixed: entry.flags & flags::LOG_PREFIX != 0,
            own_delimiters: whole != Some(entry.delimiters),
        }
    }
}

/// The guide the maps come from.
#[derive(Debug, Clone, Serialize)]
pub struct Guide {
    /// `hl7.fhir.uv.v2mappings`.
    pub package: String,
    /// `1.0.0`.
    pub version: String,
}

/// A converted message: the Bundle (pretty-printed JSON) and the report
/// (notes, values not converted, counts), with which message it was and
/// the guide.
#[derive(Debug, Clone, Serialize)]
pub struct AppConversion {
    #[serde(flatten)]
    pub result: ConversionResult,
    pub message: MessageAt,
    pub guide: Guide,
}

/// The character set a message's MSH-18 declares when the app's text of it
/// may not be what the message holds: one BridgeLab cannot decode
/// (`charset::decode_input` warns of it when a file is opened, and
/// `bridgelab-cli convert` refuses it). Not for a file read through a
/// UTF-16 byte-order mark (`decoded_as`, the charset the tab's file was
/// decoded with): that decoding is exact whatever MSH-18 says.
fn undecodable(message: &[u8], decoded_as: Option<&str>) -> Option<String> {
    if decoded_as.is_some_and(charset::is_utf16) {
        return None;
    }
    charset::declared_charset(message).filter(|c| charset::label_for_hl7(c).is_none())
}

/// Convert message `index` (from 0, as the message list counts them) of
/// `raw`, a text the app holds (UTF-8, decoded when it was opened, with
/// the charset `decoded_as` names when known). A message whose MSH-18
/// declares a character set BridgeLab cannot decode is refused: the text
/// was read as another, and field boundaries may be wrong in it.
pub(crate) fn convert_text(raw: &[u8], index: usize, decoded_as: Option<&str>, mut options: ConvertOptions) -> Result<AppConversion, ConvertRefusal> {
    let found = message_list::boundaries(raw);
    let count = found.entries.len();
    let entry = found.entries.get(index);
    if let Some(declared) = entry.and_then(|e| undecodable(&raw[e.range()], decoded_as)) {
        return Err(ConvertRefusal::new(
            "charset",
            &[("charset", declared.clone())],
            format!("MSH-18 declares the character set '{declared}', which BridgeLab cannot decode: the message cannot be converted"),
        ));
    }
    options.message_index = index;
    // This build and the current time, whatever the caller sent.
    options.now = None;
    options.converter_version = None;
    let text = String::from_utf8_lossy(raw);
    let result = v2fhir::convert(&text, &options)?;
    let entry = entry.expect("the converter found the message");
    let source = &v2fhir::mappings().source;
    Ok(AppConversion {
        result,
        message: MessageAt::of(raw, index, count, entry),
        guide: Guide { package: source.package.clone(), version: source.version.clone() },
    })
}

/// What the command checks before it converts, in this order: the licence
/// (`gate`, asked for [`FEATURE`]), then that the store still holds the
/// message (`lookup`). Community gets the upgrade refusal, whatever the
/// message.
pub(crate) fn admit<T>(gate: impl FnOnce(&str) -> Result<(), String>, lookup: impl FnOnce() -> Option<T>) -> Result<T, ConvertRefusal> {
    gate(FEATURE).map_err(ConvertRefusal::upgrade)?;
    lookup().ok_or_else(|| ConvertRefusal::new("not_found", &[], "The message is no longer open: parse it again and retry".to_string()))
}

/// Convert message `message_index` (from 0, as the message list counts
/// them) of the HL7 v2 text parsed into the store as `message_id` into a
/// FHIR R4 Bundle (Pro). `charset` is the one the tab's file was decoded
/// with, when known (as `parse_message` receives it).
///
/// Counted for telemetry (the count only, nothing of the message). Off the
/// window's thread: an ORU of thousands of results takes a moment.
#[tauri::command]
pub async fn convert_v2_to_fhir(
    message_id: String,
    message_index: usize,
    options: Option<ConvertOptions>,
    charset: Option<String>,
    store: State<'_, MessageStore>,
    tel: State<'_, crate::licensing::telemetry::UsageCounters>,
) -> Result<AppConversion, ConvertRefusal> {
    tel.bump_mem("v2_fhir_conversions");
    let msg = admit(feature_gate::require, || store.get(&message_id))?;
    let options = options.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || convert_text(&msg.raw, message_index, charset.as_deref(), options))
        .await
        .map_err(|e| ConvertRefusal::new("failed", &[("detail", e.to_string())], format!("The conversion failed: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::licensing::{LicenseStatus, LicenseType};

    /// The command itself goes through the licence gate before it reads the
    /// message: the tests below exercise `admit` with each licence, and
    /// this one fails if the command stops calling it that way.
    #[test]
    fn the_command_admits_through_the_licence_gate() {
        let source = include_str!("convert.rs");
        let start = source.find("pub async fn convert_v2_to_fhir(").expect("the command");
        let body = &source[start..start + source[start..].find("\n}\n").expect("its end")];
        assert!(
            body.contains("admit(feature_gate::require, || store.get(&message_id))?"),
            "convert_v2_to_fhir must call admit(feature_gate::require, …) before reading the message"
        );
    }

    fn status(license_type: LicenseType, is_valid: bool) -> LicenseStatus {
        LicenseStatus {
            is_valid,
            license_type,
            days_remaining: None,
            activation_code: None,
            expires_at: None,
            licensee: String::new(),
            email: String::new(),
            features: vec![],
            message: String::new(),
            has_license: false,
            problem: None,
        }
    }

    /// What the command does with the text the store holds, for a given
    /// licence: its checks, then the conversion.
    fn command(licence: &LicenseStatus, raw: &str, index: usize) -> Result<AppConversion, ConvertRefusal> {
        let raw = admit(|f| feature_gate::check_feature(f, licence), || Some(raw))?;
        convert_text(raw.as_bytes(), index, None, ConvertOptions::default())
    }

    const ADT: &str = "MSH|^~\\&|SND|FAC|RCV|FAC|20240101120000+0100||ADT^A01^ADT_A01|MSG1|P|2.5.1\r\
        EVN|A01|20240101120000+0100\r\
        PID|1||12345^^^FAC^MR||Rossi^Mario||19800515|M|||Via Roma 1^^Milano^^20100^IT|||||||ACC77\r\
        PV1|1|I|WARD^101^1\r";
    const ORU: &str = "MSH|^~\\&|LAB|FAC|EHR|FAC|20240102080000+0100||ORU^R01^ORU_R01|MSG2|P|2.5.1\r\
        PID|1||999^^^FAC^MR||Bianchi^Anna||19700101|F\r\
        OBR|1||F1|718-7^Hemoglobin^LN|||20240102070000+0100|||||||||||||||20240102075000+0100||LAB|F\r\
        OBX|1|NM|718-7^Hemoglobin^LN||13.5|g/dL|12-16|N|||F\r";

    #[test]
    fn the_tag_is_a_pro_feature() {
        assert!(feature_gate::available_features_for_type(&LicenseType::Professional).contains(&FEATURE.to_string()));
        assert!(!feature_gate::available_features_for_type(&LicenseType::Free).contains(&FEATURE.to_string()));
    }

    #[test]
    fn community_gets_the_upgrade_refusal() {
        for licence in [status(LicenseType::Free, true), status(LicenseType::Trial, false), status(LicenseType::Expired, false)] {
            let refusal = command(&licence, ADT, 0).unwrap_err();
            assert_eq!(refusal.code, "upgrade_required");
            assert!(refusal.message.starts_with("UPGRADE_REQUIRED:v2_to_fhir:Professional:"), "{}", refusal.message);
        }
    }

    #[test]
    fn the_licence_is_checked_first_and_for_the_conversion() {
        // A message the store no longer holds: Community still gets the
        // upgrade, Pro the note that it is gone.
        let gone = || None::<&str>;
        for licence in [status(LicenseType::Free, true), status(LicenseType::Trial, false), status(LicenseType::Expired, false)] {
            assert_eq!(admit(|f| feature_gate::check_feature(f, &licence), gone).unwrap_err().code, "upgrade_required");
        }
        let pro = status(LicenseType::Professional, true);
        assert_eq!(admit(|f| feature_gate::check_feature(f, &pro), gone).unwrap_err().code, "not_found");
        // The gate is asked for this feature, and the store only after it.
        let mut asked = Vec::new();
        let refused = admit(
            |f| {
                asked.push(f.to_string());
                Err("UPGRADE_REQUIRED:v2_to_fhir:Professional:x".to_string())
            },
            || -> Option<()> { panic!("the store was read before the licence") },
        );
        assert_eq!((asked, refused.unwrap_err().code), (vec![FEATURE.to_string()], "upgrade_required"));
    }

    #[test]
    fn a_trial_and_pro_get_the_bundle_and_the_report() {
        for licence in [status(LicenseType::Trial, true), status(LicenseType::Professional, true), status(LicenseType::Enterprise, true)] {
            let done = command(&licence, ADT, 0).unwrap();
            let bundle: serde_json::Value = serde_json::from_str(&done.result.bundle_json).unwrap();
            assert_eq!(bundle["resourceType"], "Bundle");
            assert_eq!(bundle["entry"][0]["resource"]["resourceType"], "MessageHeader");
            // Pretty-printed, for the new tab.
            assert!(done.result.bundle_json.contains("\n  "), "not indented");
            assert_eq!(done.result.map, "ADT_A01");
            assert_eq!(done.result.message_type, "ADT^A01");
            assert!(done.result.stats.resources.contains_key("Patient"));
            // PID-18 goes to the Account; EVN-1 nowhere, and the report says so
            // with the value (the app shows it, all of it local).
            assert!(done.result.stats.resources.contains_key("Account"));
            assert!(done.result.not_converted.iter().any(|n| n.location.label() == "EVN-1" && n.value == "A01" && !n.technical));
            assert_eq!(done.message, MessageAt { index: 0, count: 1, line: 0, seg_ordinal: 0, col: 0, prefixed: false, own_delimiters: false });
            assert_eq!((done.guide.package.as_str(), done.guide.version.as_str()), ("hl7.fhir.uv.v2mappings", "1.0.0"));
        }
    }

    #[test]
    fn the_message_is_chosen_by_the_lists_index() {
        // A batch: the envelope is no message, and the second message is
        // the ORU, whatever comes around it.
        let text = format!("FHS|^~\\&|LAB\rBHS|^~\\&|LAB\r{ADT}\r{ORU}BTS|2\rFTS|1\r");
        let pro = status(LicenseType::Professional, true);
        let first = command(&pro, &text, 0).unwrap();
        assert_eq!((first.result.map.as_str(), first.message.index, first.message.count), ("ADT_A01", 0, 2));
        assert_eq!((first.message.line, first.message.seg_ordinal, first.message.own_delimiters), (2, 2, false));
        let second = command(&pro, &text, 1).unwrap();
        assert_eq!(second.result.map, "ORU_R01");
        // The ADT's four segments and the blank line between the two.
        assert_eq!((second.message.line, second.message.seg_ordinal, second.message.own_delimiters), (7, 6, false));
        let bundle: serde_json::Value = serde_json::from_str(&second.result.bundle_json).unwrap();
        let types: Vec<&str> = bundle["entry"].as_array().unwrap().iter().filter_map(|e| e["resource"]["resourceType"].as_str()).collect();
        assert!(types.contains(&"DiagnosticReport") && types.contains(&"Observation"), "{types:?}");
        // The same message gets the same ids alone or in the batch (the
        // rest may differ by the second the Provenance records).
        let urls = |json: &str| -> Vec<String> {
            let v: serde_json::Value = serde_json::from_str(json).unwrap();
            v["entry"].as_array().unwrap().iter().map(|e| e["fullUrl"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(urls(&command(&pro, ORU, 0).unwrap().result.bundle_json), urls(&second.result.bundle_json));
        let past = command(&pro, &text, 2).unwrap_err();
        assert_eq!(past.code, "no_such_message");
        assert_eq!((past.params["index"].as_str(), past.params["count"].as_str()), ("3", "2"));
    }

    #[test]
    fn an_unsupported_message_is_refused_with_the_supported_ones() {
        let dft = ADT.replace("ADT^A01^ADT_A01", "DFT^P03^DFT_P03");
        let refusal = command(&status(LicenseType::Professional, true), &dft, 0).unwrap_err();
        assert_eq!(refusal.code, "unsupported");
        assert_eq!(refusal.params["type"], "DFT^P03");
        let structures: Vec<&str> = refusal.supported.iter().map(|s| s.structure.as_str()).collect();
        assert!(structures.contains(&"ADT_A01") && structures.contains(&"ORU_R01"), "{structures:?}");
        assert!(refusal.supported.iter().any(|s| s.events.iter().any(|e| e == "ADT^A03")), "the A03 fallback is listed");
        // The refusal reaches the frontend as JSON with the list.
        let json = serde_json::to_value(&refusal).unwrap();
        assert_eq!(json["code"], "unsupported");
        assert!(json["supported"].as_array().is_some_and(|s| !s.is_empty()));
    }

    #[test]
    fn text_that_is_no_message_and_undecodable_charsets_are_refused() {
        let pro = status(LicenseType::Professional, true);
        assert_eq!(command(&pro, "{\"resourceType\":\"Patient\"}", 0).unwrap_err().code, "not_hl7");
        let japanese = ADT.replacen("|P|2.5.1", "|P|2.5.1||||||ISO IR87", 1);
        let refusal = command(&pro, &japanese, 0).unwrap_err();
        assert_eq!(refusal.code, "charset");
        assert_eq!(refusal.params["charset"], "ISO IR87");
        // A charset the app decodes is fine.
        let latin = ADT.replacen("|P|2.5.1", "|P|2.5.1||||||8859/1", 1);
        assert!(command(&pro, &latin, 0).is_ok());
    }

    /// The app refuses a message for its charset exactly when opening its
    /// file warned that the charset cannot be decoded, as the CLI does.
    #[test]
    fn a_charset_is_refused_only_when_the_file_could_not_be_decoded() {
        use crate::parser::hl7::charset::decode_input;
        let utf16 = ADT.replacen("|P|2.5.1", "|P|2.5.1||||||UNICODE UTF-16", 1);
        let utf16le = |text: &str| -> Vec<u8> { b"\xFF\xFE".iter().copied().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect() };
        let utf16be = |text: &str| -> Vec<u8> { b"\xFE\xFF".iter().copied().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect() };
        let japanese = ADT.replacen("|P|2.5.1", "|P|2.5.1||||||ISO IR87", 1);
        let files: Vec<(&str, Vec<u8>)> = vec![
            // Notepad's "Unicode": decoded through its byte-order mark.
            ("UTF-16LE with a BOM", utf16le(&utf16)),
            ("UTF-16BE with a BOM", utf16be(&utf16)),
            // UTF-8 bytes that say UTF-16: opening warns.
            ("UTF-8 declaring UTF-16", utf16.clone().into_bytes()),
            ("ISO IR87", japanese.into_bytes()),
            ("Latin-1", ADT.replacen("|P|2.5.1", "|P|2.5.1||||||8859/1", 1).into_bytes()),
        ];
        for (name, bytes) in files {
            let opened = decode_input(&bytes);
            let warned = opened.warning.as_ref().is_some_and(|w| w.is_unsupported());
            // The tab's charset, as decodedAs gives it to the command.
            let decoded_as = opened.charset.clone().unwrap_or_else(|| "UTF-8".to_string());
            let done = convert_text(opened.text.as_bytes(), 0, Some(&decoded_as), ConvertOptions::default());
            assert_eq!(done.as_ref().err().map(|r| r.code), warned.then_some("charset"), "{name}");
            if let Ok(done) = done {
                assert_eq!(done.result.map, "ADT_A01", "{name}");
            }
        }
        // A text whose file is not known (pasted, restored with its edits)
        // is taken at its word, as the CLI takes the same text.
        assert_eq!(convert_text(utf16.as_bytes(), 0, None, ConvertOptions::default()).unwrap_err().code, "charset");
    }

    /// Where the converted message is for the tree of the text read whole:
    /// a message read there as it reads alone, or one with a log prefix or
    /// delimiters of its own, which that tree numbers otherwise.
    #[test]
    fn the_message_says_whether_the_whole_text_reads_it_as_alone() {
        let oru = ORU;
        let second = |text: &str| convert_text(text.as_bytes(), 1, None, ConvertOptions::default()).unwrap().message;
        let reading = |at: MessageAt| (at.line, at.seg_ordinal, at.col as usize, at.prefixed, at.own_delimiters);
        // Plain, CRLF, and MLLP-framed: the same reading.
        let crlf = format!("{ADT}{oru}").replace('\r', "\r\n");
        let mllp = format!("\x0B{ADT}\x1C\r\x0B{oru}\x1C\r");
        for (name, text, line, col) in [("plain", format!("{ADT}{oru}"), 4, 0), ("CRLF", crlf, 4, 0), ("MLLP", mllp, 5, 1)] {
            assert_eq!(reading(second(&text)), (line, 4, col, false, false), "{name}");
        }
        // A log prefix on the second MSH line.
        let prefix = "2024-01-02 08:00:00 IN ";
        assert_eq!(reading(second(&format!("{ADT}{prefix}{oru}"))), (4, 4, prefix.len(), true, false));
        // Delimiters of its own.
        let own = oru.replace('|', "#");
        assert!(own.starts_with("MSH#^~\\&#LAB"), "{own}");
        assert_eq!(reading(second(&format!("{ADT}{own}"))), (4, 4, 0, false, true));
        let components = oru.replacen("MSH|^~", "MSH|@~", 1).replace('^', "@");
        assert!(second(&format!("{ADT}{components}")).own_delimiters);
        // A batch whose envelope declares other delimiters than its
        // messages: the whole text is read with the envelope's.
        let batch = format!("FHS#^~\\&#LAB\rBHS#^~\\&#LAB\r{ADT}{oru}BTS#2\rFTS#1\r");
        assert!(convert_text(batch.as_bytes(), 0, None, ConvertOptions::default()).unwrap().message.own_delimiters);
    }

    /// What F6 reports for a Bundle in a fresh profile: the built-in checks
    /// and conformance to the built-in R4 core.
    fn r4_errors(json: &str) -> Vec<String> {
        use crate::parser::fhir::profile::{model::ProfileIndex, package, validate};
        use crate::parser::fhir::{parse_fhir_json, validate_fhir_json};
        let resource = parse_fhir_json(json).unwrap();
        let mut issues = validate_fhir_json(&resource);
        let mut index = ProfileIndex::default();
        index.add_builtin(package::builtin().unwrap());
        issues.extend(validate::validate_declared(resource.json_value.as_ref().unwrap(), &index).unwrap_or_default());
        issues.into_iter().filter(|i| i.severity == "error").map(|i| format!("{}: {}", i.path, i.message)).collect()
    }

    #[test]
    fn the_acceptance_suites_messages_give_valid_bundles_with_the_apps_defaults() {
        // The ADT the acceptance suite pastes, and the ORU sample it opens:
        // converted as the app does by default (the computer's time zone,
        // the clock now), each validates with no error.
        let adt = "MSH|^~\\&|SEND|FAC|RECV|FAC|20240101120000||ADT^A01|MSG1|P|2.3\r\
            EVN|A01|20240101120000\r\
            PID|1||12345^^^FAC^MR||Smith^Jane^A||19900515|F|||1 Main St^^Town^ST^12345\r\
            PV1|1|I|WARD^101^1||||1234^Who^Doctor";
        let oru = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/samples/oru_r01_cbc_v2.5.1.hl7")).unwrap();
        for (name, text, rows) in [("ADT", adt.to_string(), "EVN-1"), ("ORU", oru, "MSH-12")] {
            let done = convert_text(text.as_bytes(), 0, None, ConvertOptions::default()).unwrap();
            assert_eq!(r4_errors(&done.result.bundle_json), Vec::<String>::new(), "{name}");
            assert!(done.result.not_converted.iter().any(|n| n.location.label() == rows && !n.technical), "{name}: no {rows} row");
        }
    }

    #[test]
    fn options_from_the_app_apply_and_the_clock_is_the_apps() {
        let options: ConvertOptions = serde_json::from_str(
            r#"{"bundle_type":"collection","ids":"random","timezone":{"offset":60},"include_provenance":false}"#,
        )
        .unwrap();
        let done = convert_text(ADT.as_bytes(), 0, None, options.clone()).unwrap();
        let bundle: serde_json::Value = serde_json::from_str(&done.result.bundle_json).unwrap();
        assert_eq!(bundle["type"], "collection");
        assert!(!done.result.stats.resources.contains_key("Provenance"));
        let again = convert_text(ADT.as_bytes(), 0, None, options).unwrap();
        assert_ne!(done.result.bundle_json, again.result.bundle_json, "random ids");
        // A clock or a version sent by the caller is not the conversion's.
        let stamped: ConvertOptions = serde_json::from_str(r#"{"now":"2000-01-01T00:00:00Z","converter_version":"0.0.0"}"#).unwrap();
        let done = convert_text(ADT.as_bytes(), 0, None, stamped).unwrap();
        assert!(done.result.stats.resources.contains_key("Provenance"));
        assert!(!done.result.bundle_json.contains("2000-01-01T00:00:00"), "recorded now");
        assert!(done.result.bundle_json.contains(env!("CARGO_PKG_VERSION")) && !done.result.bundle_json.contains("0.0.0"));
    }
}
