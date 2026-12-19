//! FHIR R4, as far as checking a path goes.
//!
//! The source is the distilled `hl7.fhir.r4.core` index the app embeds
//! (`src-tauri/resources/fhir/`): the same file, read the same way, so a
//! path the importer accepts is one the app's own validator knows. Only the
//! base definitions are used (no profiles), and of each element only its
//! path, cardinality and type codes.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Deserialize)]
struct PackageFile {
    name: String,
    version: String,
    profiles: Vec<ProfileFile>,
}

#[derive(Deserialize)]
struct ProfileFile {
    kind: String,
    #[serde(rename = "type")]
    type_name: String,
    #[serde(default)]
    derivation: String,
    elements: Vec<ElementFile>,
}

#[derive(Deserialize)]
struct ElementFile {
    path: String,
    #[serde(default)]
    min: u32,
    #[serde(default)]
    max: Option<u32>,
    #[serde(default)]
    types: Vec<String>,
    #[serde(default)]
    slice_name: Option<String>,
    #[serde(default)]
    target_profiles: Vec<String>,
    #[serde(default)]
    required_binding: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Element {
    pub path: String,
    pub min: u32,
    /// None: unbounded.
    pub max: Option<u32>,
    pub types: Vec<String>,
    /// The resource types a Reference may point to, from its
    /// `targetProfile`s; empty for any resource.
    pub targets: Vec<String>,
    /// The value set of a `required` binding.
    pub required_binding: Option<String>,
}

impl Element {
    pub fn repeats(&self) -> bool {
        self.max.is_none_or(|m| m > 1)
    }

    fn name(&self) -> &str {
        self.path.rsplit('.').next().unwrap_or(&self.path)
    }
}

#[derive(Debug, Clone)]
pub struct TypeDef {
    /// "resource", "complex-type" or "primitive-type".
    pub kind: String,
    pub elements: Vec<Element>,
}

/// The base R4 definitions by type name.
pub struct R4 {
    pub package: String,
    pub types: HashMap<String, TypeDef>,
}

/// Where a path is, while it is being resolved: a type, and the backbone
/// element within it (the type itself at its root).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct At {
    pub type_name: String,
    pub prefix: String,
}

impl At {
    pub fn root(type_name: &str) -> At {
        At { type_name: type_name.to_string(), prefix: type_name.to_string() }
    }

    /// The name this place is listed under in the element order: the type,
    /// or the backbone element's path.
    pub fn key(&self) -> &str {
        &self.prefix
    }
}

/// One resolved element.
#[derive(Debug, Clone)]
pub struct Child {
    /// The JSON name: `valueString` for `value[x]` as a string.
    pub json: String,
    /// Its type; a backbone element by its path.
    pub ty: String,
    pub repeats: bool,
    /// Where the path continues.
    pub next: At,
    /// For a Reference, the resource types it may point to (empty: any).
    pub targets: Vec<String>,
    /// For one type of a choice element, the element's base name.
    pub choice: Option<String>,
    /// The value set of a `required` binding on the element.
    pub binding: Option<String>,
    /// Liberties taken to find it.
    pub fixes: Vec<&'static str>,
}

const QUANTITY_FAMILY: &[&str] = &["Quantity", "Duration", "Age", "Distance", "Count", "SimpleQuantity", "MoneyQuantity"];

impl R4 {
    pub fn load(path: &Path) -> Result<R4> {
        let file = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
        let mut text = String::new();
        flate2::read::GzDecoder::new(file)
            .read_to_string(&mut text)
            .with_context(|| format!("decompressing {}", path.display()))?;
        R4::from_json(&text)
    }

    pub fn from_json(text: &str) -> Result<R4> {
        let package: PackageFile = serde_json::from_str(text).context("reading the R4 core index")?;
        let mut types = HashMap::new();
        for p in package.profiles {
            // Base definitions only: constraints (profiles such as
            // SimpleQuantity or the vital signs) share a type name with
            // the definition they narrow.
            let base = p.derivation == "specialization"
                && matches!(p.kind.as_str(), "resource" | "complex-type" | "primitive-type");
            if !base {
                continue;
            }
            let elements = p
                .elements
                .into_iter()
                .filter(|e| e.slice_name.is_none())
                .map(|e| Element {
                    targets: target_types(&e.target_profiles),
                    required_binding: e.required_binding,
                    path: e.path,
                    min: e.min,
                    max: e.max,
                    types: e.types,
                })
                .collect();
            types.insert(p.type_name, TypeDef { kind: p.kind, elements });
        }
        Ok(R4 { package: format!("{}#{}", package.name, package.version), types })
    }

    pub fn is_resource(&self, name: &str) -> bool {
        self.types.get(name).is_some_and(|t| t.kind == "resource")
    }

