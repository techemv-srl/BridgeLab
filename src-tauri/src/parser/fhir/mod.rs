pub mod bundle;
pub mod xml;
pub mod xml_types;
pub mod fhirpath;
pub mod profile;

use std::collections::HashSet;

use serde::Serialize;
use serde_json::Value;

use crate::parser::hl7::delimiters::readable_msh_at;
use crate::parser::hl7::message::{TreeNode, TreeNodeType};

/// Detected FHIR format.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FhirFormat {
    Json,
    Xml,
}

/// Parsed FHIR resource with tree-ready structure.
#[derive(Debug, Clone)]
pub struct FhirResource {
    /// The raw content
    pub raw: String,
    /// Detected format
    pub format: FhirFormat,
    /// Resource type (e.g., "Patient", "Observation", "Bundle")
    pub resource_type: String,
    /// The FHIR release the resource declares (`fhirVersion` of a
    /// conformance resource); empty for ordinary resources, which carry none.
    pub fhir_version: String,
    /// Parsed JSON value (for JSON resources)
    pub json_value: Option<Value>,
    /// What was wrong in the text that `json_value` no longer shows: a
    /// property written twice in one JSON object (only the last value is
    /// kept), an XML element outside the FHIR namespace. Validation
    /// reports these first.
    pub notes: Vec<FhirValidationIssue>,
}

/// Validation issue for FHIR resources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FhirValidationIssue {
    pub severity: String,
    pub message: String,
    pub path: String,
    /// The `rule_id` of the custom rule that raised it; `None` for the
    /// built-in checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

/// Strip a leading UTF-8 byte-order mark: `str::trim` does not treat U+FEFF
/// as whitespace, and files saved by Windows tools frequently start with it.
pub fn strip_bom(content: &str) -> &str {
    content.strip_prefix('\u{feff}').unwrap_or(content)
}

/// Which FHIR parser `content` goes to: JSON, XML, or none for text that is
/// read as HL7 v2 (an XML document that is no FHIR resource included).
///
/// The app (`src/lib/fhir-detect.ts`) and the CLI route text the same way;
/// both are held to the cases of `tests/fixtures/fhir-detection.json`.
pub fn detect_fhir(content: &str) -> Option<FhirFormat> {
    let trimmed = strip_bom(content).trim();

    // JSON. An HL7 v2 message never starts with a brace or a bracket, so
    // such a text goes to the JSON parser even when it is malformed or is
    // no FHIR resource: its error ("Invalid JSON … at line 3", "Not a FHIR
    // resource") says what is wrong instead of the HL7 lexer's "does not
    // start with MSH". An engine log does not start with its header
    // either: its first line is often a time stamp in brackets
    // ("[2026/03/02 08:00:07] [Lab In] Message 0-1 (inbound):"), and some
    // loggers use braces. Such a text is a log, read as HL7 v2, when it
    // holds a message header the parser can read. Where the text goes on
    // as JSON does (a quote, or an object or array in an array), the header
    // must be outside the strings of JSON, which holds none there: a
    // resource that holds a message in a string, pasted by hand with its
    // backslash or its line breaks not escaped, does not parse but holds
    // its header inside a string, and stays JSON. Where it does not (a
    // time stamp, a level word), no JSON string is open, and a quote in the
    // log's own text (a Windows folder ending in a backslash) cannot make
    // its header look like one.
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let json_like = matches!(trimmed[1..].trim_start().chars().next(), None | Some('"' | '{' | '[' | '}' | ']'));
        let log = if json_like {
            holds_header_outside_json_strings(trimmed.as_bytes())
        } else {
            // An array may also start with a number, true, false or null
            // (`[1, "MSH|…"]`): JSON that parses stays JSON. A log's time
            // stamp (`[2026/03/02 …`) never parses.
            crate::parser::hl7::delimiters::holds_readable_msh(trimmed.as_bytes())
                && serde_json::from_str::<serde::de::IgnoredAny>(trimmed).is_err()
        };
        return (!log).then_some(FhirFormat::Json);
    }

    // XML detection
    if trimmed.starts_with('<') || trimmed.starts_with("<?xml") {
        // Look for common FHIR root elements
        let fhir_types = [
            "<Patient", "<Observation", "<Bundle", "<Encounter",
            "<Condition", "<Procedure", "<MedicationRequest",
            "<DiagnosticReport", "<AllergyIntolerance", "<Immunization",
            "<Organization", "<Practitioner", "<Location",
            "<Medication", "<CarePlan", "<Goal", "<Device",
            "<DocumentReference", "<Composition", "<ValueSet",
            "<CodeSystem", "<StructureDefinition", "<CapabilityStatement",
            "<OperationOutcome",
        ];
        for ft in &fhir_types {
            if trimmed.contains(ft) {
                return Some(FhirFormat::Xml);
            }
        }
        // Any root element in the FHIR namespace, however the attribute is
        // quoted or spaced (`xmlns='…'` and `xmlns = "…"` are both XML).
        static FHIR_XMLNS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        let re = FHIR_XMLNS.get_or_init(|| {
            regex::Regex::new(r#"\bxmlns\s*=\s*(?:"http://hl7\.org/fhir"|'http://hl7\.org/fhir')"#).unwrap()
        });
        if re.is_match(trimmed) {
            return Some(FhirFormat::Xml);
        }
    }

    None
}

/// Whether `text` holds a message header the HL7 v2 parser can read
/// (`delimiters::holds_readable_msh`) outside the strings of JSON: after an
/// even number of quotes, counted from the start of the text, that no
/// backslash escapes inside a string. A string may run over several lines,
/// as one written by hand does. Valid JSON holds no header there: outside
/// its strings it has only punctuation, numbers, true, false and null.
///
/// The app's `holdsHeaderOutsideJsonStrings` (src/lib/fhir-detect.ts) is
/// the same scan.
fn holds_header_outside_json_strings(text: &[u8]) -> bool {
    let Some(last) = memchr::memmem::rfind(text, b"MSH") else {
        return false;
    };
    let mut in_string = false;
    let mut i = 0;
    while i <= last {
        let Some(off) = memchr::memchr3(b'"', b'\\', b'M', &text[i..=last]) else {
            break;
        };
        let at = i + off;
        i = at + 1;
        match text[at] {
            b'"' => in_string = !in_string,
            // The character it escapes, a quote included.
            b'\\' if in_string => i += 1,
            b'M' if !in_string && readable_msh_at(text, at) => return true,
            _ => {}
        }
    }
    false
}

/// The FHIR release a resource declares, which only conformance resources
/// do (`fhirVersion` of a CapabilityStatement, StructureDefinition or
/// ImplementationGuide); empty otherwise. `meta.versionId` is the
/// resource's own revision, not a FHIR version, and is not reported here.
fn declared_fhir_version(value: &Value) -> String {
    match value.get("fhirVersion") {
        Some(Value::String(v)) => v.clone(),
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}

/// Parse a FHIR JSON resource.
pub fn parse_fhir_json(content: &str) -> Result<FhirResource, String> {
    let value: Value = serde_json::from_str(content)
        .map_err(|e| format!("Invalid JSON: {}", e))?;

    let resource_type = value
        .get("resourceType")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Not a FHIR resource: the JSON document has no \"resourceType\"".to_string())?
        .to_string();

    let fhir_version = declared_fhir_version(&value);

    let notes = duplicate_properties(content)
        .into_iter()
        .map(|path| {
            let name = path.rsplit('.').next().unwrap_or(&path).to_string();
            FhirValidationIssue {
                severity: "error".into(),
                message: format!(
                    "Property '{}' appears more than once in the same object: FHIR JSON allows each property once, and only the last value was read, so an earlier one is not checked",
                    name
                ),
                path,
                rule_id: None,
            }
        })
        .collect();

    Ok(FhirResource {
        raw: content.to_string(),
        format: FhirFormat::Json,
        resource_type,
        fhir_version,
        json_value: Some(value),
        notes,
    })
}

