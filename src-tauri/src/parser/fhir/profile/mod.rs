//! FHIR profile validation.
//!
//! Conformance against a StructureDefinition, driven by FHIR NPM packages
//! the user installs. The official HL7 validator is a Java tool; requiring
//! a JRE would undo the point of an offline desktop app, so the checks it
//! performs structurally are implemented here in Rust instead.
//!
//! - [`package`] reads a `.tgz` and distils its StructureDefinitions.
//! - [`model`] is the reduced definition the validator works from.
//! - [`validate`] walks a resource against a profile.
//!
//! Terminology is deliberately out of scope: a `required` binding needs the
//! ValueSet expanded, which means shipping the terminology packages or
//! calling a server. Bindings are left unchecked rather than half-checked.

pub mod model;
pub mod package;
pub mod validate;

use std::sync::RwLock;

use serde::Serialize;
use serde_json::Value;

use crate::parser::fhir::{FhirFormat, FhirValidationIssue};
use model::ProfileIndex;

/// Installed packages, loaded once and shared across commands.
pub struct ProfileRegistry {
    index: RwLock<ProfileIndex>,
    /// Distilled packages in the folder that were not loaded because they
    /// go past a limit on what is kept from a package.
    not_loaded: RwLock<Vec<NotLoaded>>,
}

/// A distilled package left out because it goes past a limit on what is
/// kept from a package, so the window can say which and why.
#[derive(Debug, Clone, Serialize)]
pub struct NotLoaded {
    /// Its file name in the packages folder.
    pub file: String,
    /// `bytes`, `items`, `text` or `fixed`: see [`package::OverLimit`].
    pub kind: &'static str,
    /// The limit it goes past: MB, items or KB.
    pub limit: u64,
    /// For a text or a fixed value, where it is (`url`, `element.path`,
    /// `element.fixed`…).
    pub field: Option<&'static str>,
}

/// What the frontend shows in the package manager.
#[derive(Debug, Clone, Serialize)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub title: String,
    pub fhir_version: String,
    pub profile_count: usize,
    /// Carried by the binary: listed, used, not removable.
    pub builtin: bool,
}

impl ProfileRegistry {
    pub fn new() -> Self {
        Self {
            index: RwLock::new(ProfileIndex::default()),
            not_loaded: RwLock::new(Vec::new()),
        }
    }

    /// Rebuild the index: the core package the binary carries, then what
    /// is installed on disk. Conformance against the base R4 definitions
    /// therefore works on a fresh install, offline, with nothing to
    /// download; installed packages add to it or supersede it by version.
    pub fn reload(&self) -> Result<usize, String> {
        self.reload_from(None)
    }

    /// As [`reload`](Self::reload), reading installed packages from `root`
    /// instead of the config directory when one is given.
    pub fn reload_from(&self, root: Option<&std::path::Path>) -> Result<usize, String> {
        let mut index = ProfileIndex::default();
        if let Some(core) = package::builtin() {
            index.add_builtin(core);
        }
        let root = root.map(std::path::Path::to_path_buf).or_else(package::packages_root);
        // A folder that cannot be read (not made yet) holds no package.
        let scan = root.and_then(|dir| package::scan_installed_from(&dir).ok());
        let (installed, over_limits) = scan.map(|s| (s.packages, s.over_limits)).unwrap_or_default();
        for package in installed {
            index.add_package(package);
        }
        let not_loaded = over_limits
            .into_iter()
            .map(|(path, over)| NotLoaded {
                file: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                kind: over.kind(),
                limit: over.limit(),
                field: over.field(),
            })
            .collect();
        let count = index.profile_count();
        *self.index.write().map_err(|e| e.to_string())? = index;
        *self.not_loaded.write().map_err(|e| e.to_string())? = not_loaded;
        Ok(count)
    }

    /// The distilled packages the last load left out for going past a
    /// limit on what is kept from a package.
    pub fn not_loaded(&self) -> Vec<NotLoaded> {
        self.not_loaded.read().map(|n| n.clone()).unwrap_or_default()
    }

    pub fn packages(&self) -> Vec<PackageInfo> {
        let Ok(index) = self.index.read() else {
            return vec![];
        };
        index
            .packages()
            .iter()
            .map(|p| PackageInfo {
                name: p.name.clone(),
                version: p.version.clone(),
                title: p.title.clone(),
                fhir_version: p.fhir_version.clone(),
                profile_count: p.profile_count,
                builtin: p.builtin,
            })
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.index.read().map(|i| i.is_empty()).unwrap_or(true)
    }

    /// Validate against the base definition of the resource's type plus any
    /// profile it declares. `None` when nothing applicable is installed.
    pub fn validate(&self, resource: &Value) -> Option<Vec<FhirValidationIssue>> {
        let index = self.index.read().ok()?;
        if index.is_empty() {
            return None;
        }
        validate::validate_declared(resource, &index)
    }

    /// As [`validate`](Self::validate) for a resource read from `format`,
    /// with whether any definition was applied (see
    /// [`validate::validate_declared_status`]): `(issues, false)` for a
    /// resource whose only findings are profiles declared but not installed.
    pub fn validate_with_status(
        &self,
        resource: &Value,
        format: &FhirFormat,
    ) -> (Vec<FhirValidationIssue>, bool) {
        let Ok(index) = self.index.read() else {
            return (vec![], false);
        };
        if index.is_empty() {
            return (vec![], false);
        }
        validate::validate_declared_status(resource, &index, format).unwrap_or((vec![], false))
    }
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self::new()
    }
}
