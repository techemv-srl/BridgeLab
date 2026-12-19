//! Simplified StructureDefinition model.
//!
//! A FHIR StructureDefinition carries far more than a validator needs: the
//! differential, mappings, publisher metadata, narrative. Installing a
//! package distils each definition into the shape below and stores that,
//! so loading a package at startup reads a few megabytes of the parts that
//! matter rather than tens of megabytes of the parts that do not.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One StructureDefinition, reduced to what validation uses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// Canonical URL — how `meta.profile` and `type.profile` refer to it.
    pub url: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// "resource", "complex-type", "primitive-type" or "logical".
    pub kind: String,
    /// The resource or data type this constrains, e.g. "Patient".
    #[serde(rename = "type")]
    pub type_name: String,
    /// Canonical URL of the definition this one derives from.
    #[serde(default)]
    pub base: Option<String>,
    /// "specialization" for a base definition, "constraint" for a profile.
    #[serde(default)]
    pub derivation: String,
    /// The FHIR release the definition targets: its own `fhirVersion`, or
    /// its package's. Not its business `version`, which an IG sets freely.
    #[serde(default)]
    pub fhir_version: String,
    #[serde(deserialize_with = "counted::list")]
    pub elements: Vec<ProfileElement>,
}

impl Profile {
    /// True for a profile that constrains another rather than defining a
    /// resource outright — a US Core Patient, say.
    pub fn is_constraint(&self) -> bool {
        self.derivation == "constraint"
    }

    /// Elements whose path is a direct child of `parent`.
    pub fn children_of(&self, parent: &str) -> Vec<&ProfileElement> {
        let depth = parent.matches('.').count() + 1;
        self.elements
            .iter()
            .filter(|e| {
                e.path.starts_with(parent)
                    && e.path.len() > parent.len()
                    && e.path.as_bytes()[parent.len()] == b'.'
                    && e.path.matches('.').count() == depth
            })
            .collect()
    }
}

/// One element definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileElement {
    /// Dotted path, e.g. `Patient.name.given`. Choice elements keep their
    /// `[x]` suffix.
    pub path: String,
    #[serde(default)]
    pub min: u32,
    /// `None` means unbounded (`*`).
    #[serde(default)]
    pub max: Option<u32>,
    /// Allowed type codes. A choice element lists several.
    #[serde(default, deserialize_with = "counted::list")]
    pub types: Vec<String>,
    /// Value the element is fixed to.
    #[serde(default, deserialize_with = "counted::value")]
    pub fixed: Option<Value>,
    /// Pattern the element must match (a subset of its content).
    #[serde(default, deserialize_with = "counted::value")]
    pub pattern: Option<Value>,
    /// Short description, used in messages.
    #[serde(default)]
    pub short: String,
    /// True when the element is a slice of another (`Patient.identifier:mrn`).
    #[serde(default)]
    pub slice_name: Option<String>,
    /// The maximum the element has in the definition it comes from
    /// (`base.max`: `*`, `1`…). Whether it repeats there decides how JSON
    /// writes it, as an array or a single value, whatever a profile narrows
    /// it to. `None` when the definition does not say, and in packages
    /// installed before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_max: Option<String>,
    /// The resources a Reference may point to: the `targetProfile`
    /// canonicals of its `Reference` type
    /// (`http://hl7.org/fhir/StructureDefinition/Practitioner`). Empty when
    /// the definition sets none (any resource), and in packages installed
    /// before it was kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "counted::list")]
    pub target_profiles: Vec<String>,
    /// The value set a `required` binding holds the element to
    /// (`http://hl7.org/fhir/ValueSet/quantity-comparator|4.0.1`). None
    /// for weaker bindings, no binding, and packages installed before it
    /// was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_binding: Option<String>,
}

impl ProfileElement {
    /// The element name as it appears in the JSON encoding, without the
    /// `[x]` suffix.
    pub fn base_name(&self) -> &str {
        let name = self.path.rsplit('.').next().unwrap_or(&self.path);
        name.strip_suffix("[x]").unwrap_or(name)
    }

    pub fn is_choice(&self) -> bool {
        self.path.ends_with("[x]")
    }

    /// The JSON key a choice element takes for `type_code`, e.g.
    /// `valueQuantity` for `value[x]` and `Quantity`.
    pub fn choice_key(&self, type_code: &str) -> String {
        let mut chars = type_code.chars();
        let head = chars.next().map(|c| c.to_ascii_uppercase());
        match head {
            Some(h) => format!("{}{}{}", self.base_name(), h, chars.as_str()),
            None => self.base_name().to_string(),
        }
    }

    /// Whether FHIR's JSON writes this element as an array: when its
    /// maximum in the base definition is above one. A profile can narrow
    /// `Patient.name` to `1..1`, and the name is still `[{…}]`. `None` when
    /// the definition kept no base and its own maximum is one: a narrowed
    /// maximum and a single-valued element look the same then.
    pub fn repeats_in_base(&self) -> Option<bool> {
        if let Some(base) = &self.base_max {
            return Some(base != "0" && base != "1");
        }
        // A profile can lower a maximum but never raise it.
        match self.max {
            None => Some(true),
            Some(max) if max > 1 => Some(true),
            _ => None,
        }
    }

    pub fn cardinality(&self) -> String {
        match self.max {
            Some(max) => format!("{}..{}", self.min, max),
            None => format!("{}..*", self.min),
        }
    }
}

/// Everything loaded from one installed package.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfilePackage {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub fhir_version: String,
    #[serde(deserialize_with = "counted::definitions")]
    pub profiles: Vec<Profile>,
}

/// Why a distilled package was not read.
#[derive(Debug)]
pub enum NotRead {
    /// It holds more definitions than it may; it was read no further than
    /// the first one past the limit.
    TooManyDefinitions,
    /// It holds more items than it may ([`Profile::item_count`]); it was
    /// read no further than the first item past the limit.
    TooManyItems,
    /// It is not a distilled package's JSON.
    Json(serde_json::Error),
}