/// Where a JSON value sits, built only when a path is reported.
#[derive(Clone, Copy)]
enum JsonStep<'a> {
    Root,
    Key(&'a JsonStep<'a>, &'a str),
    Index(&'a JsonStep<'a>, usize),
}

impl JsonStep<'_> {
    /// `entry[0].resource.gender`, in the form validation paths take.
    fn path(&self) -> String {
        match self {
            JsonStep::Root => String::new(),
            JsonStep::Key(parent, key) => {
                let head = parent.path();
                if head.is_empty() { key.to_string() } else { format!("{}.{}", head, key) }
            }
            JsonStep::Index(parent, i) => format!("{}[{}]", parent.path(), i),
        }
    }
}

/// The paths of the properties written more than once in the same JSON
/// object. serde_json keeps the last value of a repeated key and says
/// nothing, so `{"gender":"yes","gender":"male"}` validated clean: the
/// invalid value was simply gone. A second pass over the text finds them;
/// it keeps nothing but the keys of the object it is in.
fn duplicate_properties(content: &str) -> Vec<String> {
    use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
    use std::cell::RefCell;

    struct Scan<'s, 'p> {
        at: JsonStep<'p>,
        found: &'s RefCell<Vec<String>>,
    }

    impl<'de> DeserializeSeed<'de> for Scan<'_, '_> {
        type Value = ();
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
            d.deserialize_any(self)
        }
    }

    impl<'de> Visitor<'de> for Scan<'_, '_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a JSON value")
        }
        fn visit_bool<E>(self, _: bool) -> Result<(), E> { Ok(()) }
        fn visit_i64<E>(self, _: i64) -> Result<(), E> { Ok(()) }
        fn visit_u64<E>(self, _: u64) -> Result<(), E> { Ok(()) }
        fn visit_f64<E>(self, _: f64) -> Result<(), E> { Ok(()) }
        fn visit_str<E>(self, _: &str) -> Result<(), E> { Ok(()) }
        fn visit_unit<E>(self) -> Result<(), E> { Ok(()) }
        fn visit_none<E>(self) -> Result<(), E> { Ok(()) }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
            let mut i = 0;
            loop {
                let at = JsonStep::Index(&self.at, i);
                if seq.next_element_seed(Scan { at, found: self.found })?.is_none() {
                    return Ok(());
                }
                i += 1;
            }
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
            let mut seen: HashSet<String> = HashSet::new();
            while let Some(key) = map.next_key::<std::borrow::Cow<'de, str>>()? {
                let at = JsonStep::Key(&self.at, &key);
                if seen.contains(key.as_ref()) {
                    self.found.borrow_mut().push(at.path());
                }
                map.next_value_seed(Scan { at, found: self.found })?;
                seen.insert(key.into_owned());
            }
            Ok(())
        }
    }

    let found = RefCell::new(Vec::new());
    let mut de = serde_json::Deserializer::from_str(content);
    // The text already parsed once: an error here cannot happen, and would
    // only mean no duplicates are reported.
    let _ = Scan { at: JsonStep::Root, found: &found }.deserialize(&mut de);
    found.into_inner()
}

/// Parse a FHIR XML resource (basic parsing for tree view).
pub fn parse_fhir_xml(content: &str) -> Result<FhirResource, String> {
    let trimmed = content.trim();

    // Full XML -> JSON conversion so validation and tree building work on
    // XML resources exactly like on JSON ones.
    let (resource_type, mut json, outside) = xml::fhir_xml_to_json_checked(trimmed)?;
    // Booleans, numbers and repeating elements as the JSON encoding has
    // them, so XML validates and evaluates like the same resource in JSON.
    xml_types::apply(&mut json);

    let fhir_version = declared_fhir_version(&json);

    // An element outside the FHIR namespace is not FHIR, whatever its name:
    // `<Patient>` with no xmlns, or in another namespace, read as a Patient
    // with no finding.
    let notes = outside
        .map(|o| FhirValidationIssue {
            severity: "error".into(),
            message: match &o.namespace {
                None if o.narrative => "The narrative <div> is in no namespace: it is XHTML, in the namespace http://www.w3.org/1999/xhtml (xmlns=\"http://www.w3.org/1999/xhtml\" on the div)".to_string(),
                Some(ns) if o.narrative => format!(
                    "The narrative <div> is in the namespace {}, not in http://www.w3.org/1999/xhtml: it is not an XHTML narrative",
                    ns
                ),
                None => format!(
                    "<{}> is in no namespace: FHIR XML elements are in the namespace http://hl7.org/fhir (xmlns=\"http://hl7.org/fhir\" on the root element)",
                    o.element
                ),
                Some(ns) => format!(
                    "<{}> is in the namespace {}, not in http://hl7.org/fhir: it is not a FHIR element",
                    o.element, ns
                ),
            },
            path: o.path,
            rule_id: None,
        })
        .into_iter()
        .collect();

    Ok(FhirResource {
        raw: content.to_string(),
        format: FhirFormat::Xml,
        resource_type,
        fhir_version,
        json_value: Some(json),
        notes,
    })
}


/// Build tree nodes from a FHIR JSON resource.
pub fn build_fhir_tree_nodes(resource: &FhirResource) -> Vec<TreeNode> {
    match &resource.json_value {
        Some(value) => build_json_tree(value, &resource.resource_type, 0),
        None => build_xml_tree_simple(&resource.raw, &resource.resource_type),
    }
}

/// Build tree from JSON value, returning top-level property nodes.
fn build_json_tree(value: &Value, _resource_type: &str, _depth: u32) -> Vec<TreeNode> {
    let mut nodes = Vec::new();

    if let Value::Object(map) = value {
        for (i, (key, val)) in map.iter().enumerate() {
            let (preview, has_children, child_count) = describe_json_value(val);
            nodes.push(TreeNode {
                id: format!("fhir.{}", key),
                label: key.clone(),
                value_preview: preview,
                node_type: TreeNodeType::Field,
                depth: 1,
                has_children,
                is_truncated: false,
                child_count,
                code: None,
                code_desc: None,
            });
            // Safety: cap at 200 top-level nodes
            if i >= 200 {
                break;
            }
        }
    }

    nodes
}

