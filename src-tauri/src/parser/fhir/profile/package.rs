//! FHIR NPM package handling.
//!
//! A FHIR package is a gzipped tar whose entries live under `package/`:
//! `package/package.json` for the metadata, and one JSON file per resource.
//! Only the StructureDefinitions matter here, and only the parts of those
//! that [`super::model`] keeps.
//!
//! Installing distils the package once and writes the result to
//! `<config>/BridgeLab/fhir-packages/<name>#<version>.json`. The core R4
//! package is ~50 MB unpacked and 4581 files; the distilled index is a
//! couple of megabytes in a single file, which is what makes loading it at
//! startup reasonable. A package whose index would not stay small, however
//! small its archive, is refused ([`MAX_INDEX_BYTES`],
//! [`MAX_INDEX_DEFINITIONS`], [`MAX_INDEX_ITEMS`], [`MAX_TEXT_BYTES`],
//! [`MAX_FIXED_BYTES`]), and a distilled file over those limits is not
//! loaded.

use std::cell::Cell;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::Value;

use super::model::{cut_to_limit, from_structure_definition, kept, NotRead, Profile, ProfilePackage, TextTooLong};
pub use super::model::MAX_TEXT_BYTES;

/// Where installed packages live.
pub fn packages_root() -> Option<PathBuf> {
    dirs::config_dir().map(|p| p.join("BridgeLab").join("fhir-packages"))
}

fn ensure_root() -> Result<PathBuf, String> {
    let root = packages_root().ok_or("Could not determine the config directory")?;
    fs::create_dir_all(&root).map_err(|e| format!("Could not create {}: {}", root.display(), e))?;
    Ok(root)
}

/// Read a `.tgz` and distil the StructureDefinitions it contains.
/// Largest single file read from a package, and the most read in total.
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
/// Most JSON values (objects, arrays and list items) a StructureDefinition
/// may hold before it is parsed into a tree. Parsed, each small value costs
/// tens of bytes, so a few MB of `[0,0,…]` or `[{},{},…]` would take
/// gigabytes; the largest core definition has about 12 000.
const MAX_JSON_ITEMS: usize = 1_000_000;
/// Largest `fixed[x]` / `pattern[x]` value kept from a definition, written
/// as compact JSON. Kept values stay in memory for as long as the package
/// is installed; real ones are a code or a small CodeableConcept (in the
/// published packages, none over 400 bytes).
pub const MAX_FIXED_BYTES: usize = 64 * 1024;
/// Largest GNU long-name or PAX header entry read. These describe the entry
/// after them (a path, a size) and are read whole; real ones hold a path
/// of a few hundred bytes. tar itself reads one whole before any check
/// here sees it, so a 3 MB package declaring a 3 GB long name took 6 GB.
const MAX_EXTENSION_BYTES: u64 = 64 * 1024;
/// Most bytes decompressed from the package in all: what its entries may
/// hold, and room for their headers and padding. Anything tar reads past
/// the checks here (headers, entries skipped) stays under it too.
const MAX_STREAM_BYTES: u64 = MAX_TOTAL_BYTES + 64 * 1024 * 1024;
/// Largest package file read. Real ones are a few MB (the R4 core unpacks
/// to about 50 MB); this is room for what MAX_TOTAL_BYTES of JSON
/// compresses to.
const MAX_PACKAGE_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// Largest distilled index kept from a package, as written to disk. It is
/// read whole at every start and stays in memory for as long as the
/// package is installed, so the limits on the archive say nothing about
/// it: a 1 MB archive of definitions with 64 MB URLs distilled to 1 GB.
/// The largest published packages come to under 6 MB (the cross-version
/// extensions 5.6 MB, the R5 core 3.4 MB, the R4 core 2.9 MB).
pub const MAX_INDEX_BYTES: u64 = 32 * 1024 * 1024;
/// Most items a distilled index may hold: elements, their types and
/// reference targets, and the parts of fixed values and patterns. Each
/// costs memory beyond its text (a one-letter type code takes 4 bytes on
/// disk and over 50 in memory), so an index of tiny items within
/// [`MAX_INDEX_BYTES`] could still take ten times its size. The largest
/// published packages hold under 75 000 (the R4 core about 32 000).
pub const MAX_INDEX_ITEMS: usize = 500_000;
/// Most definitions a distilled index may hold. Each costs about a
/// kilobyte in memory once loaded and indexed, whatever it holds, so
/// 32 MB of definitions without elements (no items) took 600 MB. Of the
/// published packages (the R4, R4B and R5 cores, the extensions packs, the
/// cross-version extensions, US Core, IPS and others), none holds 1 500:
/// the cross-version extensions 1 426, the R4 core 653.
pub const MAX_INDEX_DEFINITIONS: usize = 50_000;

/// A limit on what is kept from a package that it goes past.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverLimit {
    /// The distilled index comes to more than [`MAX_INDEX_BYTES`].
    Bytes,
    /// It holds more than [`MAX_INDEX_DEFINITIONS`] definitions.
    Definitions,
    /// It holds more than [`MAX_INDEX_ITEMS`] items.
    Items,
    /// A definition holds a text over [`MAX_TEXT_BYTES`].
    Text(TextTooLong),
    /// A definition holds a fixed value or pattern over
    /// [`MAX_FIXED_BYTES`]; `field` is `element.fixed` or `element.pattern`.
    Fixed(TextTooLong),
}

impl OverLimit {
    /// `bytes`, `definitions`, `items`, `text` or `fixed`: which limit,
    /// for the window to say it in the user's language.
    pub fn kind(&self) -> &'static str {
        match self {
            OverLimit::Bytes => "bytes",
            OverLimit::Definitions => "definitions",
            OverLimit::Items => "items",
            OverLimit::Text(_) => "text",
            OverLimit::Fixed(_) => "fixed",
        }
    }

    /// The limit, in the unit the messages give it: MB, definitions, items
    /// or KB.
    pub fn limit(&self) -> u64 {
        match self {
            OverLimit::Bytes => MAX_INDEX_BYTES >> 20,
            OverLimit::Definitions => MAX_INDEX_DEFINITIONS as u64,
            OverLimit::Items => MAX_INDEX_ITEMS as u64,
            OverLimit::Text(_) => (MAX_TEXT_BYTES >> 10) as u64,
            OverLimit::Fixed(_) => (MAX_FIXED_BYTES >> 10) as u64,
        }
    }

    /// For a text or a fixed value, where it is (`url`, `element.path`,
    /// `element.fixed`…).
    pub fn field(&self) -> Option<&'static str> {
        match self {
            OverLimit::Text(too_long) | OverLimit::Fixed(too_long) => Some(too_long.field),
            _ => None,
        }
    }

    /// What goes past the limit, in English.
    pub fn describe(&self) -> String {
        match self {
            OverLimit::Bytes => format!(
                "the definitions kept from it come to more than {} MB (published packages come to a few MB)",
                self.limit()
            ),
            OverLimit::Definitions => format!(
                "it holds more than {} StructureDefinitions (published packages hold a few thousand at most)",
                self.limit()
            ),
            OverLimit::Items => format!(
                "the definitions kept from it hold more than {} elements, element types, reference targets \
                 and parts of fixed values (published packages hold under 100000)",
                self.limit()
            ),
            OverLimit::Text(too_long) => format!(
                "one of its texts ({}) is {}, and none over {} KB is kept (published packages have none over 1 KB)",
                too_long.field,
                size_in_words(too_long.bytes as u64),
                self.limit()
            ),
            OverLimit::Fixed(too_long) => format!(
                "one of its fixed values or patterns ({}) is {}, and none over {} KB is kept (published packages have none over 1 KB)",
                too_long.field,
                size_in_words(too_long.bytes as u64),
                self.limit()
            ),
        }
    }

    /// The error an install refused for it returns, naming the `file` in
    /// the package when there is one. It starts with
    /// `FHIR_PACKAGE_LIMIT:<kind>:<limit>:`, and `<field>:` for a text or a
    /// fixed value, which the window reads to give the reason in the user's
    /// language.
    fn refusal(&self, file: Option<&Path>) -> String {
        let code = match self.field() {
            Some(field) => format!("FHIR_PACKAGE_LIMIT:{}:{}:{}:", self.kind(), self.limit(), field),
            None => format!("FHIR_PACKAGE_LIMIT:{}:{}:", self.kind(), self.limit()),
        };
        let file = file.map(|f| format!(" ({})", f.display())).unwrap_or_default();
        format!("{} The package was not installed: {}{}", code, self.describe(), file)
    }
}