impl ProfilePackage {
    /// The distilled package `json` holds, read only while it holds at
    /// most `max_definitions` definitions and `max_items` items
    /// ([`Profile::item_count`]). Each costs memory however little it
    /// takes on disk (32 MB of one-letter type codes, built whole, took
    /// 500 MB; 32 MB of definitions without elements, 600 MB once
    /// indexed), so they are counted as they are read, and reading stops at
    /// the first one past a limit: a file refused for it never takes more
    /// memory than one within it.
    pub fn from_json_within(json: &[u8], max_definitions: usize, max_items: usize) -> Result<ProfilePackage, NotRead> {
        let (read, over) = counted::within(max_definitions, max_items, || serde_json::from_slice(json));
        match (read, over) {
            (Ok(package), _) => Ok(package),
            (Err(_), Some(counted::Over::Definitions)) => Err(NotRead::TooManyDefinitions),
            (Err(_), Some(counted::Over::Items)) => Err(NotRead::TooManyItems),
            (Err(e), None) => Err(NotRead::Json(e)),
        }
    }

    /// Cut the texts only ever shown, the short descriptions and the
    /// title, to [`MAX_TEXT_BYTES`], as installing a package does: a
    /// package installed before that limit, or written by hand, loads with
    /// them cut rather than not at all.
    pub fn cut_shown_texts(&mut self) {
        cut_in_place(&mut self.title);
        for element in self.profiles.iter_mut().flat_map(|p| p.elements.iter_mut()) {
            cut_in_place(&mut element.short);
        }
    }
}

/// Profiles from every installed package, indexed for lookup.
#[derive(Debug, Default)]
pub struct ProfileIndex {
    /// Every installed version of a canonical, newest first, so an
    /// unversioned reference gets the newest and a pinned one (`url|1.2.0`)
    /// can be answered exactly.
    by_url: BTreeMap<String, Vec<Profile>>,
    /// Base (non-constraint) definition per type name, e.g. "Patient".
    base_by_type: BTreeMap<String, String>,
    packages: Vec<PackageSummary>,
}

/// What a canonical reference resolved to.
#[derive(Debug)]
pub enum Lookup<'a> {
    Found(&'a Profile),
    /// The canonical is installed, just not at the version it was pinned to.
    WrongVersion { installed: Vec<String> },
    Missing,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackageSummary {
    pub name: String,
    pub version: String,
    pub title: String,
    pub fhir_version: String,
    pub profile_count: usize,
    /// Shipped inside the binary rather than installed by the user: always
    /// present, never removable.
    pub builtin: bool,
}

impl ProfileIndex {
    /// A package the user installed.
    pub fn add_package(&mut self, package: ProfilePackage) {
        self.add(package, false);
    }

    /// The package the binary carries. Added first, so a user-installed
    /// copy of the same version replaces its definitions and a newer one
    /// outranks them — the built-in copy is a floor, not a ceiling.
    pub fn add_builtin(&mut self, package: ProfilePackage) {
        self.add(package, true);
    }

    fn add(&mut self, package: ProfilePackage, builtin: bool) {
        let ProfilePackage {
            name,
            version,
            title,
            fhir_version,
            profiles,
        } = package;
        let profile_count = profiles.len();

        // The package's definitions by canonical, in the order they come.
        let mut added: BTreeMap<String, Vec<Profile>> = BTreeMap::new();
        for mut profile in profiles {
            if profile.fhir_version.is_empty() {
                profile.fhir_version = fhir_version.clone();
            }
            // The base definition of a type is the one that specialises it;
            // constraints on top are found through meta.profile instead.
            if !profile.is_constraint() && !profile.type_name.is_empty() {
                self.base_by_type
                    .entry(profile.type_name.clone())
                    .or_insert_with(|| profile.url.clone());
            }
            added.entry(profile.url.clone()).or_default().push(profile);
        }
        // Each canonical's versions are ordered once per package, each
        // version parsed once: ordering them again after each definition,
        // parsing both versions at every comparison, took a minute to load
        // a package of 20 000 versions of one canonical.
        for (url, profiles) in added {
            let versions = self.by_url.entry(url).or_default();
            if versions.is_empty() {
                *versions = profiles;
            } else {
                versions.extend(profiles);
            }
            if versions.len() < 2 {
                continue;
            }
            // The same version shipped twice, by two packages or by one, is
            // one definition: the later copy replaces the earlier rather
            // than sitting beside it.
            versions.reverse();
            let mut seen = HashSet::new();
            versions.retain(|p| seen.insert(p.version.clone()));
            versions.reverse();
            // Newest first; versions that rank the same keep the order they
            // came in.
            versions.sort_by_cached_key(|p| std::cmp::Reverse(VersionKey::parse(&p.version)));
        }
        self.packages.push(PackageSummary {
            name,
            version,
            title,
            fhir_version,
            profile_count,
            builtin,
        });
    }

    /// Resolve a canonical reference, honouring a `|version` pin.
    ///
    /// An unversioned reference gets the newest installed version. A pinned
    /// one gets exactly that version or [`Lookup::WrongVersion`] — never a
    /// silent substitute, which would answer a different question than the
    /// one the resource asked.
    pub fn lookup(&self, canonical: &str) -> Lookup<'_> {
        let (url, pinned) = match canonical.split_once('|') {
            Some((url, version)) => (url, Some(version)),
            None => (canonical, None),
        };
        let Some(versions) = self.by_url.get(url) else {
            return Lookup::Missing;
        };
        match pinned {
            None => self.preferred(versions).map(Lookup::Found).unwrap_or(Lookup::Missing),
            Some(wanted) => versions
                .iter()
                .find(|p| p.version == wanted)
                .map(Lookup::Found)
                .unwrap_or_else(|| Lookup::WrongVersion {
                    installed: versions.iter().map(|p| p.version.clone()).collect(),
                }),
        }
    }

    /// [`lookup`](Self::lookup) as an `Option`, for callers that only need
    /// the profile when it resolves exactly.
    pub fn get(&self, canonical: &str) -> Option<&Profile> {
        match self.lookup(canonical) {
            Lookup::Found(profile) => Some(profile),
            _ => None,
        }
    }

    /// The base definition for a resource or data type name — the newest
    /// installed version of it.
    pub fn base_for_type(&self, type_name: &str) -> Option<&Profile> {
        self.base_by_type
            .get(type_name)
            .and_then(|url| self.by_url.get(url))
            .and_then(|versions| self.preferred(versions))
    }

    /// The base definition of `type_name` in FHIR release `fhir_version`
    /// (by its major number: R4 and R4B are both 4), when one is installed;
    /// any installed one when `fhir_version` is empty. A definition whose
    /// release is unknown is not ruled out.
    pub fn base_for_type_in(&self, type_name: &str, fhir_version: &str) -> Option<&Profile> {
        let url = self.base_by_type.get(type_name)?;
        self.get_in_release(url, fhir_version)
    }

    /// The definition at `canonical` in FHIR release `fhir_version`, as
    /// [`ProfileIndex::base_for_type_in`] picks it.
    pub fn get_in_release(&self, canonical: &str, fhir_version: &str) -> Option<&Profile> {
        let major = |v: &str| v.split('.').next().and_then(|m| m.parse::<u32>().ok());
        let Some(wanted) = major(fhir_version) else { return self.get(canonical) };
        let versions = self.by_url.get(canonical.split('|').next().unwrap_or(canonical))?;
        versions.iter().find(|p| major(&p.fhir_version) == Some(wanted) || p.fhir_version.is_empty())
    }

    /// The version an unpinned reference gets: the newest one targeting the
    /// FHIR release the built-in core belongs to (R4 and R4B are both 4.x), so
    /// installing an R5 package does not swap the definitions R4 resources
    /// are checked against; the newest of all when none is of that release.
    fn preferred<'a>(&self, versions: &'a [Profile]) -> Option<&'a Profile> {
        let major = |v: &str| v.split('.').next().and_then(|m| m.parse::<u32>().ok());
        let release = self.packages.iter().find(|p| p.builtin).and_then(|p| major(&p.fhir_version));
        // A definition whose release is unknown is not ruled out.
        release
            .and_then(|r| versions.iter().find(|p| matches!(major(&p.fhir_version), Some(m) if m == r) || p.fhir_version.is_empty()))
            .or_else(|| versions.first())
    }

    pub fn packages(&self) -> &[PackageSummary] {
        &self.packages
    }

    pub fn is_empty(&self) -> bool {
        self.by_url.is_empty()
    }

    /// Installed profiles, counting each version of a canonical.
    pub fn profile_count(&self) -> usize {
        self.by_url.values().map(Vec::len).sum()
    }
}