/// Describe a JSON value for tree preview.
fn describe_json_value(val: &Value) -> (String, bool, usize) {
    match val {
        Value::Null => ("null".into(), false, 0),
        Value::Bool(b) => (b.to_string(), false, 0),
        Value::Number(n) => (n.to_string(), false, 0),
        Value::String(s) => {
            let preview: String = s.chars().take(80).collect();
            let display = if s.len() > 80 {
                format!("\"{}...\"", preview)
            } else {
                format!("\"{}\"", preview)
            };
            (display, false, 0)
        }
        Value::Array(arr) => {
            (format!("[{} items]", arr.len()), !arr.is_empty(), arr.len())
        }
        Value::Object(map) => {
            let type_hint = map
                .get("resourceType")
                .or_else(|| map.get("system"))
                .or_else(|| map.get("code"))
                .and_then(|v| v.as_str());
            let preview = match type_hint {
                Some(hint) => format!("{{{}...}}", hint),
                None => format!("{{{} properties}}", map.len()),
            };
            (preview, !map.is_empty(), map.len())
        }
    }
}

/// Get children of a FHIR tree node by path.
pub fn get_fhir_children(resource: &FhirResource, node_id: &str) -> Vec<TreeNode> {
    let json = match &resource.json_value {
        Some(v) => v,
        None => return Vec::new(),
    };

    // Navigate to the value at the given path
    let path = node_id.strip_prefix("fhir.").unwrap_or(node_id);
    let parts: Vec<&str> = path.split('.').collect();

    let mut current = json;
    for part in &parts {
        if let Ok(idx) = part.parse::<usize>() {
            current = match current.get(idx) {
                Some(v) => v,
                None => return Vec::new(),
            };
        } else {
            current = match current.get(*part) {
                Some(v) => v,
                None => return Vec::new(),
            };
        }
    }

    // Build children based on value type
    match current {
        Value::Object(map) => {
            map.iter()
                .enumerate()
                .map(|(_, (key, val))| {
                    let (preview, has_children, child_count) = describe_json_value(val);
                    TreeNode {
                        id: format!("{}.{}", node_id, key),
                        label: key.clone(),
                        value_preview: preview,
                        node_type: TreeNodeType::Component,
                        depth: (parts.len() as u32) + 2,
                        has_children,
                        is_truncated: false,
                        child_count,
                        code: None,
                        code_desc: None,
                    }
                })
                .collect()
        }
        Value::Array(arr) => {
            arr.iter()
                .enumerate()
                .take(500) // Cap to prevent huge arrays
                .map(|(i, val)| {
                    let (preview, has_children, child_count) = describe_json_value(val);
                    TreeNode {
                        id: format!("{}.{}", node_id, i),
                        label: format!("[{}]", i),
                        value_preview: preview,
                        node_type: TreeNodeType::Component,
                        depth: (parts.len() as u32) + 2,
                        has_children,
                        is_truncated: false,
                        child_count,
                        code: None,
                        code_desc: None,
                    }
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Basic XML tree for display (without full XML parsing dependency).
fn build_xml_tree_simple(xml: &str, resource_type: &str) -> Vec<TreeNode> {
    vec![TreeNode {
        id: "fhir.root".into(),
        label: resource_type.to_string(),
        value_preview: format!("XML {} resource ({} bytes)", resource_type, xml.len()),
        node_type: TreeNodeType::Segment,
        depth: 1,
        has_children: false,
        is_truncated: false,
        child_count: 0,
        code: None,
        code_desc: None,
    }]
}

/// Basic FHIR JSON validation.
///
/// Runs on the root resource and on every resource nested inside it —
/// Bundle entries and `contained` resources. A Bundle whose entries were
/// never looked at reports itself clean while carrying a broken
/// Observation, and "clean" is exactly the conclusion the person who opened
/// it draws.
pub fn validate_fhir_json(resource: &FhirResource) -> Vec<FhirValidationIssue> {
    // What only the text showed (a repeated JSON property, an XML element
    // outside the FHIR namespace) comes first.
    let mut issues = resource.notes.clone();

    let json = match &resource.json_value {
        Some(v) => v,
        None => {
            issues.push(FhirValidationIssue {
                severity: "error".into(),
                message: "No JSON content available for validation".into(),
                path: "".into(),
                rule_id: None,
            });
            return issues;
        }
    };

    validate_resource_at(json, "", Nesting::Root, &mut issues);
    issues
}

/// Where a resource sits, which decides what an absent `id` means.
#[derive(Clone, Copy)]
enum Nesting {
    Root,
    /// A Bundle entry: whether it needs an id depends on its fullUrl — a
    /// `urn:uuid:` or `urn:oid:` *is* its identity inside the bundle — so
    /// that is judged where the fullUrl is, in [`validate_bundle`].
    Entry,
    Contained,
}

fn push(issues: &mut Vec<FhirValidationIssue>, severity: &str, message: String, path: String) {
    issues.push(FhirValidationIssue {
        severity: severity.into(),
        message,
        path,
        rule_id: None,
    });
}

fn at(prefix: &str, path: &str) -> String {
    format!("{}{}", prefix, path)
}

fn validate_resource_at(
    json: &Value,
    prefix: &str,
    nesting: Nesting,
    issues: &mut Vec<FhirValidationIssue>,
) {
    let resource_type = json.get("resourceType").and_then(|v| v.as_str());
    if resource_type.is_none() {
        push(issues, "error", "Missing required field: resourceType".into(), at(prefix, "resourceType"));
    }

    match nesting {
        Nesting::Root => {
            if json.get("id").is_none() {
                push(issues, "info", "Resource has no 'id' field".into(), at(prefix, "id"));
            }
            if json.get("meta").is_none() {
                push(issues, "info", "Resource has no 'meta' field (recommended)".into(), at(prefix, "meta"));
            }
        }
        Nesting::Entry => {}
        Nesting::Contained => {
            if json.get("id").is_none() {
                push(
                    issues,
                    "warning",
                    "Contained resource has no 'id' — nothing can reference it as #id".into(),
                    at(prefix, "id"),
                );
            }
        }
    }

    // meta.profile declarations: canonical URLs are surfaced and malformed
    // entries flagged. Whether conformance against the profile is actually
    // checked depends on the installed packages, so the caller reports that
    // rather than this function claiming either way.
    if let Some(profiles) = json.get("meta").and_then(|m| m.get("profile")) {
        match profiles.as_array() {
            Some(list) => {
                for (i, p) in list.iter().enumerate() {
                    let path = at(prefix, &format!("meta.profile[{}]", i));
                    match p.as_str() {
                        Some(url) if is_absolute_uri(url) => {
                            push(issues, "info", format!("Declares profile {}", url), path);
                        }
                        Some(url) => push(
                            issues,
                            "warning",
                            format!("meta.profile entry '{}' is not an absolute canonical URI", url),
                            path,
                        ),
                        None => push(issues, "warning", "meta.profile entries must be strings".into(), path),
                    }
                }
            }
            None => push(
                issues,
                "warning",
                "meta.profile must be an array of canonical URLs".into(),
                at(prefix, "meta.profile"),
            ),
        }
    }

    // Resource-type-specific validations. Structure and cardinality come
    // from the built-in R4 core definitions; what stays here is what a
    // StructureDefinition cannot say (terminology) and the Bundle rules.
    match resource_type {
        Some("Patient") => validate_patient(json, prefix, issues),
        Some("Bundle") => validate_bundle(json, prefix, issues),
        _ => {}
    }

    if let Some(Value::Array(contained)) = json.get("contained") {
        for (j, inner) in contained.iter().enumerate() {
            let inner_prefix = at(prefix, &format!("contained[{}].", j));
            validate_resource_at(inner, &inner_prefix, Nesting::Contained, issues);
        }
    }
}

/// FHIR `canonical` is URI-based, not HTTP-only: `urn:oid:...`, `urn:uuid:...`
/// and other absolute URIs are all valid profile declarations. Accept any
/// `scheme:rest` with an RFC 3986 scheme and a non-empty, whitespace-free
/// remainder; reject relative references.
fn is_absolute_uri(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once(':') else {
        return false;
    };
    let scheme_ok = !scheme.is_empty()
        && scheme.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.');
    scheme_ok && !rest.is_empty() && !s.chars().any(|c| c.is_whitespace())
}

fn validate_patient(json: &Value, prefix: &str, issues: &mut Vec<FhirValidationIssue>) {
    // Patient should have a name
    if json.get("name").is_none() {
        push(issues, "warning", "Patient resource should have a 'name' field".into(), at(prefix, "name"));
    }

    // Check gender values
    if let Some(gender) = json.get("gender").and_then(|v| v.as_str()) {
        let valid = ["male", "female", "other", "unknown"];
        if !valid.contains(&gender) {
            push(
                issues,
                "error",
                format!("Invalid gender value '{}'. Must be one of: male, female, other, unknown", gender),
                at(prefix, "gender"),
            );
        }
    }

    // Cardinality and the lexical form of birthDate are the built-in R4
    // core's job; what it deliberately leaves alone is terminology, which
    // is why the gender check above stays here.
}

/// A transient identity: the urn is the resource's name inside the bundle
/// and the resource need not carry an id of its own.
fn is_transient_full_url(url: &str) -> bool {
    url.starts_with("urn:uuid:") || url.starts_with("urn:oid:")
}

/// Bundle rules from the specification's "Resource URL & Uniqueness rules":
/// every entry carries a fullUrl (POST requests excepted), a persistent
/// fullUrl agrees with the resource's own type and id, fullUrls are unique
/// outside history bundles — and then every entry is validated as the
/// resource it is, and every Reference inside the bundle is checked to
/// resolve against it.
fn validate_bundle(json: &Value, prefix: &str, issues: &mut Vec<FhirValidationIssue>) {
    let bundle_type = json.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if bundle_type.is_empty() {
        push(issues, "error", "Bundle must have 'type' field".into(), at(prefix, "type"));
    }

    let Some(Value::Array(entries)) = json.get("entry") else {
        return;
    };

    let mut seen_full_urls: HashSet<String> = HashSet::new();
    for (i, entry) in entries.iter().enumerate() {
        let entry_prefix = at(prefix, &format!("entry[{}].", i));
        let full_url = entry.get("fullUrl").and_then(|v| v.as_str());
        let is_post = entry
            .get("request")
            .and_then(|r| r.get("method"))
            .and_then(|m| m.as_str())
            .is_some_and(|m| m.eq_ignore_ascii_case("POST"));

        let Some(resource) = entry.get("resource") else {
            push(
                issues,
                "warning",
                format!("Bundle entry[{}] has no 'resource' field", i),
                at(&entry_prefix, "resource"),
            );
            continue;
        };
        let resource_type = resource.get("resourceType").and_then(|v| v.as_str());
        let id = resource.get("id").and_then(|v| v.as_str());

        match full_url {
            None => {
                if !is_post {
                    push(
                        issues,
                        "warning",
                        format!("Bundle entry[{}] has no fullUrl — required except on a POST request", i),
                        at(&entry_prefix, "fullUrl"),
                    );
                }
            }
            Some(url) => {
                if !is_absolute_uri(url) {
                    push(
                        issues,
                        "warning",
                        format!("fullUrl '{}' must be an absolute URL or a urn", url),
                        at(&entry_prefix, "fullUrl"),
                    );
                }
                if !seen_full_urls.insert(url.to_string()) && bundle_type != "history" {
                    push(
                        issues,
                        "warning",
                        format!("fullUrl '{}' appears more than once in this Bundle (bdl-7)", url),
                        at(&entry_prefix, "fullUrl"),
                    );
                }
                if !is_transient_full_url(url) {
                    match (resource_type, id) {
                        (Some(rt), Some(id)) if !url.ends_with(&format!("/{}/{}", rt, id)) => push(
                            issues,
                            "warning",
                            format!("fullUrl '{}' disagrees with the resource's own identity {}/{}", url, rt, id),
                            at(&entry_prefix, "fullUrl"),
                        ),
                        (_, None) => push(
                            issues,
                            "warning",
                            format!(
                                "Resource has no 'id', but its fullUrl '{}' is persistent (not a urn) — \
                                 the two are required to agree",
                                url
                            ),
                            at(&entry_prefix, "resource.id"),
                        ),
                        _ => {}
                    }
                }
            }
        }

        validate_resource_at(resource, &at(&entry_prefix, "resource."), Nesting::Entry, issues);
    }

    check_bundle_references(json, entries, bundle_type, prefix, issues);
}

/// A reference inside a bundle must reach something. Local references —
/// `urn:uuid:…`, `Type/id`, `#contained` — are checked against the bundle
/// itself; an absolute URL may point outside, except in a document, which
/// the specification requires to be self-contained.
fn check_bundle_references(
    bundle: &Value,
    entries: &[Value],
    bundle_type: &str,
    prefix: &str,
    issues: &mut Vec<FhirValidationIssue>,
) {
    let mut full_urls: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    // Every entry a `Type/id` names: by its resource's own type and id, and
    // by a fullUrl ending in them.
    let mut identities: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for (i, entry) in entries.iter().enumerate() {
        if let Some(url) = entry.get("fullUrl").and_then(|v| v.as_str()) {
            full_urls.entry(url).or_insert(i);
            if !url.starts_with("urn:") {
                let mut parts = url.rsplit('/');
                if let (Some(id), Some(rt)) = (parts.next(), parts.next()) {
                    identities.entry(format!("{}/{}", rt, id)).or_default().push(i);
                }
            }
        }
        if let Some(resource) = entry.get("resource") {
            if let (Some(rt), Some(id)) = (
                resource.get("resourceType").and_then(|v| v.as_str()),
                resource.get("id").and_then(|v| v.as_str()),
            ) {
                identities.entry(format!("{}/{}", rt, id)).or_default().push(i);
            }
        }
    }
    // A relative reference ("Patient/1") names an entry by its identity, and
    // an entry's fullUrl ends in that identity. An absolute one names an
    // entry only by matching its fullUrl exactly: "https://b.example/Patient/1"
    // is not the entry "https://a.example/fhir/Patient/1", even though the
    // two end the same way.
    // Inside an entry with a RESTful fullUrl, only that server's resource
    // counts, as in the Bundle view and resolve() (bundle::resolve_relative).
    // With no server to go by, a Type/id that names different resources on
    // different servers names none of them.
    let same = |a: &usize, b: &usize| {
        let url = |i: usize| entries[i].get("fullUrl").and_then(|v| v.as_str());
        a == b || url(*a).is_some() && url(*a) == url(*b) || entries[*a].get("resource") == entries[*b].get("resource")
    };
    let resolves_relative = |target: &str, from: Option<&str>| -> bool {
        bundle::resolve_relative(
            target,
            from,
            |url| full_urls.get(url).copied(),
            |id| identities.get(id).cloned().unwrap_or_default(),
            same,
        )
        .is_some()
    };
    // Matched by type and id in more than one entry, with no server to
    // choose one by: different resources, or it would have resolved.
    let ambiguous = |target: &str, from: Option<&str>| -> bool {
        from.and_then(bundle::restful_base).is_none() && identities.get(target).is_some_and(|m| m.len() > 1)
    };
    let resolves_absolute = |target: &str| -> bool { full_urls.contains_key(target) };
    // Outside the types that carry a related set of resources, an
    // unresolved local reference is a note rather than a defect: a searchset
    // legitimately returns only part of a graph.
    let severity = match bundle_type {
        "message" | "document" | "transaction" | "batch" | "collection" => "warning",
        _ => "info",
    };
    let _ = bundle;

    for (i, entry) in entries.iter().enumerate() {
        let Some(resource) = entry.get("resource") else { continue };
        let resource_prefix = at(prefix, &format!("entry[{}].resource.", i));
        let mut refs = Vec::new();
        collect_references(resource, "", &mut refs);
        for (path, target) in refs {
            let ok = if let Some(local_id) = target.strip_prefix('#') {
                // "#x" names a resource contained in the entry's resource —
                // also from inside another contained resource, which cannot
                // contain anything itself.
                resource
                    .get("contained")
                    .and_then(|c| c.as_array())
                    .is_some_and(|c| c.iter().any(|r| r.get("id").and_then(|v| v.as_str()) == Some(local_id)))
            } else if target.starts_with("urn:") {
                resolves_absolute(&target)
            } else if !target.contains("://") {
                resolves_relative(&target, entry.get("fullUrl").and_then(|v| v.as_str()))
            } else {
                // Absolute: external unless the document must be self-contained.
                bundle_type != "document" || resolves_absolute(&target)
            };
            if !ok {
                let message = if ambiguous(&target, entry.get("fullUrl").and_then(|v| v.as_str())) {
                    format!(
                        "Reference '{}' matches different resources on different servers in this Bundle, \
                         and the entry it sits in has no RESTful fullUrl to tell which",
                        target
                    )
                } else {
                    format!("Reference '{}' does not resolve to anything in this Bundle", target)
                };
                push(issues, severity, message, at(&resource_prefix, &path));
            }
        }
    }
}

/// Every `reference` string below `value`, with the JSON path it sits at —
/// including those inside `contained` resources, whose references resolve
/// against the same bundle and the same containing resource.
fn collect_references(value: &Value, path: &str, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let child = if path.is_empty() { k.clone() } else { format!("{}.{}", path, k) };
                if k == "reference" {
                    if let Some(s) = v.as_str() {
                        out.push((child, s.trim().to_string()));
                        continue;
                    }
                }
                collect_references(v, &child, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                collect_references(v, &format!("{}[{}]", path, i), out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A document that nests through serde_json's internal raw-value key got
    /// past its nesting limit and ended the process with a stack overflow
    /// (RUSTSEC-2026-0650, before serde_json 1.0.157). It must come back as
    /// an ordinary result, on a test thread's default stack.
    #[test]
    fn deep_nesting_through_the_raw_value_key_does_not_overflow_the_stack() {
        let mut nested = "1".to_string();
        for _ in 0..400 {
            let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120))
                .replace('\\', "\\u005c")
                .replace('"', "\\u0022");
            nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
        }
        assert!(parse_fhir_json(&nested).is_err());
    }

    /// A property written twice is an error, whichever value came first: the
    /// invalid one used to vanish when it was not the last.
    #[test]
    fn duplicate_json_properties_are_reported() {
        let issues = |json: &str| validate_fhir_json(&parse_fhir_json(json).unwrap());
        let both = r#"{"resourceType":"Patient","id":"p","gender":"yes","gender":"male"}"#;
        let found = issues(both);
        let dup = found.iter().find(|i| i.path == "gender" && i.message.contains("more than once")).expect("duplicate");
        assert_eq!(dup.severity, "error");
        // Nested objects and arrays, with the path validation uses.
        let nested = r#"{"resourceType":"Bundle","type":"collection","entry":[{"resource":{"resourceType":"Patient","id":"a","id":"b"}}]}"#;
        assert_eq!(duplicate_properties(nested), vec!["entry[0].resource.id".to_string()]);
        // Numbers (read with arbitrary precision) and escaped keys.
        assert!(duplicate_properties(r#"{"a":1.50,"b":[1,2],"c":{"d":2}}"#).is_empty());
        assert_eq!(duplicate_properties(r#"{"a":1,"a":2}"#), vec!["a".to_string()]);
        assert!(!issues(r#"{"resourceType":"Patient","id":"p","gender":"male"}"#)
            .iter()
            .any(|i| i.message.contains("more than once")));
    }

    #[test]
    fn test_detect_fhir_json() {
        let json = r#"{"resourceType": "Patient", "id": "123"}"#;
        assert_eq!(detect_fhir(json), Some(FhirFormat::Json));
    }

    #[test]
    fn fhir_xml_is_detected_whatever_the_xmlns_quoting() {
        for xml in [
            "<ServiceRequest xmlns='http://hl7.org/fhir'><status value='active'/></ServiceRequest>",
            "<Specimen xmlns = \"http://hl7.org/fhir\"><id value=\"s\"/></Specimen>",
            "<?xml version='1.0'?>\n<Specimen\n  xmlns=\"http://hl7.org/fhir\"/>",
        ] {
            assert_eq!(detect_fhir(xml), Some(FhirFormat::Xml), "{xml}");
        }
        assert_eq!(detect_fhir("<Specimen xmlns='http://example.org'/>"), None);
        let (rt, json) = xml::fhir_xml_to_json(
            "<ServiceRequest xmlns='http://hl7.org/fhir'><status value='active'/></ServiceRequest>",
        )
        .unwrap();
        assert_eq!(rt, "ServiceRequest");
        assert_eq!(json["status"], "active");
    }

    #[test]
    fn a_utf16_fhir_file_decodes_to_fhir() {
        let text = r#"{"resourceType":"Patient","id":"x"}"#;
        for (bom, le) in [(&b"\xFF\xFE"[..], true), (&b"\xFE\xFF"[..], false)] {
            let mut bytes = bom.to_vec();
            for u in text.encode_utf16() {
                bytes.extend(if le { u.to_le_bytes() } else { u.to_be_bytes() });
            }
            let decoded = crate::parser::hl7::charset::decode_input(&bytes);
            assert_eq!(decoded.text, text);
            assert_eq!(detect_fhir(&decoded.text), Some(FhirFormat::Json));
        }
    }

    #[test]
    fn test_detect_fhir_xml() {
        let xml = r#"<Patient xmlns="http://hl7.org/fhir"><id value="123"/></Patient>"#;
        assert_eq!(detect_fhir(xml), Some(FhirFormat::Xml));
    }

    #[test]
    fn test_detect_not_fhir() {
        assert_eq!(detect_fhir("MSH|^~\\&|"), None);
        assert_eq!(detect_fhir("Hello world"), None);
    }

    /// Which parser each kind of text goes to: the app's own copy of the
    /// rule (src/lib/fhir-detect.ts) is held to the same cases.
    #[test]
    fn text_goes_to_the_parser_the_app_and_the_cli_agree_on() {
        #[derive(serde::Deserialize)]
        struct Case {
            name: String,
            text: String,
            expect: Option<String>,
        }
        let cases: Vec<Case> = serde_json::from_str(include_str!("../../../tests/fixtures/fhir-detection.json")).unwrap();
        assert!(cases.len() >= 20);
        for case in cases {
            let got = detect_fhir(&case.text).map(|f| match f {
                FhirFormat::Json => "json",
                FhirFormat::Xml => "xml",
            });
            assert_eq!(got, case.expect.as_deref(), "{}", case.name);
        }
    }

    /// An engine log whose first line is a time stamp in brackets is HL7
    /// v2 with text before its messages, not JSON that does not parse.
    #[test]
    fn a_log_that_starts_with_a_bracket_is_no_json() {
        use crate::parser::hl7::message_list::samples::{sample, Style};
        for style in Style::ALL {
            assert_eq!(detect_fhir(&sample(style, 12, 7).text), None, "{style:?}");
        }
        assert_eq!(detect_fhir("[1, 2]"), Some(FhirFormat::Json));
        assert!(parse_fhir_json("[1, 2]").unwrap_err().starts_with("Not a FHIR resource"));
    }

    /// A message pasted by hand into a resource's string, its backslash or
    /// its line breaks not escaped: the JSON does not parse, but its header
    /// is inside a string. It stays JSON, whose parser says what is wrong,
    /// instead of being read as a log whose message is converted. So does
    /// an array of resources cut short, which holds no header.
    #[test]
    fn a_header_inside_a_json_string_makes_no_log() {
        let pasted = "{\n  \"resourceType\": \"Parameters\",\n  \"parameter\": [{\"name\": \"m\", \"valueString\": \"MSH|^~\\&|A|B|C|D|20260302||ADT^A01|1|P|2.5\\rPID|1||123^^^H^MR||DOE^JOHN\"}]\n}\n";
        let lines = "{\"resourceType\": \"Communication\", \"payload\": [{\"contentString\": \"MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\nPID|1\nMSH|^~\\&|A|B|C|D|1||ADT^A01|2|P|2.5\nPID|2\"}]}";
        let cut = "[\n  {\n    \"resourceType\": \"Patient\",\n    \"id\": \"p1\"\n  },\n";
        for text in [pasted, lines, cut, &format!("[{pasted}]")] {
            assert_eq!(detect_fhir(text), Some(FhirFormat::Json), "{text}");
            assert!(parse_fhir_json(text).unwrap_err().starts_with("Invalid JSON"), "{text}");
        }
        // A quote a backslash escapes does not end the string.
        assert!(!holds_header_outside_json_strings(br#"{"a":"\"MSH|^~\\&|A|B"}"#));
        assert!(holds_header_outside_json_strings(b"{\"a\":\"\\\"\"}\nMSH|^~\\&|A|B"));
        // A backslash outside a string escapes nothing: the quote after it
        // opens one.
        assert!(holds_header_outside_json_strings(b"{C:\\logs\\\"x\"}\nMSH|^~\\&|A|B"));
        // A backslash at the end of the text.
        assert!(!holds_header_outside_json_strings(b"{\"a\":\"MSH|^~\\&|A\\"));
        assert!(!holds_header_outside_json_strings(b"{\"a\":\"x\\"));
    }

    /// The app says this reason in the user's language (`parseFailureReason`
    /// in src/lib/unparsed.ts, whose test reads it here): a change of
    /// wording here needs one there.
    #[test]
    fn json_that_is_not_fhir_says_so() {
        // Routed to the JSON parser, whose error names the real problem.
        assert_eq!(detect_fhir(r#"{"name": "package"}"#), Some(FhirFormat::Json));
        let err = parse_fhir_json(r#"{"name": "package"}"#).unwrap_err();
        assert_eq!(err, "Not a FHIR resource: the JSON document has no \"resourceType\"");
        assert_eq!(parse_fhir_json("[1, 2]").unwrap_err(), err);
        assert_eq!(detect_fhir(r#"{"resourceType":"Patient","id":"p1",}"#), Some(FhirFormat::Json));
        assert!(parse_fhir_json(r#"{"resourceType":"Patient","id":"p1",}"#).unwrap_err().starts_with("Invalid JSON"));
    }

    /// The "Opened as text" dialog reads these reasons to say, in the
    /// user's language, what is wrong and where (`jsonErrorDetail` in
    /// src/lib/unparsed.ts): a change of wording here needs one there.
    #[test]
    fn invalid_json_reasons_keep_the_wording_the_app_translates() {
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        let cases: &[(&str, &str)] = &[
            (r#"{"a":"#, "EOF while parsing a value at line 1 column 5"),
            (r#"{"a":1"#, "EOF while parsing an object at line 1 column 6"),
            (r#"[1"#, "EOF while parsing a list at line 1 column 2"),
            (r#"{"a":"x"#, "EOF while parsing a string at line 1 column 7"),
            (r#"{"a" 1}"#, "expected `:` at line 1 column 6"),
            (r#"[1 2]"#, "expected `,` or `]` at line 1 column 4"),
            (r#"{"a":1 "b":2}"#, "expected `,` or `}` at line 1 column 8"),
            (r#"{"a":}"#, "expected value at line 1 column 6"),
            (r#"{"a":tru}"#, "expected ident at line 1 column 9"),
            (r#"{a:1}"#, "key must be a string at line 1 column 2"),
            (r#"{"a":1,}"#, "trailing comma at line 1 column 8"),
            (r#"{"a":1} x"#, "trailing characters at line 1 column 9"),
            (r#"{"a":-}"#, "invalid number at line 1 column 7"),
            (r#"{"a":"\q"}"#, "invalid escape at line 1 column 8"),
            ("{\"a\":\"\t\"}", "control character (\\u0000-\\u001F) found while parsing a string at line 1 column 7"),
            (&deep, "recursion limit exceeded at line 1 column 128"),
        ];
        for (text, reason) in cases {
            assert_eq!(parse_fhir_json(text).unwrap_err(), format!("Invalid JSON: {reason}"), "{text}");
        }
    }

    #[test]
    fn fhir_version_is_not_the_resource_version() {
        let r = parse_fhir_json(r#"{"resourceType":"Patient","meta":{"versionId":"1"}}"#).unwrap();
        assert_eq!(r.fhir_version, "");
        let r = parse_fhir_json(r#"{"resourceType":"CapabilityStatement","fhirVersion":"4.0.1"}"#).unwrap();
        assert_eq!(r.fhir_version, "4.0.1");
    }

    #[test]
    fn test_detect_fhir_with_utf8_bom() {
        // Windows editors prepend U+FEFF; str::trim does not strip it.
        let json = "\u{feff}{\"resourceType\": \"Patient\", \"id\": \"123\"}";
        assert_eq!(detect_fhir(json), Some(FhirFormat::Json));
        let xml = "\u{feff}<Patient xmlns=\"http://hl7.org/fhir\"><id value=\"123\"/></Patient>";
        assert_eq!(detect_fhir(xml), Some(FhirFormat::Xml));
        assert_eq!(strip_bom("\u{feff}abc"), "abc");
        assert_eq!(strip_bom("abc"), "abc");
        // A BOM-prefixed document must also parse, not just be detected.
        assert!(parse_fhir_json(strip_bom(json)).is_ok());
    }

    #[test]
    fn test_parse_fhir_json() {
        let json = r#"{"resourceType": "Patient", "id": "123", "name": [{"family": "Doe"}]}"#;
        let resource = parse_fhir_json(json).unwrap();
        assert_eq!(resource.resource_type, "Patient");
        assert_eq!(resource.format, FhirFormat::Json);
    }

    #[test]
    fn test_fhir_tree_nodes() {
        let json = r#"{"resourceType": "Patient", "id": "123", "active": true}"#;
        let resource = parse_fhir_json(json).unwrap();
        let nodes = build_fhir_tree_nodes(&resource);
        assert_eq!(nodes.len(), 3); // resourceType, id, active
    }

    #[test]
    fn test_validate_patient() {
        let json = r#"{"resourceType": "Patient", "gender": "invalid_value"}"#;
        let resource = parse_fhir_json(json).unwrap();
        let issues = validate_fhir_json(&resource);
        assert!(issues.iter().any(|i| i.path == "gender" && i.severity == "error"));
    }

    #[test]
    fn test_fhir_children() {
        let json = r#"{"resourceType": "Patient", "name": [{"family": "Doe", "given": ["John"]}]}"#;
        let resource = parse_fhir_json(json).unwrap();
        let children = get_fhir_children(&resource, "fhir.name");
        assert_eq!(children.len(), 1); // One array element
        let grandchildren = get_fhir_children(&resource, "fhir.name.0");
        assert_eq!(grandchildren.len(), 2); // family, given
    }

    #[test]
    fn test_meta_profile_surfaced_and_linted() {
        let json = r#"{"resourceType": "Patient", "id": "x", "name": [{"family": "D"}],
            "meta": {"profile": ["http://hl7.org/fhir/StructureDefinition/Patient",
                                 "urn:oid:2.16.840.1.113883.2.9.10.1.1",
                                 "not-a-url"]}}"#;
        let resource = parse_fhir_json(json).unwrap();
        let issues = validate_fhir_json(&resource);
        assert!(issues.iter().any(|i| i.path == "meta.profile[0]"
            && i.severity == "info"
            && i.message.contains("Declares profile")));
        // canonical is URI-based, not HTTP-only: urn: schemes are valid
        assert!(issues.iter().any(|i| i.path == "meta.profile[1]"
            && i.severity == "info"
            && i.message.contains("Declares profile")));
        assert!(issues.iter().any(|i| i.path == "meta.profile[2]"
            && i.severity == "warning"
            && i.message.contains("not an absolute canonical URI")));
    }

    #[test]
    fn test_meta_profile_must_be_array() {
        let json = r#"{"resourceType": "Patient", "id": "x", "name": [{"family": "D"}],
            "meta": {"profile": "http://example.org/p"}}"#;
        let resource = parse_fhir_json(json).unwrap();
        let issues = validate_fhir_json(&resource);
        assert!(issues.iter().any(|i| i.path == "meta.profile" && i.severity == "warning"));
    }

    fn issues_for(json: &str) -> Vec<FhirValidationIssue> {
        validate_fhir_json(&parse_fhir_json(json).unwrap())
    }

    fn has(issues: &[FhirValidationIssue], path: &str, severity: &str, text: &str) -> bool {
        issues
            .iter()
            .any(|i| i.path == path && i.severity == severity && i.message.contains(text))
    }

    #[test]
    fn bundle_entries_are_validated_as_the_resources_they_are() {
        // A message bundle the way NHS and IHE write them: urn:uuid
        // fullUrls, no ids anywhere. The first Patient has a bad gender,
        // the second declares a profile.
        let issues = issues_for(
            r#"{"resourceType": "Bundle", "type": "message", "entry": [
                {"fullUrl": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001",
                 "resource": {"resourceType": "Patient", "gender": "malle"}},
                {"fullUrl": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000002",
                 "resource": {"resourceType": "Observation", "status": "final", "code": {"text": "x"},
                              "meta": {"profile": ["http://example.org/StructureDefinition/x"]},
                              "subject": {"reference": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001"}}}
            ]}"#,
        );
        assert!(has(&issues, "entry[0].resource.gender", "error", "Invalid gender"), "{issues:?}");
        assert!(has(&issues, "entry[1].resource.meta.profile[0]", "info", "Declares profile"), "{issues:?}");
        // A urn:uuid entry needs no id of its own: nothing about ids.
        assert!(!issues.iter().any(|i| i.path.ends_with(".id")), "{issues:?}");
        // The reference resolves against the other entry's fullUrl.
        assert!(!issues.iter().any(|i| i.message.contains("does not resolve")), "{issues:?}");
    }

    #[test]
    fn a_persistent_full_url_must_agree_with_the_resource_identity() {
        let issues = issues_for(
            r#"{"resourceType": "Bundle", "type": "collection", "entry": [
                {"fullUrl": "http://srv/fhir/Patient/1", "resource": {"resourceType": "Patient", "id": "1", "name": [{}]}},
                {"fullUrl": "http://srv/fhir/Patient/2", "resource": {"resourceType": "Patient", "id": "9", "name": [{}]}},
                {"fullUrl": "http://srv/fhir/Patient/3", "resource": {"resourceType": "Patient", "name": [{}]}},
                {"fullUrl": "Patient/4", "resource": {"resourceType": "Patient", "id": "4", "name": [{}]}}
            ]}"#,
        );
        assert!(!issues.iter().any(|i| i.path.starts_with("entry[0].")), "{issues:?}");
        assert!(has(&issues, "entry[1].fullUrl", "warning", "disagrees"), "{issues:?}");
        assert!(has(&issues, "entry[2].resource.id", "warning", "persistent"), "{issues:?}");
        assert!(has(&issues, "entry[3].fullUrl", "warning", "absolute"), "{issues:?}");
    }

    #[test]
    fn a_missing_full_url_is_reported_except_on_a_post() {
        let issues = issues_for(
            r#"{"resourceType": "Bundle", "type": "transaction", "entry": [
                {"resource": {"resourceType": "Patient", "name": [{}]}, "request": {"method": "POST", "url": "Patient"}},
                {"resource": {"resourceType": "Patient", "name": [{}]}}
            ]}"#,
        );
        assert!(!issues.iter().any(|i| i.path == "entry[0].fullUrl"), "{issues:?}");
        assert!(has(&issues, "entry[1].fullUrl", "warning", "no fullUrl"), "{issues:?}");
    }

    #[test]
    fn duplicate_full_urls_are_reported_outside_history_bundles() {
        let two = r#"[{"fullUrl": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001", "resource": {"resourceType": "Patient", "name": [{}]}},
                       {"fullUrl": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001", "resource": {"resourceType": "Patient", "name": [{}]}}]"#;
        let dup = issues_for(&format!(r#"{{"resourceType": "Bundle", "type": "collection", "entry": {two}}}"#));
        assert!(has(&dup, "entry[1].fullUrl", "warning", "more than once"), "{dup:?}");
        let history = issues_for(&format!(r#"{{"resourceType": "Bundle", "type": "history", "entry": {two}}}"#));
        assert!(!history.iter().any(|i| i.message.contains("more than once")), "{history:?}");
    }

    #[test]
    fn dangling_references_inside_a_bundle_are_reported() {
        let issues = issues_for(
            r##"{"resourceType": "Bundle", "type": "message", "entry": [
                {"fullUrl": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001",
                 "resource": {"resourceType": "DiagnosticReport", "id": "r", "status": "final",
                              "result": [{"reference": "urn:uuid:aaaaaaaa-0000-4000-8000-00000000dead"},
                                         {"reference": "Observation/o1"}],
                              "subject": {"reference": "http://elsewhere.example/fhir/Patient/p9"},
                              "performer": [{"reference": "#org"}],
                              "contained": [{"resourceType": "Organization", "id": "org"}]}},
                {"fullUrl": "http://srv/fhir/Observation/o1",
                 "resource": {"resourceType": "Observation", "id": "o1", "status": "final", "code": {"text": "x"}}}
            ]}"##,
        );
        assert!(has(&issues, "entry[0].resource.result[0].reference", "warning", "does not resolve"), "{issues:?}");
        // Observation/o1 is there, under a persistent fullUrl.
        assert!(!issues.iter().any(|i| i.path == "entry[0].resource.result[1].reference"), "{issues:?}");
        // An absolute reference may point outside a message bundle.
        assert!(!issues.iter().any(|i| i.path == "entry[0].resource.subject.reference"), "{issues:?}");
        // #org is contained right there.
        assert!(!issues.iter().any(|i| i.path == "entry[0].resource.performer[0].reference"), "{issues:?}");

        // In a document nothing may point outside.
        let doc = issues_for(
            r#"{"resourceType": "Bundle", "type": "document", "entry": [
                {"fullUrl": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001",
                 "resource": {"resourceType": "Composition", "id": "c", "subject": {"reference": "http://elsewhere.example/fhir/Patient/p9"}}}
            ]}"#,
        );
        assert!(has(&doc, "entry[0].resource.subject.reference", "warning", "does not resolve"), "{doc:?}");

        // A searchset legitimately returns part of a graph: a note, not a defect.
        let search = issues_for(
            r#"{"resourceType": "Bundle", "type": "searchset", "entry": [
                {"fullUrl": "http://srv/fhir/Observation/o1",
                 "resource": {"resourceType": "Observation", "id": "o1", "status": "final", "code": {"text": "x"},
                              "subject": {"reference": "Patient/p1"}}}
            ]}"#,
        );
        assert!(has(&search, "entry[0].resource.subject.reference", "info", "does not resolve"), "{search:?}");
    }

    #[test]
    fn an_absolute_reference_matches_an_entry_only_by_its_exact_full_url() {
        // Same Type/id, different server: not the same resource. In a
        // document that is a reference outside the bundle.
        let doc = |target: &str| issues_for(&format!(
            r#"{{"resourceType": "Bundle", "type": "document", "entry": [
                {{"fullUrl": "https://a.example/fhir/Patient/1", "resource": {{"resourceType": "Patient", "id": "1", "name": [{{}}]}}}},
                {{"fullUrl": "https://a.example/fhir/Composition/c",
                 "resource": {{"resourceType": "Composition", "id": "c", "subject": {{"reference": "{target}"}}}}}}
            ]}}"#
        ));
        let dangling = |issues: &[FhirValidationIssue]| issues.iter().any(|i| i.path == "entry[1].resource.subject.reference");
        assert!(dangling(&doc("https://b.example/Patient/1")), "different server must not resolve");
        assert!(!dangling(&doc("https://a.example/fhir/Patient/1")), "the exact fullUrl resolves");
        assert!(!dangling(&doc("Patient/1")), "a relative reference resolves by identity");
        assert!(dangling(&doc("Patient/2")), "a relative reference to nothing does not");
    }

    /// A relative reference in an entry with a RESTful fullUrl resolves
    /// only on that server, as in the Bundle view and resolve().
    #[test]
    fn a_relative_reference_does_not_reach_another_server() {
        let doc = |composition_url: &str| issues_for(&format!(
            r#"{{"resourceType": "Bundle", "type": "document", "entry": [
                {{"fullUrl": "https://b.example/fhir/Patient/1", "resource": {{"resourceType": "Patient", "id": "1", "name": [{{}}]}}}},
                {{"fullUrl": "{composition_url}",
                 "resource": {{"resourceType": "Composition", "id": "c", "subject": {{"reference": "Patient/1"}}}}}}
            ]}}"#
        ));
        let dangling = |issues: &[FhirValidationIssue]| issues.iter().any(|i| i.path == "entry[1].resource.subject.reference");
        assert!(dangling(&doc("https://a.example/fhir/Composition/c")), "another server's Patient/1");
        assert!(!dangling(&doc("https://b.example/fhir/Composition/c")), "the same server's");
        assert!(!dangling(&doc("urn:uuid:3f1c0c1e-0000-4000-8000-000000000001")), "no server: type and id");

        // No server, and type and id name different patients on two servers.
        let two = issues_for(
            r#"{"resourceType": "Bundle", "type": "document", "entry": [
                {"fullUrl": "https://a.example/fhir/Patient/1", "resource": {"resourceType": "Patient", "id": "1", "name": [{"family": "A"}]}},
                {"fullUrl": "https://b.example/fhir/Patient/1", "resource": {"resourceType": "Patient", "id": "1", "name": [{"family": "B"}]}},
                {"fullUrl": "urn:uuid:3f1c0c1e-0000-4000-8000-000000000001",
                 "resource": {"resourceType": "Composition", "id": "c", "subject": {"reference": "Patient/1"}}}
            ]}"#,
        );
        let finding = two.iter().find(|i| i.path == "entry[2].resource.subject.reference").expect("reported");
        assert!(finding.message.contains("matches different resources on different servers"), "{}", finding.message);
    }

    #[test]
    fn references_inside_contained_resources_are_checked_too() {
        let issues = issues_for(
            r##"{"resourceType": "Bundle", "type": "message", "entry": [
                {"fullUrl": "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001",
                 "resource": {"resourceType": "DiagnosticReport", "id": "r", "status": "final",
                              "contained": [
                                  {"resourceType": "Organization", "id": "org"},
                                  {"resourceType": "Observation", "id": "obs", "status": "final", "code": {"text": "x"},
                                   "performer": [{"reference": "#org"}],
                                   "subject": {"reference": "#missing"},
                                   "specimen": {"reference": "urn:uuid:aaaaaaaa-0000-4000-8000-00000000dead"}}
                              ]}}
            ]}"##,
        );
        let at = |p: &str| issues.iter().any(|i| i.path == p && i.message.contains("does not resolve"));
        assert!(!at("entry[0].resource.contained[1].performer[0].reference"), "{issues:?}");
        assert!(at("entry[0].resource.contained[1].subject.reference"), "{issues:?}");
        assert!(at("entry[0].resource.contained[1].specimen.reference"), "{issues:?}");
    }

    #[test]
    fn contained_resources_are_validated_too() {
        let issues = issues_for(
            r#"{"resourceType": "Observation", "id": "o", "status": "final", "code": {"text": "x"},
                "contained": [{"resourceType": "Patient", "id": "p", "name": [{}], "gender": "yes"},
                              {"resourceType": "Organization"}]}"#,
        );
        assert!(has(&issues, "contained[0].gender", "error", "Invalid gender"), "{issues:?}");
        assert!(has(&issues, "contained[1].id", "warning", "reference it as #id"), "{issues:?}");
    }
}