/// Bytes `value` takes written as compact JSON, as the distilled index is.
fn json_len(value: &impl serde::Serialize) -> u64 {
    struct Count(u64);
    impl std::io::Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len() as u64;
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    // Nothing here fails to serialise; a failure counts as too large.
    match serde_json::to_writer(&mut count, value) {
        Ok(()) => count.0,
        Err(_) => u64::MAX,
    }
}

/// What makes a distilled package one BridgeLab does not keep, if anything:
/// the limits [`read_package`] enforces on what it distils.
pub fn over_limits(package: &ProfilePackage) -> Option<OverLimit> {
    over_limits_but_size(package).or_else(|| (json_len(package) > MAX_INDEX_BYTES).then_some(OverLimit::Bytes))
}

/// [`over_limits`] but for the size, which for a distilled package on disk
/// is that of its file, checked before it is read. The texts only ever
/// shown (short descriptions, the title) are cut rather than refused, by
/// [`ProfilePackage::cut_shown_texts`] on a package read from disk.
fn over_limits_but_size(package: &ProfilePackage) -> Option<OverLimit> {
    if package.profiles.len() > MAX_INDEX_DEFINITIONS {
        return Some(OverLimit::Definitions);
    }
    let header = [
        ("package.json name", &package.name),
        ("package.json version", &package.version),
        ("package.json fhirVersions", &package.fhir_version),
    ];
    if let Some((field, text)) = header.into_iter().find(|(_, text)| text.len() > MAX_TEXT_BYTES) {
        return Some(OverLimit::Text(TextTooLong { field, bytes: text.len() }));
    }
    if let Some(too_long) = package.profiles.iter().find_map(Profile::text_over_limit) {
        return Some(OverLimit::Text(too_long));
    }
    if let Some(too_large) = package.profiles.iter().find_map(fixed_over_limit) {
        return Some(OverLimit::Fixed(too_large));
    }
    (package.profiles.iter().map(Profile::item_count).sum::<usize>() > MAX_INDEX_ITEMS).then_some(OverLimit::Items)
}

/// The first fixed value or pattern `profile` holds over
/// [`MAX_FIXED_BYTES`], with its size.
fn fixed_over_limit(profile: &Profile) -> Option<TextTooLong> {
    profile.elements.iter().find_map(|e| {
        [("element.fixed", &e.fixed), ("element.pattern", &e.pattern)]
            .into_iter()
            .filter_map(|(field, value)| Some((field, json_len(value.as_ref()?))))
            .find(|&(_, bytes)| bytes > MAX_FIXED_BYTES as u64)
            .map(|(field, bytes)| TextTooLong { field, bytes: usize::try_from(bytes).unwrap_or(usize::MAX) })
    })
}

/// A reader that gives at most `left` bytes and then fails, setting `over`
/// so the caller can say why rather than report a corrupt archive.
struct Capped<R> {
    inner: R,
    left: u64,
    over: Rc<Cell<bool>>,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            // At the cap: the stream may end exactly here, which is fine.
            let mut one = [0u8; 1];
            if self.inner.read(&mut one)? == 0 {
                return Ok(0);
            }
            self.over.set(true);
            return Err(std::io::Error::other("the package unpacks to more than its limit"));
        }
        let room = buf.len().min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let n = self.inner.read(&mut buf[..room])?;
        self.left -= n as u64;
        Ok(n)
    }
}

/// Count an entry towards the most a package may hold in all.
fn add_to_total(total: &mut u64, size: u64) -> Result<(), String> {
    *total = total.saturating_add(size);
    if *total > MAX_TOTAL_BYTES {
        return Err(format!(
            "The package unpacks to more than {} MB of resources; not installed",
            MAX_TOTAL_BYTES >> 20
        ));
    }
    Ok(())
}

/// `3072 MB` or `100000 bytes`, for the errors.
fn size_in_words(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        format!("{} MB", bytes >> 20)
    } else {
        format!("{} bytes", bytes)
    }
}

/// Just the `resourceType` of a JSON resource. Every other field is
/// skipped without being built, so a file that is not a
/// StructureDefinition costs no memory beyond its text.
#[derive(serde::Deserialize)]
struct Head {
    #[serde(rename = "resourceType")]
    resource_type: Option<String>,
}

/// An upper bound on the values a JSON text holds (commas and brackets,
/// including any inside strings).
fn json_items(text: &str) -> usize {
    text.bytes().filter(|b| matches!(b, b'{' | b'[' | b',')).count()
}

pub fn read_package(tgz: &Path) -> Result<ProfilePackage, String> {
    use crate::utils::bounded_read::{read_regular_file, ReadRefusal};
    // Only a regular file: reading a named pipe waits for a writer that
    // never comes, and each install picked that way held a thread for good.
    let bytes = read_regular_file(tgz, MAX_PACKAGE_FILE_BYTES).map_err(|refusal| match refusal {
        ReadRefusal::NotRegular => format!(
            "{} is not a file (a folder, a device or a named pipe); pick the package's .tgz file",
            tgz.display()
        ),
        ReadRefusal::TooLarge { size } => format!(
            "{} is {} MB; a package file over {} MB is not accepted",
            tgz.display(),
            size >> 20,
            MAX_PACKAGE_FILE_BYTES >> 20
        ),
        ReadRefusal::Io(e) => format!("Could not open {}: {}", tgz.display(), e),
    })?;
    read_package_from(bytes.as_slice(), tgz, MAX_STREAM_BYTES)
}