/// A version string as it is ordered, newest last: numeric segments compare
/// as numbers ("4.10.0" after "4.9.0"), other segments as text, and a
/// release ranks above its own pre-release ("4.0.1" after "4.0.1-snapshot").
/// A numeric segment ranks above a text one in the same place, as a number
/// past the end does ("4.0.1" after "4.0"): any other choice made the order
/// circular ("4.0.1-1" before "4.0.1-snapshot" before "4.0.1" before
/// "4.0.1-1"), and sorting a hundred or so such versions of one canonical
/// could panic, at every start.
#[derive(Debug, PartialEq, Eq)]
struct VersionKey(Vec<Segment>);

/// One segment of a version, between dots and dashes. Text ranks below
/// numbers (the order of the variants).
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Segment {
    Text(String),
    Number(u64),
}

impl VersionKey {
    fn parse(version: &str) -> VersionKey {
        VersionKey(
            version
                .split(['.', '-'])
                .map(|seg| seg.parse().map_or_else(|_| Segment::Text(seg.to_string()), Segment::Number))
                .collect(),
        )
    }
}

impl Ord for VersionKey {
    fn cmp(&self, other: &Self) -> Ordering {
        for i in 0..self.0.len().max(other.0.len()) {
            match (self.0.get(i), other.0.get(i)) {
                (Some(a), Some(b)) => match a.cmp(b) {
                    Ordering::Equal => continue,
                    ord => return ord,
                },
                // "4.0.1" vs "4.0.1-snapshot": the extra segment is a
                // pre-release tag, so the shorter one is newer. "4.0" vs
                // "4.0.1": the extra segment is numeric, so the longer is.
                // The end ranks between text and numbers, as a segment.
                (None, Some(extra)) => {
                    return if matches!(extra, Segment::Number(_)) { Ordering::Less } else { Ordering::Greater };
                }
                (Some(extra), None) => {
                    return if matches!(extra, Segment::Number(_)) { Ordering::Greater } else { Ordering::Less };
                }
                (None, None) => break,
            }
        }
        Ordering::Equal
    }
}

impl PartialOrd for VersionKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Order two version strings, newest last, as [`VersionKey`] does.
#[cfg(test)]
fn compare_versions(a: &str, b: &str) -> Ordering {
    VersionKey::parse(a).cmp(&VersionKey::parse(b))
}

/// Longest text kept from a definition: a canonical URL, a name, an
/// element path, a type code, a short description. Each one stays in
/// memory for as long as its package is installed, and a URL twice more in
/// the lookup tables. In the published packages (the R4, R4B and R5 cores,
/// the extensions packs, the cross-version extensions, US Core, IPS and
/// others) none is over 1 KB: identifiers stay under 120 bytes, and the
/// longest short description has 972.
pub const MAX_TEXT_BYTES: usize = 4 * 1024;

/// An identifier in a StructureDefinition longer than [`MAX_TEXT_BYTES`].
/// The package that holds it is refused: no real definition has one, and an
/// identifier cut short would name something else. A short description,
/// only ever shown in messages, is cut instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTooLong {
    /// Where it is, as FHIR names it: `url`, `element.path`…
    pub field: &'static str,
    /// Its length in bytes.
    pub bytes: usize,
}