    pub fn is_primitive(&self, name: &str) -> bool {
        self.types.get(name).is_some_and(|t| t.kind == "primitive-type")
    }

    pub fn is_complex(&self, name: &str) -> bool {
        // A backbone element is complex too.
        name.contains('.') || self.types.get(name).is_some_and(|t| t.kind != "primitive-type")
    }

    /// Where a map's paths start: `Patient`, `Identifier`, `uri`, or a
    /// backbone element such as `MessageHeader.destination`.
    pub fn host(&self, name: &str) -> Option<At> {
        let type_name = name.split('.').next()?;
        let def = self.types.get(type_name)?;
        if name.contains('.') {
            def.elements.iter().find(|e| e.path == name)?;
        }
        Some(At { type_name: type_name.to_string(), prefix: name.to_string() })
    }

    /// The canonical spelling of a type name written in any case: `DateTime`
    /// → `dateTime`.
    pub fn type_named(&self, name: &str) -> Option<&str> {
        if let Some((k, _)) = self.types.get_key_value(name) {
            return Some(k);
        }
        self.types.keys().find(|k| k.eq_ignore_ascii_case(name)).map(String::as_str)
    }

    fn element<'a>(&'a self, at: &At, path: &str) -> Option<&'a Element> {
        self.types.get(&at.type_name)?.elements.iter().find(|e| e.path == path)
    }

    /// The child `name` of `at`.
    pub fn child(&self, at: &At, name: &str) -> Result<Child, String> {
        let def = self.types.get(&at.type_name).ok_or_else(|| format!("unknown type {}", at.type_name))?;
        let mut fixes = Vec::new();
        let direct = format!("{}.{}", at.prefix, name);
        let found = def.elements.iter().find(|e| e.path == direct).map(|e| (e, name.to_string(), None));
        let found = found.or_else(|| {
            // A choice element: `valueString` is `value[x]` as a string.
            // Its JSON name is the base and the type with a capital
            // (`valuedateTime` is written `valueDateTime`).
            def.elements.iter().find_map(|e| {
                let base = e.path.strip_prefix(&at.prefix)?.strip_prefix('.')?.strip_suffix("[x]")?;
                if base.contains('.') {
                    return None;
                }
                let suffix = name.strip_prefix(base)?;
                if suffix.is_empty() {
                    return None;
                }
                let ty = e.types.iter().find(|t| t.eq_ignore_ascii_case(suffix))?;
                let mut chars = ty.chars();
                let json = format!("{base}{}{}", chars.next()?.to_ascii_uppercase(), chars.as_str());
                Some((e, json, Some(ty.clone())))
            })
        });
        let found = match found {
            Some(f) => f,
            None => {
                // `PractitionerRole.Practitioner`: right name, wrong case.
                let e = def
                    .elements
                    .iter()
                    .find(|e| {
                        e.path.len() == direct.len()
                            && e.path.starts_with(&at.prefix)
                            && e.path.eq_ignore_ascii_case(&direct)
                    })
                    .ok_or_else(|| format!("{} has no element {name:?}", at.prefix))?;
                fixes.push("element name case");
                (e, e.name().to_string(), None)
            }
        };
        let (element, json, choice) = found;
        if json != name && choice.is_some() {
            fixes.push("choice type case");
        }
        if element.path.ends_with("[x]") && choice.is_none() {
            return Err(format!("{} is a choice: name its type ({}[Type])", element.path, json));
        }
        let repeats = element.repeats();
        let ty = match choice {
            Some(t) => t,
            None => match element.types.as_slice() {
                [] => {
                    // A contentReference (`Observation.component.referenceRange`
                    // is `#Observation.referenceRange`). The distilled core
                    // drops the reference; R4 only ever points at an element
                    // of the same name higher in the same resource.
                    let leaf = element.name();
                    let target = def
                        .elements
                        .iter()
                        .filter(|e| e.path != element.path && e.name() == leaf && !e.types.is_empty())
                        .min_by_key(|e| e.path.len())
                        .ok_or_else(|| format!("{}: unresolved content reference", element.path))?;
                    return Ok(Child {
                        json,
                        ty: target.path.clone(),
                        repeats,
                        next: At { type_name: at.type_name.clone(), prefix: target.path.clone() },
                        targets: Vec::new(),
                        choice: None,
                        binding: None,
                        fixes,
                    });
                }
                [one] => one.clone(),
                many => return Err(format!("{} has several types: {}", element.path, many.join(", "))),
            },
        };
        // The distilled core keeps the FHIRPath type of the few elements R4
        // types that way; Extension.url is a uri (its fhir-type extension,
        // which the distillation drops).
        let ty = if element.path == "Extension.url" { "uri".to_string() } else { system_type(&ty) };
        if (ty == "BackboneElement" || ty == "Element") && self.has_children(at, &element.path) {
            return Ok(Child {
                json,
                ty: element.path.clone(),
                repeats,
                next: At { type_name: at.type_name.clone(), prefix: element.path.clone() },
                targets: Vec::new(),
                choice: None,
                binding: None,
                fixes,
            });
        }
        if !self.types.contains_key(&ty) {
            return Err(format!("{}: type {ty} is not defined", element.path));
        }
        let targets = if ty == "Reference" { element.targets.clone() } else { Vec::new() };
        let binding = element.required_binding.clone();
        let choice = element.path.ends_with("[x]").then(|| element.name().trim_end_matches("[x]").to_string());
        Ok(Child { json, next: At::root(&ty), ty, repeats, targets, choice, binding, fixes })
    }

    /// The value set of a `required` binding on the last element of a
    /// compiled path, read from `host`.
    pub fn binding_of(&self, host: &str, path: &crate::model::Path) -> Option<String> {
        let mut at = self.host(host)?;
        let mut binding = None;
        for step in &path.steps {
            let child = self.child(&at, &step.e).ok()?;
            binding = child.binding.clone();
            at = match &step.reference {
                Some(target) => At::root(&target.t),
                None => child.next,
            };
        }
        binding
    }

    fn has_children(&self, at: &At, path: &str) -> bool {
        let prefix = format!("{path}.");
        self.types
            .get(&at.type_name)
            .is_some_and(|d| d.elements.iter().any(|e| e.path.starts_with(&prefix)))
    }

    /// Element names of a type or backbone element, in R4 order.
    pub fn order(&self, key: &str) -> Option<Vec<String>> {
        let at = self.host(key)?;
        let def = self.types.get(&at.type_name)?;
        let depth = at.prefix.matches('.').count() + 1;
        let prefix = format!("{}.", at.prefix);
        Some(
            def.elements
                .iter()
                .filter(|e| e.path.starts_with(&prefix) && e.path.matches('.').count() == depth)
                .map(|e| e.name().to_string())
                .collect(),
        )
    }

    /// The elements a type or backbone element requires (min 1) at its
    /// own level.
    pub fn required(&self, key: &str) -> Vec<String> {
        let Some(at) = self.host(key) else { return Vec::new() };
        let Some(def) = self.types.get(&at.type_name) else { return Vec::new() };
        let prefix = format!("{}.", at.prefix);
        def.elements
            .iter()
            .filter(|e| e.min > 0 && e.path.starts_with(&prefix) && !e.path[prefix.len()..].contains('.'))
            .map(|e| e.name().to_string())
            .collect()
    }

    /// Whether a value mapped for `from` (a data type map's host) may be
    /// written where R4 expects `to`.
    pub fn compatible(&self, from: &str, to: &str) -> bool {
        if from.eq_ignore_ascii_case(to) {
            return true;
        }
        if self.is_primitive(from) && self.is_primitive(to) {
            // Primitives convert into one another by their lexical form
            // (a v2 ID into a code, a DTM into a date).
            return true;
        }
        QUANTITY_FAMILY.contains(&from) && QUANTITY_FAMILY.contains(&to)
    }

    pub fn element_count(&self) -> usize {
        self.types.values().map(|t| t.elements.len()).sum()
    }

    /// For the report: how many base types of each kind.
    pub fn kinds(&self) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        for t in self.types.values() {
            *out.entry(t.kind.clone()).or_insert(0) += 1;
        }
        out
    }

    pub fn exists(&self, at: &At, path: &str) -> bool {
        self.element(at, path).is_some()
    }
}

/// The resource types `targetProfile` canonicals name: the base
/// definitions' URLs end in the type (`…/StructureDefinition/Practitioner`).
/// `Resource` allows any, and so stands for no constraint.
fn target_types(profiles: &[String]) -> Vec<String> {
    let types: Vec<String> = profiles.iter().map(|p| p.rsplit('/').next().unwrap_or(p).to_string()).collect();
    if types.iter().any(|t| t == "Resource") {
        Vec::new()
    } else {
        types
    }
}

/// `System.String` (the FHIRPath type of an `id` or a primitive's value)
/// as the FHIR primitive it stands for.
fn system_type(ty: &str) -> String {
    match ty.strip_prefix("System.") {
        Some("String") => "string".into(),
        Some("Boolean") => "boolean".into(),
        Some("Integer") => "integer".into(),
        Some("Decimal") => "decimal".into(),
        Some("Date") => "date".into(),
        Some("DateTime") => "dateTime".into(),
        Some("Time") => "time".into(),
        Some(other) => other.to_ascii_lowercase(),
        None => ty.to_string(),
    }
}