/// [`read_package`] on the gzipped bytes of `compressed`, decompressing at
/// most `stream_limit` bytes. `tgz` names it in the errors.
fn read_package_from(compressed: impl Read, tgz: &Path, stream_limit: u64) -> Result<ProfilePackage, String> {
    let over = Rc::new(Cell::new(false));
    let decoder = Capped {
        inner: flate2::read::GzDecoder::new(compressed),
        left: stream_limit,
        over: over.clone(),
    };
    let mut archive = tar::Archive::new(decoder);
    let too_much = || format!("The package unpacks to more than {} MB; not installed", stream_limit >> 20);

    let mut name = String::new();
    let mut total_read: u64 = 0;
    let mut version = String::new();
    let mut title = String::new();
    let mut fhir_version = String::new();
    let mut profiles: Vec<Profile> = Vec::new();
    // What the distilled index holds so far.
    let mut index_bytes: u64 = 0;
    let mut index_items: usize = 0;

    // Raw entries: tar does not read the long-name and PAX entries itself,
    // so each one's size is checked here before a byte of it is read.
    let entries = archive
        .entries()
        .map_err(|e| format!("{} is not a readable tar archive: {}", tgz.display(), e))?
        .raw(true);

    // What a long-name or PAX entry says about the entry that follows it.
    let mut long_name: Option<Vec<u8>> = None;
    let mut pax: Option<Vec<u8>> = None;

    for entry in entries {
        let mut entry = entry.map_err(|e| if over.get() { too_much() } else { format!("Corrupt archive entry: {}", e) })?;
        let size = entry.size();

        // A long name or PAX header is read whole, so its size is checked
        // before any of it is.
        let kind = entry.header().entry_type();
        let describes_next = if kind.is_gnu_longname() {
            Some((&mut long_name, "long file name"))
        } else if kind.is_pax_local_extensions() {
            Some((&mut pax, "PAX header"))
        } else {
            None
        };
        if describes_next.is_some() || kind.is_gnu_longlink() || kind.is_pax_global_extensions() {
            if size > MAX_EXTENSION_BYTES {
                return Err(format!(
                    "The package holds a {} entry of {}; one over {} KB is not accepted",
                    if kind.is_gnu_longname() || kind.is_gnu_longlink() { "long name" } else { "PAX header" },
                    size_in_words(size),
                    MAX_EXTENSION_BYTES >> 10
                ));
            }
            add_to_total(&mut total_read, size)?;
            let mut data = Vec::new();
            (&mut entry)
                .take(MAX_EXTENSION_BYTES)
                .read_to_end(&mut data)
                .map_err(|e| if over.get() { too_much() } else { format!("Corrupt archive entry: {}", e) })?;
            // Link names and global headers say nothing a package needs.
            if let Some((slot, what)) = describes_next {
                if slot.replace(data).is_some() {
                    return Err(format!("Corrupt archive: two {} entries describe the same file", what));
                }
            }
            continue;
        }

        // The path a long-name or PAX entry gave this one, else its own.
        let pax_values = pax.take();
        let pax_value = |key: &str| {
            let pax = pax_values.as_deref()?;
            tar::PaxExtensions::new(pax)
                .filter_map(Result::ok)
                .find(|ext| ext.key() == Ok(key))
                .map(|ext| ext.value_bytes().to_vec())
        };
        // tar lays the archive out by the header's size; a PAX size that
        // says otherwise would make this reading differ from other tools'.
        if let Some(pax_size) = pax_value("size") {
            if std::str::from_utf8(&pax_size).ok().and_then(|s| s.trim().parse::<u64>().ok()) != Some(size) {
                return Err("Corrupt archive: a PAX header gives a file another size than its own header".into());
            }
        }
        let mut path_bytes = match long_name.take().or_else(|| pax_value("path")) {
            Some(bytes) => bytes,
            None => entry.path_bytes().into_owned(),
        };
        while path_bytes.last() == Some(&0) {
            path_bytes.pop();
        }

        // Checked for every entry, read or skipped: moving past an entry
        // still decompresses it. A resource file is at most a few MB; a
        // larger entry (a decompression bomb, 3 GB of spaces in a 3 MB
        // archive) or too much in total refuses the package.
        if size > MAX_ENTRY_BYTES {
            return Err(format!(
                "The package holds a file of {} MB ({}); files over {} MB are not accepted",
                size >> 20,
                String::from_utf8_lossy(&path_bytes),
                MAX_ENTRY_BYTES >> 20
            ));
        }
        add_to_total(&mut total_read, size)?;

        // A name that is not UTF-8 is not one a package file has.
        let Ok(path) = String::from_utf8(path_bytes).map(PathBuf::from) else {
            continue;
        };

        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !file_name.ends_with(".json") {
            continue;
        }

        // Package payloads live under `package/`; ignore anything else the
        // archive happens to carry (examples/, .index.json, …).
        let in_package = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            == Some("package");
        if !in_package {
            continue;
        }
        if file_name == ".index.json" {
            continue;
        }

        let mut text = String::new();
        if std::io::Read::take(&mut entry, MAX_ENTRY_BYTES).read_to_string(&mut text).is_err() {
            if over.get() {
                return Err(too_much());
            }
            continue; // binary or non-UTF-8 payload: not a resource we read
        }
        // Only package.json and StructureDefinitions are read; everything
        // else is recognised without building it.
        if file_name != "package.json" {
            match serde_json::from_str::<Head>(&text) {
                Ok(Head { resource_type: Some(rt) }) if rt == "StructureDefinition" => {}
                _ => continue,
            }
            if json_items(&text) > MAX_JSON_ITEMS {
                return Err(format!(
                    "{} holds more than {} JSON values, far more than a StructureDefinition needs; not installed",
                    path.display(),
                    MAX_JSON_ITEMS
                ));
            }
        } else if json_items(&text) > MAX_JSON_ITEMS {
            return Err("package.json is far larger than package metadata; not installed".into());
        }
        let Ok(json) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        drop(text);

        if file_name == "package.json" {
            let text = |key: &str, field: &'static str| {
                let value = json.get(key).and_then(|v| v.as_str()).unwrap_or_default();
                kept(value, field).map_err(|too_long| OverLimit::Text(too_long).refusal(Some(&path)))
            };
            name = text("name", "package.json name")?;
            version = text("version", "package.json version")?;
            // Shown in the package list only: a long one is cut.
            title = cut_to_limit(json.get("title").and_then(|v| v.as_str()).unwrap_or_default());
            fhir_version = kept(
                json.get("fhirVersions")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or_default(),
                "package.json fhirVersions",
            )
            .map_err(|too_long| OverLimit::Text(too_long).refusal(Some(&path)))?;
            continue;
        }

        if json.get("resourceType").and_then(|v| v.as_str()) != Some("StructureDefinition") {
            continue;
        }
        let distilled = from_structure_definition(&json)
            .map_err(|too_long| OverLimit::Text(too_long).refusal(Some(&path)))?;
        if let Some(profile) = distilled {
            if let Some(too_large) = fixed_over_limit(&profile) {
                return Err(OverLimit::Fixed(too_large).refusal(Some(&path)));
            }
            // What the index will hold, counted as each definition comes,
            // so a package past the limits stops here, not once all of it
            // is in memory.
            index_bytes = index_bytes.saturating_add(json_len(&profile) + 1);
            index_items = index_items.saturating_add(profile.item_count());
            if index_bytes > MAX_INDEX_BYTES {
                return Err(OverLimit::Bytes.refusal(None));
            }
            if index_items > MAX_INDEX_ITEMS {
                return Err(OverLimit::Items.refusal(None));
            }
            if profiles.len() == MAX_INDEX_DEFINITIONS {
                return Err(OverLimit::Definitions.refusal(None));
            }
            profiles.push(profile);
        }
    }

    if name.is_empty() {
        return Err(format!(
            "{} has no package/package.json — it does not look like a FHIR package",
            tgz.display()
        ));
    }
    if profiles.is_empty() {
        return Err(format!(
            "{} contains no StructureDefinition with a snapshot. Packages published \
             without snapshots cannot be validated against.",
            name
        ));
    }

    let package = ProfilePackage {
        name,
        version,
        title,
        fhir_version,
        profiles,
    };
    // The whole index, its header included, as it will be written.
    if let Some(over) = over_limits(&package) {
        return Err(over.refusal(None));
    }
    Ok(package)
}

/// File name a distilled package is stored under.
fn stored_name(name: &str, version: &str) -> String {
    // '#' separates name and version the way FHIR tooling writes it, and is
    // legal on every platform we ship to.
    let safe = |s: &str| s.replace(['/', '\\', ':'], "_");
    format!("{}#{}.json", safe(name), safe(version))
}

/// Install a `.tgz` into the packages directory, replacing any copy of the
/// same name and version.
pub fn install(tgz: &Path) -> Result<ProfilePackage, String> {
    let package = read_package(tgz)?;
    let root = ensure_root()?;
    let target = root.join(stored_name(&package.name, &package.version));

    let text = serde_json::to_string(&package)
        .map_err(|e| format!("Could not serialise the package index: {}", e))?;
    fs::write(&target, text)
        .map_err(|e| format!("Could not write {}: {}", target.display(), e))?;

    Ok(package)
}

/// Remove an installed package.
pub fn remove(name: &str, version: &str) -> Result<(), String> {
    remove_from(&ensure_root()?, name, version)
}

fn remove_from(root: &Path, name: &str, version: &str) -> Result<(), String> {
    let target = root.join(stored_name(name, version));
    // Already gone (deleted by hand while the app was open): there is
    // nothing left to remove, and the reload that follows takes it off the
    // list. Refusing left it listed with a "not installed" error.
    if !target.exists() {
        return Ok(());
    }
    fs::remove_file(&target).map_err(|e| format!("Could not remove {}: {}", target.display(), e))
}

/// Every installed package, as distilled on disk.
///
/// A file that fails to parse is skipped rather than failing the load: one
/// bad package should not take the others with it.
/// The distilled `hl7.fhir.r4.core` the binary carries, so base R4
/// conformance needs no download and no installation. Produced by
/// `cargo run --example distil-fhir-package`; ~200 KB compressed, the same
/// index an installation of the `.tgz` would write.
const BUILTIN_CORE: &[u8] = include_bytes!("../../../../resources/fhir/hl7.fhir.r4.core-4.0.1.json.gz");

/// The built-in core package, decoded. `None` only if the embedded bytes
/// fail to decode, which a build with a corrupt resource would show at
/// once in the tests.
pub fn builtin() -> Option<ProfilePackage> {
    let decoder = flate2::read::GzDecoder::new(BUILTIN_CORE);
    serde_json::from_reader(decoder).ok()
}

pub fn load_installed() -> Vec<ProfilePackage> {
    match packages_root() {
        Some(root) => load_installed_from(&root),
        None => vec![],
    }
}

/// The distilled packages under `root` — the app's config directory by
/// default, any directory for a CI checkout or an air-gapped provisioning
/// folder.
pub fn load_installed_from(root: &Path) -> Vec<ProfilePackage> {
    scan_installed_from(root).map(|scan| scan.packages).unwrap_or_default()
}

/// What reading a packages directory found: the packages, and every other
/// file in it, with the reason it was not read (path, reason).
pub struct InstalledScan {
    pub packages: Vec<ProfilePackage>,
    pub skipped: Vec<(PathBuf, String)>,
    /// The distilled packages among `skipped` that go past a limit on what
    /// is kept from a package, with the limit, for the window to say.
    pub over_limits: Vec<(PathBuf, OverLimit)>,
}