/// Distil a StructureDefinition into a [`Profile`].
///
/// `Ok(None)` for definitions without a snapshot: the differential alone
/// cannot be validated against without computing the snapshot, which needs
/// the whole ancestry and is what the package publisher already did. `Err`
/// for one holding an identifier (URL, name, path, code…) over
/// [`MAX_TEXT_BYTES`], found before any of it is copied.
pub fn from_structure_definition(sd: &Value) -> Result<Option<Profile>, TextTooLong> {
    let (Some(url), Some(snapshot)) = (
        sd.get("url").and_then(|v| v.as_str()),
        sd.get("snapshot").and_then(|s| s.get("element")).and_then(|e| e.as_array()),
    ) else {
        return Ok(None);
    };
    let url = kept(url, "url")?;

    let mut elements = Vec::new();
    for e in snapshot {
        if let Some(element) = element_from_json(e)? {
            elements.push(element);
        }
    }
    if elements.is_empty() {
        return Ok(None);
    }

    Ok(Some(Profile {
        url,
        name: text_at(sd, "name", "name")?,
        version: text_at(sd, "version", "version")?,
        kind: text_at(sd, "kind", "kind")?,
        type_name: text_at(sd, "type", "type")?,
        base: optional_text_at(sd, "baseDefinition", "baseDefinition")?,
        derivation: text_at(sd, "derivation", "derivation")?,
        fhir_version: text_at(sd, "fhirVersion", "fhirVersion")?,
        elements,
    }))
}

fn element_from_json(e: &Value) -> Result<Option<ProfileElement>, TextTooLong> {
    let Some(path) = e.get("path").and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    let path = kept(path, "element.path")?;

    let max = match e.get("max").and_then(|v| v.as_str()) {
        Some("*") => None,
        Some(text) => text.parse::<u32>().ok(),
        None => None,
    };

    let mut types = Vec::new();
    for t in e.get("type").and_then(|v| v.as_array()).into_iter().flatten() {
        if let Some(code) = t.get("code").and_then(|c| c.as_str()) {
            // FHIRPath system types appear as full URLs on primitive
            // `value` elements; the short name is what we compare.
            types.push(kept(code.rsplit('/').next().unwrap_or(code), "element.type.code")?);
        }
    }

    Ok(Some(ProfileElement {
        path,
        min: e.get("min").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        max,
        types,
        fixed: prefixed_value(e, "fixed"),
        pattern: prefixed_value(e, "pattern"),
        short: e
            .get("short")
            .and_then(|v| v.as_str())
            .map(cut_to_limit)
            .unwrap_or_default(),
        slice_name: optional_text_at(e, "sliceName", "element.sliceName")?,
        base_max: e
            .get("base")
            .and_then(|b| b.get("max"))
            .and_then(|v| v.as_str())
            .map(|v| kept(v, "element.base.max"))
            .transpose()?,
        target_profiles: reference_targets(e)?,
        required_binding: e
            .get("binding")
            .filter(|b| b.get("strength").and_then(|s| s.as_str()) == Some("required"))
            .and_then(|b| b.get("valueSet"))
            .and_then(|v| v.as_str())
            .map(|v| kept(v, "element.binding.valueSet"))
            .transpose()?,
    }))
}

/// The `targetProfile`s of an element's Reference type.
fn reference_targets(e: &Value) -> Result<Vec<String>, TextTooLong> {
    let Some(types) = e.get("type").and_then(|v| v.as_array()) else { return Ok(Vec::new()) };
    types
        .iter()
        .filter(|t| t.get("code").and_then(|c| c.as_str()) == Some("Reference"))
        .filter_map(|t| t.get("targetProfile").and_then(|p| p.as_array()))
        .flatten()
        .filter_map(|p| p.as_str())
        .map(|p| kept(p, "element.type.targetProfile"))
        .collect()
}

/// `fixed[x]` / `pattern[x]` carry the type in the key name.
fn prefixed_value(e: &Value, prefix: &str) -> Option<Value> {
    e.as_object()?.iter().find_map(|(k, v)| {
        (k.len() > prefix.len()
            && k.starts_with(prefix)
            && k[prefix.len()..].starts_with(|c: char| c.is_ascii_uppercase()))
        .then(|| v.clone())
    })
}

/// `text` copied, when it is no longer than [`MAX_TEXT_BYTES`].
pub(super) fn kept(text: &str, field: &'static str) -> Result<String, TextTooLong> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(TextTooLong { field, bytes: text.len() });
    }
    Ok(text.to_string())
}

/// The text at `key`, empty when there is none; `field` names it in the
/// error.
fn text_at(v: &Value, key: &str, field: &'static str) -> Result<String, TextTooLong> {
    Ok(optional_text_at(v, key, field)?.unwrap_or_default())
}

fn optional_text_at(v: &Value, key: &str, field: &'static str) -> Result<Option<String>, TextTooLong> {
    v.get(key).and_then(|x| x.as_str()).map(|text| kept(text, field)).transpose()
}

/// `text` whole when it fits in [`MAX_TEXT_BYTES`], else its start, cut at
/// a character boundary and ended with "…" within that many bytes.
pub fn cut_to_limit(text: &str) -> String {
    if text.len() <= MAX_TEXT_BYTES {
        return text.to_string();
    }
    let mut end = MAX_TEXT_BYTES - '…'.len_utf8();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// [`cut_to_limit`] on `text` itself, copying nothing when it fits.
fn cut_in_place(text: &mut String) {
    if text.len() > MAX_TEXT_BYTES {
        *text = cut_to_limit(text);
    }
}

impl Profile {
    /// The first identifier this definition keeps over [`MAX_TEXT_BYTES`]
    /// (a short description is cut instead, see
    /// [`ProfilePackage::cut_shown_texts`]): none for one distilled here,
    /// perhaps one in a distilled package written by an earlier version or
    /// by hand.
    pub fn text_over_limit(&self) -> Option<TextTooLong> {
        let over = |field: &'static str, text: &str| {
            (text.len() > MAX_TEXT_BYTES).then_some(TextTooLong { field, bytes: text.len() })
        };
        let header = [
            ("url", self.url.as_str()),
            ("name", &self.name),
            ("version", &self.version),
            ("kind", &self.kind),
            ("type", &self.type_name),
            ("baseDefinition", self.base.as_deref().unwrap_or_default()),
            ("derivation", &self.derivation),
            ("fhirVersion", &self.fhir_version),
        ];
        header.into_iter().find_map(|(field, text)| over(field, text)).or_else(|| {
            self.elements.iter().find_map(|e| {
                over("element.path", &e.path)
                    .or_else(|| over("element.sliceName", e.slice_name.as_deref().unwrap_or_default()))
                    .or_else(|| over("element.base.max", e.base_max.as_deref().unwrap_or_default()))
                    .or_else(|| over("element.binding.valueSet", e.required_binding.as_deref().unwrap_or_default()))
                    .or_else(|| e.types.iter().find_map(|t| over("element.type.code", t)))
                    .or_else(|| e.target_profiles.iter().find_map(|t| over("element.type.targetProfile", t)))
            })
        })
    }

    /// How many things this definition holds: its elements, their types
    /// and reference targets, and every part of their fixed values and
    /// patterns. Each costs memory beyond its text, so the count is kept
    /// within a limit as well as the size.
    pub fn item_count(&self) -> usize {
        self.elements
            .iter()
            .map(|e| {
                1 + e.types.len()
                    + e.target_profiles.len()
                    + [&e.fixed, &e.pattern].into_iter().flatten().map(value_count).sum::<usize>()
            })
            .sum()
    }
}

/// The values in a JSON tree: itself, and every item and member below it.
fn value_count(v: &Value) -> usize {
    1 + match v {
        Value::Array(items) => items.iter().map(value_count).sum(),
        Value::Object(members) => members.values().map(value_count).sum(),
        _ => 0,
    }
}

/// Reading the definitions of a distilled package and its items
/// ([`Profile::item_count`]: elements, their types and reference targets,
/// the parts of fixed values and patterns) against limits, each one as it
/// is read; see [`ProfilePackage::from_json_within`]. Outside it they are
/// read as usual.
mod counted {
    use std::cell::Cell;
    use std::fmt;
    use std::marker::PhantomData;
    use std::thread::LocalKey;

    use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
    use serde_json::{Map, Number, Value};