/// As [`load_installed_from`], but reports what went wrong instead of
/// silently returning less: `Err` when the directory cannot be read at
/// all, and each file that is not a distilled package in `skipped`. The
/// CLI uses it so a mistyped `--fhir-packages` never looks like a clean
/// run against the core alone.
pub fn scan_installed_from(root: &Path) -> Result<InstalledScan, String> {
    use crate::utils::bounded_read::{read_regular_file, ReadRefusal};
    let entries = fs::read_dir(root).map_err(|e| format!("{}: {}", root.display(), e))?;

    let mut packages = Vec::new();
    let mut skipped = Vec::new();
    let mut over_limits = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        // Folders, and hidden files such as .DS_Store, are not packages
        // anyone put there.
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if hidden || path.is_dir() {
            continue;
        }
        // Any case: `PROFILE.JSON` from a Windows share is a package too.
        let extension = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        match extension.as_deref() {
            Some("json") => {}
            // Every other file is named, not passed over: a `.tgz` copied
            // here as it was downloaded looked like a package the run used.
            Some("tgz") => {
                skipped.push((
                    path,
                    "a FHIR package archive (.tgz), not a distilled package: install it in the app \
                     (Tools → FHIR profile packages…) and use the .json file it writes"
                        .into(),
                ));
                continue;
            }
            _ => {
                skipped.push((path, "not a distilled FHIR package (.json)".into()));
                continue;
            }
        }
        // One over the limits is not read at all: written before they
        // were enforced, or by hand, it would be held in memory whole, at
        // every start.
        let bytes = match read_regular_file(&path, MAX_INDEX_BYTES) {
            Ok(bytes) => bytes,
            Err(ReadRefusal::TooLarge { size }) => {
                skipped.push((
                    path.clone(),
                    format!(
                        "{}, more than the {} MB a distilled package may take; install the package again, or delete the file",
                        size_in_words(size),
                        MAX_INDEX_BYTES >> 20
                    ),
                ));
                over_limits.push((path, OverLimit::Bytes));
                continue;
            }
            Err(ReadRefusal::NotRegular) => {
                skipped.push((path, "not a regular file (a device or a named pipe)".into()));
                continue;
            }
            Err(ReadRefusal::Io(e)) => {
                skipped.push((path, e.to_string()));
                continue;
            }
        };
        // Its definitions and items are counted as they are read: one with
        // too many is read no further than the first past the limit.
        let over = match ProfilePackage::from_json_within(&bytes, MAX_INDEX_DEFINITIONS, MAX_INDEX_ITEMS) {
            Ok(mut pkg) => {
                pkg.cut_shown_texts();
                match over_limits_but_size(&pkg) {
                    None => {
                        packages.push(pkg);
                        continue;
                    }
                    Some(over) => over,
                }
            }
            Err(NotRead::TooManyDefinitions) => OverLimit::Definitions,
            Err(NotRead::TooManyItems) => OverLimit::Items,
            Err(NotRead::Json(e)) => {
                skipped.push((path, format!("not a distilled FHIR package: {}", e)));
                continue;
            }
        };
        skipped.push((path.clone(), format!("{}; install the package again, or delete the file", over.describe())));
        over_limits.push((path, over));
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name).then(a.version.cmp(&b.version)));
    Ok(InstalledScan { packages, skipped, over_limits })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    /// Build a minimal FHIR package archive in memory.
    fn make_tgz(dir: &Path, files: &[(&str, Value)]) -> PathBuf {
        let path = dir.join("test-package.tgz");
        let file = fs::File::create(&path).unwrap();
        let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        {
            let mut builder = tar::Builder::new(encoder);
            for (name, content) in files {
                let text = serde_json::to_vec(content).unwrap();
                let mut header = tar::Header::new_gnu();
                header.set_size(text.len() as u64);
                header.set_mode(0o644);
                header.set_cksum();
                builder
                    .append_data(&mut header, format!("package/{}", name), text.as_slice())
                    .unwrap();
            }
            let mut encoder = builder.into_inner().unwrap();
            encoder.flush().unwrap();
            encoder.finish().unwrap();
        }
        path
    }

    fn sd(url: &str, type_name: &str) -> Value {
        json!({
            "resourceType": "StructureDefinition",
            "url": url,
            "name": type_name,
            "kind": "resource",
            "type": type_name,
            "derivation": "specialization",
            "snapshot": { "element": [
                {"path": type_name, "min": 0, "max": "*"},
                {"path": format!("{}.id", type_name), "min": 0, "max": "1"}
            ]}
        })
    }

    #[test]
    fn reads_a_package_and_keeps_only_structure_definitions() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();

        let tgz = make_tgz(
            &tmp,
            &[
                ("package.json", json!({
                    "name": "acme.fhir.profiles",
                    "version": "1.2.3",
                    "title": "ACME profiles",
                    "fhirVersions": ["4.0.1"]
                })),
                ("StructureDefinition-Patient.json",
                 sd("http://acme.org/StructureDefinition/Patient", "Patient")),
                // Not a StructureDefinition: must be ignored.
                ("ValueSet-genders.json",
                 json!({"resourceType": "ValueSet", "url": "http://acme.org/vs"})),
                // A StructureDefinition without a snapshot: also ignored.
                ("StructureDefinition-NoSnapshot.json", json!({
                    "resourceType": "StructureDefinition",
                    "url": "http://acme.org/StructureDefinition/NoSnapshot",
                    "name": "NoSnapshot", "kind": "resource", "type": "NoSnapshot",
                    "differential": {"element": [{"path": "NoSnapshot"}]}
                })),
            ],
        );

        let pkg = read_package(&tgz).expect("package should read");
        assert_eq!(pkg.name, "acme.fhir.profiles");
        assert_eq!(pkg.version, "1.2.3");
        assert_eq!(pkg.title, "ACME profiles");
        assert_eq!(pkg.fhir_version, "4.0.1");
        assert_eq!(pkg.profiles.len(), 1, "only the Patient definition");
        assert_eq!(pkg.profiles[0].type_name, "Patient");

        fs::remove_dir_all(&tmp).ok();
    }

    /// A packages directory given to the CLI: a `.JSON` in capitals was
    /// passed over, and so was a `.tgz` copied there as downloaded, both
    /// without a word, as if the run had used them.
    #[test]
    fn a_packages_directory_reads_any_case_and_names_every_other_file() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(tmp.join("sub")).unwrap();
        let tgz = make_tgz(
            &tmp,
            &[
                ("package.json", json!({"name": "acme.fhir.profiles", "version": "1.0.0", "fhirVersions": ["4.0.1"]})),
                ("StructureDefinition-Patient.json", sd("http://acme.org/StructureDefinition/Patient", "Patient")),
            ],
        );
        let distilled = serde_json::to_string(&read_package(&tgz).unwrap()).unwrap();
        fs::write(tmp.join("ACME.JSON"), distilled).unwrap();
        fs::write(tmp.join("notes.txt"), "where the packages came from").unwrap();
        fs::write(tmp.join(".DS_Store"), [0u8; 8]).unwrap();

        let scan = scan_installed_from(&tmp).unwrap();
        assert_eq!(scan.packages.len(), 1, "ACME.JSON is read");
        let mut skipped: Vec<(String, String)> = scan
            .skipped
            .iter()
            .map(|(p, why)| (p.file_name().unwrap().to_string_lossy().into_owned(), why.clone()))
            .collect();
        skipped.sort();
        let names: Vec<&str> = skipped.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["notes.txt", "test-package.tgz"], "hidden files and folders are not named");
        assert!(skipped[1].1.contains("FHIR package archive (.tgz)"), "{}", skipped[1].1);
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn rejects_an_archive_without_package_metadata() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let tgz = make_tgz(
            &tmp,
            &[("StructureDefinition-Patient.json",
               sd("http://acme.org/StructureDefinition/Patient", "Patient"))],
        );
        let err = read_package(&tgz).unwrap_err();
        assert!(err.contains("package.json"), "{}", err);
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn rejects_a_package_with_no_usable_definitions() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let tgz = make_tgz(
            &tmp,
            &[("package.json", json!({"name": "empty.pkg", "version": "1.0"}))],
        );
        let err = read_package(&tgz).unwrap_err();
        assert!(err.contains("no StructureDefinition"), "{}", err);
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn value_bombs_are_refused_or_skipped_without_being_built() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let meta = ("package.json", json!({"name": "bomb", "version": "1.0"}));
        let good = ("StructureDefinition-P.json", sd("http://acme.org/StructureDefinition/P", "Patient"));

        // Not a StructureDefinition: skipped however many values it holds.
        let array = ("StructureDefinition-bomb.json", Value::Array(vec![json!(0); MAX_JSON_ITEMS + 10]));
        let tgz = make_tgz(&tmp, &[meta.clone(), good.clone(), array]);
        assert_eq!(read_package(&tgz).unwrap().profiles.len(), 1);

        // A StructureDefinition that would expand to a huge tree.
        let mut big = sd("http://acme.org/StructureDefinition/Big", "Big");
        big["extra"] = Value::Array(vec![json!({}); MAX_JSON_ITEMS + 10]);
        let tgz = make_tgz(&tmp, &[meta.clone(), ("StructureDefinition-Big.json", big)]);
        assert!(read_package(&tgz).unwrap_err().contains("JSON values"));

        // A pattern value that would stay in memory for good.
        let mut fixed = sd("http://acme.org/StructureDefinition/F", "Patient");
        fixed["snapshot"]["element"][1]["patternString"] = json!("x".repeat(MAX_FIXED_BYTES + 1));
        let tgz = make_tgz(&tmp, &[meta, ("StructureDefinition-F.json", fixed)]);
        let err = read_package(&tgz).unwrap_err();
        assert!(err.starts_with("FHIR_PACKAGE_LIMIT:fixed:64:element.pattern: The package was not installed:"), "{err}");
        assert!(err.contains("(element.pattern) is 65539 bytes, and none over 64 KB is kept"), "{err}");
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn stored_names_are_filesystem_safe() {
        assert_eq!(stored_name("hl7.fhir.r4.core", "4.0.1"), "hl7.fhir.r4.core#4.0.1.json");
        assert_eq!(stored_name("a/b", "1:0"), "a_b#1_0.json");
    }

    /// Removing a package whose file was deleted by hand succeeds: there
    /// is nothing left to remove, and the reload after it unlists it.
    #[test]
    fn removing_a_package_already_gone_succeeds() {
        let root = std::env::temp_dir().join(format!("bl-pkg-rm-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join(stored_name("acme.ig", "1.0.0"));
        std::fs::write(&file, b"{}").unwrap();
        assert!(remove_from(&root, "acme.ig", "1.0.0").is_ok());
        assert!(!file.exists());
        assert!(remove_from(&root, "acme.ig", "1.0.0").is_ok(), "already gone");
        std::fs::remove_dir_all(&root).ok();
    }

    /// A 1 MB archive of definitions with 64 MB URLs used to install, and
    /// wrote a distilled index of 1 GB that every start read whole: 2.1 GB
    /// of memory for as long as the package stayed installed. A text over
    /// the limit now refuses the package, whichever field it is in; a short
    /// description, only ever shown in messages, is cut instead.
    #[test]
    fn a_definition_with_a_text_over_the_limit_is_refused() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let meta = ("package.json", json!({"name": "long.texts", "version": "1.0", "fhirVersions": ["4.0.1"]}));
        let long = "a".repeat(MAX_TEXT_BYTES + 1);

        // A URL of 1 MB, a few of them in a small archive.
        let huge_url = |i: usize| sd(&format!("http://acme.org/{i}/{}", "u".repeat(1 << 20)), "Patient");
        let tgz = make_tgz(&tmp, &[meta.clone(), ("A.json", huge_url(0)), ("B.json", huge_url(1)), ("C.json", huge_url(2))]);
        assert!(fs::metadata(&tgz).unwrap().len() < 64 * 1024, "the archive is small");
        let err = read_package(&tgz).unwrap_err();
        assert!(err.starts_with("FHIR_PACKAGE_LIMIT:text:4:url: The package was not installed:"), "{err}");
        assert!(err.contains("one of its texts (url) is 1 MB") && err.contains("package/A.json"), "{err}");

        // Each other text kept, one at a time.
        let base = sd("http://acme.org/StructureDefinition/P", "Patient");
        let cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
            ("name", Box::new(|v: &mut Value| v["name"] = json!(long))),
            ("version", Box::new(|v: &mut Value| v["version"] = json!(long))),
            ("type", Box::new(|v: &mut Value| v["type"] = json!(long))),
            ("baseDefinition", Box::new(|v: &mut Value| v["baseDefinition"] = json!(long))),
            ("fhirVersion", Box::new(|v: &mut Value| v["fhirVersion"] = json!(long))),
            ("element.path", Box::new(|v: &mut Value| v["snapshot"]["element"][1]["path"] = json!(long))),
            ("element.sliceName", Box::new(|v: &mut Value| v["snapshot"]["element"][1]["sliceName"] = json!(long))),
            ("element.base.max", Box::new(|v: &mut Value| v["snapshot"]["element"][1]["base"] = json!({"max": long}))),
            ("element.type.code", Box::new(|v: &mut Value| v["snapshot"]["element"][1]["type"] = json!([{"code": long}]))),
            (
                "element.type.targetProfile",
                Box::new(|v: &mut Value| {
                    v["snapshot"]["element"][1]["type"] = json!([{"code": "Reference", "targetProfile": [long]}])
                }),
            ),
            (
                "element.binding.valueSet",
                Box::new(|v: &mut Value| {
                    v["snapshot"]["element"][1]["binding"] = json!({"strength": "required", "valueSet": long})
                }),
            ),
        ];
        for (field, set) in cases {
            let mut definition = base.clone();
            set(&mut definition);
            let tgz = make_tgz(&tmp, &[meta.clone(), ("P.json", definition)]);
            let err = read_package(&tgz).unwrap_err();
            assert!(err.starts_with(&format!("FHIR_PACKAGE_LIMIT:text:4:{field}: ")), "{field}: {err}");
        }
        for (key, field) in [("name", "package.json name"), ("version", "package.json version")] {
            let mut meta = meta.1.clone();
            meta[key] = json!(long);
            let tgz = make_tgz(&tmp, &[("package.json", meta), ("P.json", base.clone())]);
            let err = read_package(&tgz).unwrap_err();
            assert!(err.starts_with(&format!("FHIR_PACKAGE_LIMIT:text:4:{field}: ")), "{field}: {err}");
        }

        // At the limit a text is kept whole; a longer short description or
        // package title is cut, and the package installs.
        let mut definition = base.clone();
        definition["url"] = json!("u".repeat(MAX_TEXT_BYTES));
        definition["snapshot"]["element"][1]["short"] = json!("é".repeat(MAX_TEXT_BYTES));
        let mut titled = meta.1.clone();
        titled["title"] = json!("t".repeat(3 * MAX_TEXT_BYTES));
        let pkg = read_package(&make_tgz(&tmp, &[("package.json", titled), ("P.json", definition)])).unwrap();
        assert_eq!(pkg.profiles[0].url.len(), MAX_TEXT_BYTES);
        let short = &pkg.profiles[0].elements[1].short;
        assert!(short.len() <= MAX_TEXT_BYTES && short.len() > MAX_TEXT_BYTES - 8, "{}", short.len());
        assert!(short.starts_with("éé") && short.ends_with('…'));
        assert!(pkg.title.len() <= MAX_TEXT_BYTES && pkg.title.ends_with('…'));
        fs::remove_dir_all(&tmp).ok();
    }

    /// Texts within the limit can still add up: definitions whose index
    /// would come to more than 32 MB, or hold more than 500 000 items,
    /// refuse the package as well.
    #[test]
    fn a_package_whose_index_would_be_too_large_is_refused() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let meta = ("package.json", json!({"name": "big.index", "version": "1.0", "fhirVersions": ["4.0.1"]}));

        // Nine definitions of 1000 elements, each with a short description
        // as long as is kept: 37 MB of index from an archive of a few KB.
        let short = "s".repeat(MAX_TEXT_BYTES);
        let wide = |i: usize| {
            let mut definition = sd(&format!("http://acme.org/StructureDefinition/W{i}"), "Patient");
            let elements: Vec<Value> = (0..1000)
                .map(|n| json!({"path": format!("Patient.e{n}"), "short": short}))
                .collect();
            definition["snapshot"]["element"] = Value::Array(elements);
            (format!("W{i}.json"), definition)
        };
        let files: Vec<(String, Value)> = (0..9).map(wide).collect();
        let mut entries: Vec<(&str, Value)> = vec![meta.clone()];
        entries.extend(files.iter().map(|(n, v)| (n.as_str(), v.clone())));
        let err = read_package(&make_tgz(&tmp, &entries)).unwrap_err();
        assert!(err.starts_with("FHIR_PACKAGE_LIMIT:bytes:32: The package was not installed:"), "{err}");
        assert!(err.contains("more than 32 MB"), "{err}");

        // Two definitions with 260 000 one-letter type codes each: 7 MB of
        // index, but over 500 000 items, each tens of bytes in memory.
        let typed = |i: usize| {
            let mut definition = sd(&format!("http://acme.org/StructureDefinition/T{i}"), "Patient");
            definition["snapshot"]["element"][1]["type"] = Value::Array(vec![json!({"code": "a"}); 260_000]);
            (format!("T{i}.json"), definition)
        };
        let files: Vec<(String, Value)> = (0..2).map(typed).collect();
        let mut entries: Vec<(&str, Value)> = vec![meta];
        entries.extend(files.iter().map(|(n, v)| (n.as_str(), v.clone())));
        let err = read_package(&make_tgz(&tmp, &entries)).unwrap_err();
        assert!(err.starts_with("FHIR_PACKAGE_LIMIT:items:500000: The package was not installed:"), "{err}");

        // More definitions than 50 000, each as small as one can be.
        let mut entries: Vec<(String, Value)> = vec![(
            "package.json".into(),
            json!({"name": "many.definitions", "version": "1.0", "fhirVersions": ["4.0.1"]}),
        )];
        entries.extend((0..=MAX_INDEX_DEFINITIONS).map(|i| {
            let definition = json!({"resourceType": "StructureDefinition", "url": format!("u{i}"),
                "snapshot": {"element": [{"path": "P"}]}});
            (format!("D{i}.json"), definition)
        }));
        let entries: Vec<(&str, Value)> = entries.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
        let err = read_package(&make_tgz(&tmp, &entries)).unwrap_err();
        assert!(err.starts_with("FHIR_PACKAGE_LIMIT:definitions:50000: The package was not installed:"), "{err}");
        fs::remove_dir_all(&tmp).ok();
    }

    /// A distilled package over the limits, installed before they were
    /// enforced or put in the folder by hand, is not loaded: a large one is
    /// not even read. The others load, and the registry names what it left
    /// out.
    #[test]
    fn a_distilled_package_over_the_limits_is_not_loaded() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        // Written the way an earlier version, or a hand, could write it.
        let distilled = |name: &str, url: &str, elements: usize, short: &str| {
            let mut definition = sd("http://acme.org/StructureDefinition/X", "Patient");
            definition["snapshot"]["element"] = Value::Array(
                (0..elements).map(|n| json!({"path": format!("Patient.e{n}"), "short": short})).collect(),
            );
            let mut profile = from_structure_definition(&definition).unwrap().unwrap();
            profile.url = url.into();
            serde_json::to_vec(&ProfilePackage {
                name: name.into(),
                version: "1.0".into(),
                title: String::new(),
                fhir_version: "4.0.1".into(),
                profiles: vec![profile],
            })
            .unwrap()
        };
        // 34 MB, every text within the limit.
        let big = distilled("big", "http://acme.org/StructureDefinition/Big", 8800, &"s".repeat(4000));
        assert!(big.len() as u64 > MAX_INDEX_BYTES);
        fs::write(tmp.join("big#1.0.json"), big).unwrap();
        // Small, with a URL over the limit.
        let long_url = format!("http://acme.org/{}", "u".repeat(MAX_TEXT_BYTES));
        fs::write(tmp.join("long#1.0.json"), distilled("long", &long_url, 2, "")).unwrap();
        fs::write(tmp.join("fine#1.0.json"), distilled("fine", "http://acme.org/StructureDefinition/Fine", 2, "")).unwrap();

        let scan = scan_installed_from(&tmp).unwrap();
        let names: Vec<&str> = scan.packages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["fine"]);
        let mut over: Vec<(String, OverLimit)> = scan
            .over_limits
            .iter()
            .map(|(p, o)| (p.file_name().unwrap().to_string_lossy().into_owned(), o.clone()))
            .collect();
        over.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(over[0], ("big#1.0.json".into(), OverLimit::Bytes));
        assert_eq!(over[1].0, "long#1.0.json");
        assert_eq!(over[1].1.field(), Some("url"));
        let reasons: Vec<&str> = scan.skipped.iter().map(|(_, why)| why.as_str()).collect();
        assert!(reasons.iter().any(|r| r.starts_with("34 MB, more than the 32 MB a distilled package may take")), "{reasons:?}");
        assert!(reasons.iter().any(|r| r.starts_with("one of its texts (url) is 4112 bytes")), "{reasons:?}");

        // The registry loads the rest and says what it left out.
        let registry = super::super::ProfileRegistry::new();
        registry.reload_from(Some(&tmp)).unwrap();
        let loaded: Vec<String> = registry.packages().iter().filter(|p| !p.builtin).map(|p| p.name.clone()).collect();
        assert_eq!(loaded, ["fine"]);
        let mut left_out: Vec<(String, &str, u64, Option<&str>)> =
            registry.not_loaded().into_iter().map(|n| (n.file, n.kind, n.limit, n.field)).collect();
        left_out.sort();
        assert_eq!(
            left_out,
            [("big#1.0.json".to_string(), "bytes", 32, None), ("long#1.0.json".to_string(), "text", 4, Some("url"))]
        );
        fs::remove_dir_all(&tmp).ok();
    }

    /// A distilled file is held to the definition and item limits as it is
    /// read, not once all of it is in memory: 32 MB of one-letter type
    /// codes, of `{"path":"a"}` elements or of `[]` in a fixed value took
    /// 400 to 750 MB before it was refused, and 32 MB of definitions
    /// without elements loaded at 600 MB. Each is now read no further than
    /// the first one past a limit: what comes after it, here text that is
    /// no JSON at all, is never reached.
    #[test]
    fn a_distilled_file_past_the_definition_or_item_limit_is_read_no_further() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let head = r#"{"name":"many","version":"1.0","profiles":[{"url":"http://acme.org/M","name":"M","kind":"resource","type":"Patient","elements":["#;
        let repeated = |prefix: &str, item: &str, n: usize| {
            let mut text = format!("{head}{prefix}");
            text.push_str(&vec![item; n].join(","));
            // Not JSON: a reader that got this far would call the file corrupt.
            text.push_str(",\u{1}garbage");
            text
        };
        let n = MAX_INDEX_ITEMS + 1;
        // Type codes of one element (which counts as an item too, once read).
        fs::write(tmp.join("types#1.0.json"), repeated(r#"{"path":"Patient","types":["#, r#""a""#, n)).unwrap();
        // Elements.
        fs::write(tmp.join("elements#1.0.json"), repeated("", r#"{"path":"a"}"#, n)).unwrap();
        // The parts of a fixed value, and of a pattern holding numbers.
        fs::write(tmp.join("fixed#1.0.json"), repeated(r#"{"path":"Patient","fixed":["#, "[]", n)).unwrap();
        fs::write(tmp.join("pattern#1.0.json"), repeated(r#"{"path":"Patient","pattern":{"a":["#, "1.5", n)).unwrap();
        // Definitions, without elements.
        let mut definitions = r#"{"name":"many","version":"1.0","profiles":["#.to_string();
        definitions.push_str(
            &(0..=MAX_INDEX_DEFINITIONS)
                .map(|i| format!(r#"{{"url":"http://acme.org/{i}","name":"","kind":"","type":"","elements":[]}}"#))
                .collect::<Vec<_>>()
                .join(","),
        );
        definitions.push_str(",\u{1}garbage");
        fs::write(tmp.join("definitions#1.0.json"), definitions).unwrap();

        let scan = scan_installed_from(&tmp).unwrap();
        assert!(scan.packages.is_empty());
        let mut over: Vec<(String, OverLimit)> = scan
            .over_limits
            .iter()
            .map(|(p, o)| (p.file_name().unwrap().to_string_lossy().into_owned(), o.clone()))
            .collect();
        over.sort_by(|a, b| a.0.cmp(&b.0));
        let files: Vec<&str> = over.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(
            files,
            ["definitions#1.0.json", "elements#1.0.json", "fixed#1.0.json", "pattern#1.0.json", "types#1.0.json"]
        );
        assert_eq!(over[0].1, OverLimit::Definitions);
        assert!(over[1..].iter().all(|(_, o)| *o == OverLimit::Items), "{over:?}");
        for (path, why) in &scan.skipped {
            if path.ends_with("definitions#1.0.json") {
                assert!(why.starts_with("it holds more than 50000 StructureDefinitions"), "{why}");
            } else {
                assert!(why.contains("more than 500000 elements, element types"), "{why}");
            }
        }

        // At the limit, the same files load.
        fs::remove_dir_all(&tmp).ok();
        fs::create_dir_all(&tmp).unwrap();
        let whole = |prefix: &str, item: &str, n: usize, end: &str| {
            format!("{head}{prefix}{}{end}", vec![item; n].join(","))
        };
        // The element counts too: one element and MAX_INDEX_ITEMS - 1 codes.
        let at_limit = whole(r#"{"path":"Patient","types":["#, r#""a""#, MAX_INDEX_ITEMS - 1, "]}]}]}");
        fs::write(tmp.join("types#1.0.json"), at_limit).unwrap();
        let scan = scan_installed_from(&tmp).unwrap();
        assert!(scan.skipped.is_empty(), "{:?}", scan.skipped);
        assert_eq!(scan.packages[0].profiles[0].item_count(), MAX_INDEX_ITEMS);
        fs::remove_dir_all(&tmp).ok();
    }

    /// Counted as it is read, a distilled package holds what serde_json
    /// would have built, and as many items as [`Profile::item_count`]
    /// counts: a package that installs loads, whatever its fixed values
    /// hold (decimals, large numbers, nested objects, nulls).
    #[test]
    fn reading_within_the_item_limit_builds_the_same_package() {
        let mut definition = sd("http://acme.org/StructureDefinition/V", "Observation");
        definition["snapshot"]["element"][1]["fixedQuantity"] =
            json!({"value": 1.50, "big": 123456789012345678901234567890u128, "neg": -3, "unit": "mg", "nothing": null});
        definition["snapshot"]["element"][1]["patternCodeableConcept"] =
            json!({"coding": [{"system": "http://loinc.org", "code": "1234-5"}, {}], "text": "", "flags": [true, false, 0.0]});
        definition["snapshot"]["element"][1]["type"] =
            json!([{"code": "Reference", "targetProfile": ["http://a/1", "http://a/2"]}, {"code": "string"}]);
        let profile = from_structure_definition(&definition).unwrap().unwrap();
        let package = ProfilePackage {
            name: "values".into(),
            version: "1.0".into(),
            title: String::new(),
            fhir_version: "4.0.1".into(),
            profiles: vec![profile],
        };
        let json = serde_json::to_vec(&package).unwrap();
        let items = package.profiles[0].item_count();
        let read = ProfilePackage::from_json_within(&json, MAX_INDEX_DEFINITIONS, items).expect("exactly at its count");
        assert_eq!(serde_json::to_string(&read).unwrap(), String::from_utf8(json.clone()).unwrap());
        assert_eq!(read.profiles[0].elements[1].fixed, package.profiles[0].elements[1].fixed);
        assert!(matches!(ProfilePackage::from_json_within(&json, MAX_INDEX_DEFINITIONS, items - 1), Err(NotRead::TooManyItems)));
        // Not JSON is said to be so.
        assert!(matches!(ProfilePackage::from_json_within(b"{\"name\":", MAX_INDEX_DEFINITIONS, items), Err(NotRead::Json(_))));
    }

    /// A short description or a package title over 4 KB is cut when a
    /// package is installed; a distilled file holding a longer one (from an
    /// earlier version, or written by hand) loads with it cut, as an
    /// install would have, rather than not at all. A fixed value over
    /// 64 KB refuses an install, and leaves such a file out of the load.
    #[test]
    fn a_distilled_package_loads_with_long_descriptions_cut_and_not_with_a_large_fixed_value() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let write = |file: &str, change: &dyn Fn(&mut ProfilePackage)| {
            let profile = from_structure_definition(&sd("http://acme.org/StructureDefinition/X", "Patient"))
                .unwrap()
                .unwrap();
            let mut package = ProfilePackage {
                name: file.into(),
                version: "1.0".into(),
                title: String::new(),
                fhir_version: "4.0.1".into(),
                profiles: vec![profile],
            };
            change(&mut package);
            fs::write(tmp.join(format!("{file}#1.0.json")), serde_json::to_vec(&package).unwrap()).unwrap();
        };
        write("short", &|p| p.profiles[0].elements[1].short = "s".repeat(5000));
        write("title", &|p| p.title = "t".repeat(5000));
        write("fixed", &|p| p.profiles[0].elements[1].fixed = Some(json!("f".repeat(MAX_FIXED_BYTES))));

        let scan = scan_installed_from(&tmp).unwrap();
        let names: Vec<&str> = scan.packages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["short", "title"]);
        let short = &scan.packages[0].profiles[0].elements[1].short;
        assert!(short.len() <= MAX_TEXT_BYTES && short.ends_with('…'), "{}", short.len());
        let title = &scan.packages[1].title;
        assert!(title.len() <= MAX_TEXT_BYTES && title.ends_with('…'), "{}", title.len());
        assert_eq!(scan.over_limits.len(), 1);
        assert_eq!(scan.over_limits[0].0.file_name().unwrap(), "fixed#1.0.json");
        assert_eq!(scan.over_limits[0].1.kind(), "fixed");
        assert_eq!(scan.over_limits[0].1.field(), Some("element.fixed"));
        assert!(
            scan.skipped[0].1.starts_with("one of its fixed values or patterns (element.fixed) is 65538 bytes"),
            "{}",
            scan.skipped[0].1
        );

        let registry = super::super::ProfileRegistry::new();
        registry.reload_from(Some(&tmp)).unwrap();
        let left_out: Vec<(String, &str, u64, Option<&str>)> =
            registry.not_loaded().into_iter().map(|n| (n.file, n.kind, n.limit, n.field)).collect();
        assert_eq!(left_out, [("fixed#1.0.json".to_string(), "fixed", 64, Some("element.fixed"))]);
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn the_built_in_core_decodes_and_carries_the_base_definitions() {
        let core = builtin().expect("embedded core decodes");
        assert_eq!(core.name, "hl7.fhir.r4.core");
        assert_eq!(core.version, "4.0.1");
        assert_eq!(core.fhir_version, "4.0.1");
        assert!(core.profiles.len() > 500, "{} profiles", core.profiles.len());
        // Far within the limits on what is kept from a package.
        assert_eq!(over_limits(&core), None);
        assert!(json_len(&core) < MAX_INDEX_BYTES / 8, "{} bytes", json_len(&core));
        let items: usize = core.profiles.iter().map(Profile::item_count).sum();
        assert!(items < MAX_INDEX_ITEMS / 8, "{items} items");
        // Read as a distilled file is, it holds the same, counted the same.
        let mut json = Vec::new();
        flate2::read::GzDecoder::new(BUILTIN_CORE).read_to_end(&mut json).unwrap();
        let definitions = core.profiles.len();
        assert!(definitions < MAX_INDEX_DEFINITIONS / 8, "{definitions} definitions");
        let read = ProfilePackage::from_json_within(&json, definitions, items).expect("within its own counts");
        assert_eq!(serde_json::to_string(&read).unwrap(), serde_json::to_string(&core).unwrap());
        assert!(matches!(ProfilePackage::from_json_within(&json, definitions, items - 1), Err(NotRead::TooManyItems)));
        assert!(matches!(
            ProfilePackage::from_json_within(&json, definitions - 1, items),
            Err(NotRead::TooManyDefinitions)
        ));
        let mut index = super::super::model::ProfileIndex::default();
        index.add_builtin(core);
        for t in ["Patient", "Observation", "Bundle", "MessageHeader", "Quantity", "Reference"] {
            assert!(index.base_for_type(t).is_some(), "{t} missing from the built-in core");
        }
        assert!(index.packages()[0].builtin);
    }

    #[test]
    fn an_oversized_entry_refuses_the_package_even_outside_package_dir() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("bomb.tgz");
        let encoder = flate2::write::GzEncoder::new(fs::File::create(&path).unwrap(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(encoder);
        let size = MAX_ENTRY_BYTES + 1;
        let mut header = tar::Header::new_gnu();
        header.set_size(size);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "examples/huge.txt", std::io::Read::take(std::io::repeat(b' '), size))
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();
        let err = read_package(&path).unwrap_err();
        assert!(err.contains("not accepted"), "{err}");
        let _ = fs::remove_dir_all(&tmp);
    }

    /// The header of a GNU long-name (`L`) or PAX (`x`) entry declaring
    /// `size` bytes.
    fn extension_header(kind: u8, size: u64) -> Vec<u8> {
        let mut header = tar::Header::new_gnu();
        header.set_path(if kind == b'x' { "PaxHeaders/x" } else { "././@LongLink" }).unwrap();
        header.set_size(size);
        header.set_mode(0o644);
        header.set_entry_type(tar::EntryType::new(kind));
        header.set_cksum();
        header.as_bytes().to_vec()
    }

    /// Gives `head` and then zeros, as many as are asked for, counting what
    /// was taken. Past `limit` it fails, so a reader that went on into the
    /// declared size fails rather than filling the memory.
    struct Endless {
        head: std::io::Cursor<Vec<u8>>,
        taken: Rc<Cell<u64>>,
        limit: u64,
    }

    impl Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.taken.get() >= self.limit {
                return Err(std::io::Error::other("read on into the declared size"));
            }
            let n = match self.head.read(buf)? {
                0 => {
                    let n = buf.len().min((self.limit - self.taken.get()) as usize);
                    buf[..n].fill(0);
                    n
                }
                n => n,
            };
            self.taken.set(self.taken.get() + n as u64);
            Ok(n)
        }
    }

    /// A long-name or PAX entry declaring gigabytes is refused from its
    /// header, before tar reads any of it. tar reads such an entry whole
    /// before handing over the entry it describes: a 3 MB package of
    /// zeros declaring a 3 GB long name took 6 GB of memory, and a 512 MB
    /// PAX header installed after taking 750 MB.
    #[test]
    fn long_name_and_pax_entries_declaring_gigabytes_are_refused_unread() {
        for (kind, size, what) in [
            (b'L', 3u64 << 30, "long name entry of 3072 MB"),
            (b'x', 512 << 20, "PAX header entry of 512 MB"),
            (b'L', MAX_EXTENSION_BYTES + 1, "long name entry of 65537 bytes"),
        ] {
            let tar_stream = Endless {
                head: std::io::Cursor::new(extension_header(kind, size)),
                taken: Rc::new(Cell::new(0)),
                limit: 256 << 20,
            };
            let gz = flate2::read::GzEncoder::new(tar_stream, flate2::Compression::fast());
            let started = std::time::Instant::now();
            // With 1 MB to decompress at most, reading the entry would stop
            // with another error: this one comes from its header alone.
            let err = read_package_from(gz, Path::new("bomb.tgz"), 1 << 20).unwrap_err();
            assert!(err.contains(what) && err.contains("over 64 KB is not accepted"), "{err}");
            assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
        }
    }

    /// The same from a file: a small package whose long name declares 3 GB.
    #[test]
    fn a_package_file_with_a_huge_long_name_is_refused_at_once() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("L3g.tgz");
        let mut gz = flate2::write::GzEncoder::new(fs::File::create(&path).unwrap(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, &extension_header(b'L', 3 << 30)).unwrap();
        std::io::Write::write_all(&mut gz, &vec![0u8; 1 << 20]).unwrap();
        gz.finish().unwrap();
        let err = read_package(&path).unwrap_err();
        assert!(err.contains("long name entry of 3072 MB"), "{err}");
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Long names written either way still name the files they describe:
    /// GNU tar's `L` entries, and the PAX `path` that npm writes.
    #[test]
    fn long_file_names_still_reach_their_files() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("long.tgz");
        let gz = flate2::write::GzEncoder::new(fs::File::create(&path).unwrap(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(gz);
        let add = |builder: &mut tar::Builder<_>, name: &str, content: &Value| {
            let text = serde_json::to_vec(content).unwrap();
            let mut header = tar::Header::new_gnu();
            header.set_size(text.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            // Over 100 bytes: the builder writes a GNU long-name entry.
            builder.append_data(&mut header, name, text.as_slice()).unwrap();
        };
        add(&mut builder, "package/package.json", &json!({"name": "long.names", "version": "1.0"}));
        let gnu_name = format!("package/StructureDefinition-{}.json", "g".repeat(120));
        add(&mut builder, &gnu_name, &sd("http://acme.org/StructureDefinition/G", "Patient"));

        // A PAX header giving the next entry its path, as npm writes one.
        let pax_name = format!("package/StructureDefinition-{}.json", "p".repeat(120));
        let record = |key: &str, value: &str| {
            let body = format!(" {key}={value}\n");
            let mut len = body.len() + 1;
            while format!("{len}{body}").len() != len {
                len += 1;
            }
            format!("{len}{body}")
        };
        let text = serde_json::to_vec(&sd("http://acme.org/StructureDefinition/P", "Observation")).unwrap();
        let pax_body = format!("{}{}", record("path", &pax_name), record("size", &text.len().to_string()));
        let mut pax = tar::Header::new_ustar();
        pax.set_path("PaxHeaders/p.json").unwrap();
        pax.set_size(pax_body.len() as u64);
        pax.set_entry_type(tar::EntryType::XHeader);
        pax.set_mode(0o644);
        pax.set_cksum();
        builder.append(&pax, pax_body.as_bytes()).unwrap();
        let mut header = tar::Header::new_ustar();
        header.set_path("package/truncated-name").unwrap();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append(&header, text.as_slice()).unwrap();
        builder.into_inner().unwrap().finish().unwrap();

        let pkg = read_package(&path).unwrap();
        let mut urls: Vec<&str> = pkg.profiles.iter().map(|p| p.url.as_str()).collect();
        urls.sort();
        assert_eq!(urls, ["http://acme.org/StructureDefinition/G", "http://acme.org/StructureDefinition/P"]);
        let _ = fs::remove_dir_all(&tmp);
    }

    /// No more than the limit is decompressed in all, whatever tar reads
    /// past the checks on each entry.
    #[test]
    fn decompression_stops_at_the_stream_limit() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let tgz = make_tgz(
            &tmp,
            &[
                ("package.json", json!({"name": "capped", "version": "1.0"})),
                ("StructureDefinition-P.json", sd("http://acme.org/StructureDefinition/P", "Patient")),
            ],
        );
        let open = || fs::File::open(&tgz).unwrap();
        assert_eq!(read_package_from(open(), &tgz, MAX_STREAM_BYTES).unwrap().profiles.len(), 1);
        let err = read_package_from(open(), &tgz, 1024).unwrap_err();
        assert!(err.contains("unpacks to more than"), "{err}");

        // The reader itself: up to the limit, and an error one byte past it.
        let over = Rc::new(Cell::new(false));
        let mut exact = Capped { inner: &b"abcdef"[..], left: 6, over: over.clone() };
        let mut all = Vec::new();
        assert_eq!(exact.read_to_end(&mut all).unwrap(), 6);
        assert!(!over.get());
        let mut short = Capped { inner: &b"abcdef"[..], left: 5, over: over.clone() };
        assert!(short.read_to_end(&mut Vec::new()).is_err());
        assert!(over.get());
        let _ = fs::remove_dir_all(&tmp);
    }

    /// A PAX size that disagrees with the entry's own header is refused:
    /// tools reading by one or by the other would see different files.
    #[test]
    fn a_pax_size_that_disagrees_with_the_header_is_refused() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("pax-size.tgz");
        let gz = flate2::write::GzEncoder::new(fs::File::create(&path).unwrap(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(gz);
        let body = "12 size=999\n";
        let mut pax = tar::Header::new_ustar();
        pax.set_path("PaxHeaders/x").unwrap();
        pax.set_size(body.len() as u64);
        pax.set_entry_type(tar::EntryType::XHeader);
        pax.set_cksum();
        builder.append(&pax, body.as_bytes()).unwrap();
        let mut header = tar::Header::new_ustar();
        header.set_path("package/package.json").unwrap();
        header.set_size(2);
        header.set_cksum();
        builder.append(&header, &b"{}"[..]).unwrap();
        builder.into_inner().unwrap().finish().unwrap();
        let err = read_package(&path).unwrap_err();
        assert!(err.contains("another size"), "{err}");
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Only a regular file of sensible size is read as a package. A named
    /// pipe waited for a writer forever; a device would be read until the
    /// memory ran out.
    #[cfg(unix)]
    #[test]
    fn a_named_pipe_or_a_huge_file_is_not_read_as_a_package() {
        let tmp = std::env::temp_dir().join(format!("bl-pkg-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let fifo = tmp.join("pipe.tgz");
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        // On a thread, so a read that blocks fails the test instead of
        // hanging it.
        let (tx, rx) = std::sync::mpsc::channel();
        let (pipe, dir) = (fifo.clone(), tmp.clone());
        std::thread::spawn(move || {
            tx.send((install(&pipe).map(|_| ()), read_package(&dir).map(|_| ()))).ok();
        });
        let (from_pipe, from_dir) = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("reading a named pipe as a package never ended");
        let err = from_pipe.unwrap_err();
        assert!(err.contains("is not a file (a folder, a device or a named pipe)"), "{err}");
        assert!(from_dir.unwrap_err().contains("is not a file"));
        for dev in ["/dev/zero", "/dev/urandom"] {
            if Path::new(dev).exists() {
                assert!(read_package(Path::new(dev)).unwrap_err().contains("is not a file"), "{dev}");
            }
        }

        // Sparse: refused from its size, nothing read.
        let big = tmp.join("big.tgz");
        fs::File::create(&big).unwrap().set_len(MAX_PACKAGE_FILE_BYTES + 1).unwrap();
        let err = read_package(&big).unwrap_err();
        assert!(err.contains("a package file over 256 MB is not accepted"), "{err}");
        let _ = fs::remove_dir_all(&tmp);
    }
}