    /// The limit a package being read went past.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Over {
        Definitions,
        Items,
    }

    type Left = LocalKey<Cell<Option<usize>>>;

    thread_local! {
        /// Definitions and items the package being read may still hold;
        /// `None` while none is read against limits (the built-in core,
        /// say).
        static DEFINITIONS_LEFT: Cell<Option<usize>> = const { Cell::new(None) };
        static ITEMS_LEFT: Cell<Option<usize>> = const { Cell::new(None) };
        /// The limit one went past, if any.
        static OVER: Cell<Option<Over>> = const { Cell::new(None) };
    }

    /// `read` with at most `max_definitions` definitions and `max_items`
    /// items read, and the limit it stopped at, if any.
    pub(super) fn within<T>(max_definitions: usize, max_items: usize, read: impl FnOnce() -> T) -> (T, Option<Over>) {
        /// Puts back what was there before, however `read` ends.
        struct Restore(Option<usize>, Option<usize>, Option<Over>);
        impl Drop for Restore {
            fn drop(&mut self) {
                DEFINITIONS_LEFT.set(self.0);
                ITEMS_LEFT.set(self.1);
                OVER.set(self.2);
            }
        }
        let _restore = Restore(
            DEFINITIONS_LEFT.replace(Some(max_definitions)),
            ITEMS_LEFT.replace(Some(max_items)),
            OVER.replace(None),
        );
        let result = read();
        (result, OVER.get())
    }

    /// Count one thing read against `left`: an error once there is none
    /// left, naming the limit `over`.
    fn spend_from<E: de::Error>(left: &'static Left, over: Over) -> Result<(), E> {
        match left.get() {
            None => Ok(()),
            Some(0) => {
                OVER.set(Some(over));
                Err(E::custom(match over {
                    Over::Definitions => "more definitions than a distilled package may hold",
                    Over::Items => "more items than a distilled package may hold",
                }))
            }
            Some(n) => {
                left.set(Some(n - 1));
                Ok(())
            }
        }
    }

    /// Count one item read.
    fn spend<E: de::Error>() -> Result<(), E> {
        spend_from(&ITEMS_LEFT, Over::Items)
    }

    /// A list whose entries each count against `left`.
    fn counted_list<'de, D, T>(deserializer: D, left: &'static Left, over: Over) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        struct List<T>(&'static Left, Over, PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for List<T> {
            type Value = Vec<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a list")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<T>, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = seq.next_element()? {
                    spend_from(self.0, self.1)?;
                    entries.push(entry);
                }
                Ok(entries)
            }
        }
        deserializer.deserialize_seq(List(left, over, PhantomData))
    }

    /// A package's definitions, each one counting as a definition.
    pub(super) fn definitions<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        counted_list(deserializer, &DEFINITIONS_LEFT, Over::Definitions)
    }

    /// A list (elements, type codes, reference targets), each of its
    /// entries one item.
    pub(super) fn list<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        counted_list(deserializer, &ITEMS_LEFT, Over::Items)
    }

    /// A fixed value or pattern, each of its values one item, as
    /// [`super::value_count`] counts them; `null` is none, as for any
    /// `Option`.
    pub(super) fn value<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
        Ok(Option::<Counted>::deserialize(deserializer)?.map(|counted| counted.0))
    }

    /// A JSON value read as [`Value`] reads it, counting its values.
    struct Counted(Value);

    impl<'de> Deserialize<'de> for Counted {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Counted, D::Error> {
            deserializer.deserialize_any(CountedVisitor).map(Counted)
        }
    }

    struct CountedVisitor;

    impl<'de> Visitor<'de> for CountedVisitor {
        type Value = Value;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a JSON value")
        }

        fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
            spend()?;
            Ok(Value::Bool(v))
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
            spend()?;
            Ok(Value::from(v))
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
            spend()?;
            Ok(Value::from(v))
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
            spend()?;
            Ok(Number::from_f64(v).map_or(Value::Null, Value::Number))
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
            spend()?;
            Ok(Value::String(v.to_owned()))
        }

        fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> {
            spend()?;
            Ok(Value::String(v))
        }

        fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
            spend()?;
            Ok(Value::Null)
        }

        fn visit_none<E: de::Error>(self) -> Result<Value, E> {
            self.visit_unit()
        }

        fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
            Counted::deserialize(deserializer).map(|counted| counted.0)
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
            let mut items = Vec::new();
            while let Some(Counted(item)) = seq.next_element()? {
                items.push(item);
            }
            spend()?;
            Ok(Value::Array(items))
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
            let mut members = Map::new();
            while let Some((key, Counted(value))) = map.next_entry::<String, Counted>()? {
                members.insert(key, value);
            }
            // A number serde_json keeps as text (its `arbitrary_precision`
            // feature, on in this crate) comes as a map of one text member;
            // serde_json tells it from an object when it reads that map as a
            // `Value`. Its text is counted already: a number is one item.
            let value = if members.len() == 1 && members.values().all(Value::is_string) {
                serde_json::from_value(Value::Object(members)).map_err(de::Error::custom)?
            } else {
                Value::Object(members)
            };
            if value.is_object() {
                spend()?;
            }
            Ok(value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A definition that distils, with nothing over the limits.
    fn distil(sd: &Value) -> Profile {
        from_structure_definition(sd).expect("no text over the limit").expect("a snapshot")
    }

    fn patient_sd() -> Value {
        json!({
            "resourceType": "StructureDefinition",
            "url": "http://hl7.org/fhir/StructureDefinition/Patient",
            "name": "Patient",
            "version": "4.0.1",
            "kind": "resource",
            "type": "Patient",
            "derivation": "specialization",
            "snapshot": { "element": [
                {"path": "Patient", "min": 0, "max": "*"},
                {"path": "Patient.id", "min": 0, "max": "1",
                 "type": [{"code": "http://hl7.org/fhirpath/System.String"}]},
                {"path": "Patient.identifier", "min": 0, "max": "*",
                 "type": [{"code": "Identifier"}]},
                {"path": "Patient.gender", "min": 0, "max": "1",
                 "type": [{"code": "code"}]},
                {"path": "Patient.deceased[x]", "min": 0, "max": "1",
                 "type": [{"code": "boolean"}, {"code": "dateTime"}]},
                {"path": "Patient.name", "min": 0, "max": "*",
                 "type": [{"code": "HumanName"}]}
            ]}
        })
    }

    #[test]
    fn distils_a_structure_definition() {
        let p = distil(&patient_sd());
        assert_eq!(p.url, "http://hl7.org/fhir/StructureDefinition/Patient");
        assert_eq!(p.type_name, "Patient");
        assert!(!p.is_constraint());
        assert_eq!(p.elements.len(), 6);
    }

    #[test]
    fn reads_cardinality_including_unbounded() {
        let p = distil(&patient_sd());
        let identifier = p.elements.iter().find(|e| e.path == "Patient.identifier").unwrap();
        assert_eq!(identifier.min, 0);
        assert_eq!(identifier.max, None);
        assert_eq!(identifier.cardinality(), "0..*");

        let gender = p.elements.iter().find(|e| e.path == "Patient.gender").unwrap();
        assert_eq!(gender.max, Some(1));
        assert_eq!(gender.cardinality(), "0..1");
    }

    #[test]
    fn keeps_the_base_maximum_that_decides_the_json_shape() {
        let sd = json!({
            "url": "u", "name": "n", "kind": "resource", "type": "Patient",
            "derivation": "constraint",
            "snapshot": { "element": [
                {"path": "Patient"},
                {"path": "Patient.name", "min": 1, "max": "1",
                 "base": {"path": "Patient.name", "min": 0, "max": "*"}},
                {"path": "Patient.gender", "min": 1, "max": "1",
                 "base": {"path": "Patient.gender", "min": 0, "max": "1"}},
                {"path": "Patient.identifier", "min": 0, "max": "1"},
                {"path": "Patient.link", "min": 0, "max": "*"}
            ]}
        });
        let p = distil(&sd);
        let repeats = |path: &str| p.elements.iter().find(|e| e.path == path).unwrap().repeats_in_base();
        assert_eq!(repeats("Patient.name"), Some(true), "narrowed to 1..1, still an array");
        assert_eq!(repeats("Patient.gender"), Some(false));
        assert_eq!(repeats("Patient.identifier"), None, "no base and a maximum of one: unknown");
        assert_eq!(repeats("Patient.link"), Some(true));
    }

    #[test]
    fn shortens_fhirpath_system_type_urls() {
        let p = distil(&patient_sd());
        let id = p.elements.iter().find(|e| e.path == "Patient.id").unwrap();
        assert_eq!(id.types, vec!["System.String"]);
    }

    #[test]
    fn choice_elements_keep_every_type_and_build_their_json_keys() {
        let p = distil(&patient_sd());
        let deceased = p.elements.iter().find(|e| e.is_choice()).unwrap();
        assert_eq!(deceased.base_name(), "deceased");
        assert_eq!(deceased.types, vec!["boolean", "dateTime"]);
        assert_eq!(deceased.choice_key("boolean"), "deceasedBoolean");
        assert_eq!(deceased.choice_key("dateTime"), "deceasedDateTime");
    }

    #[test]
    fn children_of_returns_only_direct_children() {
        let sd = json!({
            "url": "u", "name": "n", "kind": "resource", "type": "Patient",
            "snapshot": { "element": [
                {"path": "Patient"},
                {"path": "Patient.name", "type": [{"code": "HumanName"}]},
                {"path": "Patient.name.given", "type": [{"code": "string"}]},
                {"path": "Patient.name.family", "type": [{"code": "string"}]},
                {"path": "Patient.gender", "type": [{"code": "code"}]}
            ]}
        });
        let p = distil(&sd);
        let top: Vec<&str> = p.children_of("Patient").iter().map(|e| e.path.as_str()).collect();
        assert_eq!(top, vec!["Patient.name", "Patient.gender"]);
        let nested: Vec<&str> = p
            .children_of("Patient.name")
            .iter()
            .map(|e| e.path.as_str())
            .collect();
        assert_eq!(nested, vec!["Patient.name.given", "Patient.name.family"]);
    }

    #[test]
    fn reads_fixed_and_pattern_values() {
        let sd = json!({
            "url": "u", "name": "n", "kind": "resource", "type": "Observation",
            "snapshot": { "element": [
                {"path": "Observation"},
                {"path": "Observation.status", "fixedCode": "final"},
                {"path": "Observation.code", "patternCodeableConcept": {"coding": [{"code": "1234-5"}]}}
            ]}
        });
        let p = distil(&sd);
        assert_eq!(p.elements[1].fixed, Some(json!("final")));
        assert!(p.elements[2].pattern.is_some());
    }

    #[test]
    fn a_definition_without_a_snapshot_is_skipped() {
        let sd = json!({
            "url": "u", "name": "n", "kind": "resource", "type": "Patient",
            "differential": { "element": [{"path": "Patient.name", "min": 1}] }
        });
        assert!(from_structure_definition(&sd).unwrap().is_none());
    }

    #[test]
    fn the_index_finds_profiles_by_canonical_url_with_or_without_a_version() {
        let mut index = ProfileIndex::default();
        index.add_package(ProfilePackage {
            name: "hl7.fhir.r4.core".into(),
            version: "4.0.1".into(),
            title: String::new(),
            fhir_version: "4.0.1".into(),
            profiles: vec![distil(&patient_sd())],
        });

        assert!(index
            .get("http://hl7.org/fhir/StructureDefinition/Patient")
            .is_some());
        assert!(index
            .get("http://hl7.org/fhir/StructureDefinition/Patient|4.0.1")
            .is_some());
        assert!(index.base_for_type("Patient").is_some());
        assert!(index.base_for_type("Observation").is_none());
        assert_eq!(index.packages().len(), 1);
        assert_eq!(index.profile_count(), 1);
    }

    fn package(name: &str, version: &str, sds: Vec<Value>) -> ProfilePackage {
        ProfilePackage {
            name: name.into(),
            version: version.into(),
            title: String::new(),
            fhir_version: "4.0.1".into(),
            profiles: sds.iter().map(distil).collect(),
        }
    }

    #[test]
    fn a_pinned_canonical_gets_exactly_that_version_and_an_unpinned_one_the_newest() {
        let mut old = patient_sd();
        old["version"] = json!("4.0.1");
        let mut new = patient_sd();
        new["version"] = json!("4.3.0");
        let mut index = ProfileIndex::default();
        // Installed older-first on purpose: order of installation must not
        // decide which version answers.
        index.add_package(package("hl7.fhir.r4.core", "4.0.1", vec![old]));
        index.add_package(package("hl7.fhir.r4b.core", "4.3.0", vec![new]));

        let url = "http://hl7.org/fhir/StructureDefinition/Patient";
        assert_eq!(index.get(url).unwrap().version, "4.3.0");
        assert_eq!(index.get(&format!("{url}|4.0.1")).unwrap().version, "4.0.1");
        assert_eq!(index.get(&format!("{url}|4.3.0")).unwrap().version, "4.3.0");
        assert_eq!(index.base_for_type("Patient").unwrap().version, "4.3.0");
        assert_eq!(index.profile_count(), 2);

        match index.lookup(&format!("{url}|5.0.0")) {
            Lookup::WrongVersion { installed } => {
                assert_eq!(installed, vec!["4.3.0".to_string(), "4.0.1".to_string()]);
            }
            other => panic!("expected WrongVersion, got {other:?}"),
        }
        assert!(matches!(
            index.lookup("http://acme.org/StructureDefinition/Nope|1.0"),
            Lookup::Missing
        ));
    }

    #[test]
    fn the_same_version_installed_twice_is_one_definition() {
        let mut index = ProfileIndex::default();
        index.add_package(package("a", "1.0", vec![patient_sd()]));
        index.add_package(package("b", "1.0", vec![patient_sd()]));
        assert_eq!(index.profile_count(), 1);
        assert_eq!(index.packages().len(), 2);
    }

    #[test]
    fn an_installed_r5_definition_does_not_replace_the_r4_base() {
        let mut index = ProfileIndex::default();
        let mut r4 = patient_sd();
        r4["version"] = json!("4.0.1");
        index.add_builtin(package("hl7.fhir.r4.core", "4.0.1", vec![r4]));
        let mut r5 = patient_sd();
        r5["version"] = json!("5.0.0");
        let mut r5pkg = package("hl7.fhir.r5.core", "5.0.0", vec![r5]);
        r5pkg.fhir_version = "5.0.0".into();
        index.add_package(r5pkg);
        let url = "http://hl7.org/fhir/StructureDefinition/Patient";
        assert_eq!(index.base_for_type("Patient").unwrap().version, "4.0.1");
        assert_eq!(index.get(url).unwrap().version, "4.0.1");
        // Still reachable when asked for by version.
        assert_eq!(index.get(&format!("{url}|5.0.0")).unwrap().version, "5.0.0");
    }

    #[test]
    fn an_ig_business_version_is_not_taken_for_a_fhir_release() {
        // Two releases of an R4 IG, the newer numbered 5.0.0: it is still R4.
        let mut index = ProfileIndex::default();
        index.add_builtin(package("hl7.fhir.r4.core", "4.0.1", vec![]));
        let mut old = patient_sd();
        old["version"] = json!("4.0.0");
        index.add_package(package("example.ig", "4.0.0", vec![old]));
        let mut new = patient_sd();
        new["version"] = json!("5.0.0");
        new["fhirVersion"] = json!("4.0.1");
        index.add_package(package("example.ig", "5.0.0", vec![new]));
        let url = "http://hl7.org/fhir/StructureDefinition/Patient";
        assert_eq!(index.get(url).unwrap().version, "5.0.0");
    }

    #[test]
    fn versions_order_numerically_with_pre_releases_below_their_release() {
        let mut versions = vec!["4.9.0", "4.10.0", "4.0.1-snapshot", "4.0.1", "4.0"];
        versions.sort_by(|a, b| compare_versions(b, a));
        assert_eq!(versions, vec!["4.10.0", "4.9.0", "4.0.1", "4.0.1-snapshot", "4.0"]);
    }

    /// The order of versions is total, so sorting by it cannot fail. It
    /// was circular ("4.0.1-1" before "4.0.1-snapshot" before "4.0.1"
    /// before "4.0.1-1"), and a package with a hundred or so such versions
    /// of one canonical made the sort panic, at every start.
    #[test]
    fn versions_order_totally() {
        let versions = [
            "4.0.1", "4.0.1-1", "4.0.1-snapshot", "4.0.1-ballot", "4.0", "4", "4.0.1.1", "1.0.0-a", "1.0.0-1",
            "1.0.a", "1.0.1", "10", "2a", "3", "1.0", "1.00", "", "-", "18446744073709551616", "1-0",
        ];
        for a in versions {
            assert_eq!(compare_versions(a, a), Ordering::Equal, "{a}");
            for b in versions {
                assert_eq!(compare_versions(a, b), compare_versions(b, a).reverse(), "{a} {b}");
                for c in versions {
                    if compare_versions(a, b) != Ordering::Greater && compare_versions(b, c) != Ordering::Greater {
                        assert_ne!(compare_versions(a, c), Ordering::Greater, "{a} <= {b} <= {c}");
                    }
                }
            }
        }
        // A release ranks above its pre-releases and what it extends.
        for older in ["4.0.1-snapshot", "4.0.1-ballot", "4.0"] {
            assert_eq!(compare_versions(older, "4.0.1"), Ordering::Less, "{older}");
        }
        // A number past the end ranks above the end, as "4.0.1.1" above
        // "4.0.1", and above text in the same place.
        assert_eq!(compare_versions("4.0.1-1", "4.0.1"), Ordering::Greater);
        assert_eq!(compare_versions("1.0.0-a", "1.0.0-1"), Ordering::Less);
    }

    fn versioned(url: &str, version: &str) -> Profile {
        let mut sd = patient_sd();
        sd["url"] = json!(url);
        sd["version"] = json!(version);
        distil(&sd)
    }

    #[test]
    fn mixed_pre_release_versions_of_one_canonical_load() {
        let mut versions = Vec::new();
        for n in 0..100 {
            versions.extend([format!("{n}.0.1-1"), format!("{n}.0.1-snapshot"), format!("{n}.0.1")]);
        }
        // An order that brought the old sort to the cycle.
        versions.sort_by_key(|v| (v.len() * 7919 + v.bytes().map(usize::from).sum::<usize>()) % 101);
        let url = "http://acme.org/StructureDefinition/Mixed";
        let mut index = ProfileIndex::default();
        // One definition per package, as the canonical's versions come out
        // of several packages, and all of them in one.
        for v in &versions {
            index.add_package(ProfilePackage {
                name: format!("p{v}"),
                version: v.clone(),
                title: String::new(),
                fhir_version: "4.0.1".into(),
                profiles: vec![versioned(url, v)],
            });
        }
        index.add_package(ProfilePackage {
            name: "all".into(),
            version: "1.0".into(),
            title: String::new(),
            fhir_version: "4.0.1".into(),
            profiles: versions.iter().map(|v| versioned(url, v)).collect(),
        });
        assert_eq!(index.profile_count(), 300);
        assert_eq!(index.get(url).unwrap().version, "99.0.1-1");
        let Lookup::WrongVersion { installed } = index.lookup(&format!("{url}|none")) else { panic!() };
        assert!(installed.windows(2).all(|w| compare_versions(&w[0], &w[1]) == Ordering::Greater));
    }

    /// Ordering a canonical's versions again after each of its definitions,
    /// and parsing both versions at every comparison, took a minute to load
    /// a package of 20 000 versions of one canonical, before the window
    /// opened.
    #[test]
    fn many_versions_of_one_canonical_load_quickly() {
        let url = "http://acme.org/StructureDefinition/V";
        let profiles: Vec<Profile> = (0..20_000).map(|n| versioned(url, &format!("1.0.{n}"))).collect();
        let package = ProfilePackage {
            name: "many.versions".into(),
            version: "1.0.0".into(),
            title: String::new(),
            fhir_version: "4.0.1".into(),
            profiles,
        };
        let start = std::time::Instant::now();
        let mut index = ProfileIndex::default();
        index.add_package(package);
        let took = start.elapsed();
        assert!(took < std::time::Duration::from_secs(1), "{took:?}");
        assert_eq!(index.profile_count(), 20_000);
        assert_eq!(index.get(url).unwrap().version, "1.0.19999");
        assert_eq!(index.get(&format!("{url}|1.0.7")).unwrap().version, "1.0.7");
    }

    #[test]
    fn a_built_in_package_is_a_floor_the_user_can_replace_or_outrank() {
        let mut index = ProfileIndex::default();
        index.add_builtin(package("hl7.fhir.r4.core", "4.0.1", vec![patient_sd()]));
        assert!(index.packages()[0].builtin);

        // Installing the same version again swaps the definitions in place.
        index.add_package(package("hl7.fhir.r4.core", "4.0.1", vec![patient_sd()]));
        assert_eq!(index.profile_count(), 1);
        assert_eq!(index.packages().len(), 2);
        assert!(!index.packages()[1].builtin);

        // A newer one outranks it for unpinned lookups.
        let mut newer = patient_sd();
        newer["version"] = json!("4.3.0");
        index.add_package(package("hl7.fhir.r4b.core", "4.3.0", vec![newer]));
        assert_eq!(index.base_for_type("Patient").unwrap().version, "4.3.0");
        assert_eq!(index.profile_count(), 2);
    }
}
