//! Compiling the guide's FHIR paths.
//!
//! The FHIR Attribute column holds paths in the guide's own notation:
//!
//! - `identifier[2].type.coding.code`: `[n]` names an instance;
//! - `component[each].code`, `line[1-3]`: every instance, a range;
//! - `assigner(Organization)`: a Reference to a resource the row creates;
//!   `diagnosis.condition(Condition.code)`: and a path inside it;
//! - `[2].given` (data type maps): the second instance of the element the
//!   data type is mapped to;
//! - `$value`, `$this`.
//!
//! Each path is parsed, then resolved step by step against FHIR R4
//! ([`crate::r4`]): every element must exist, a choice element must name a
//! type R4 allows (`valueSampedData` does not), and a Reference target must
//! be a resource. The result carries the type and repetition of every step,
//! so the converter needs no FHIR model of its own to write it.

use crate::model::{Index, Path, RefTarget, Step};
use crate::r4::{At, R4};

#[derive(Debug, Clone, PartialEq)]
pub struct RawPath {
    pub at: Option<Index>,
    pub steps: Vec<RawStep>,
    pub value: bool,
    pub this: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawStep {
    pub name: String,
    pub index: Option<Index>,
    pub target: Option<RawTarget>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawTarget {
    pub type_name: String,
    pub n: Option<u32>,
    pub steps: Vec<RawStep>,
}

/// A path that parsed, and the liberties taken.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub path: RawPath,
    pub fixes: Vec<&'static str>,
}

pub fn parse(text: &str) -> Result<Parsed, String> {
    let text = text.trim();
    match text {
        "$value" => return Ok(Parsed { path: RawPath { at: None, steps: vec![], value: true, this: false }, fixes: vec![] }),
        "$this" => return Ok(Parsed { path: RawPath { at: None, steps: vec![], value: false, this: true }, fixes: vec![] }),
        _ => {}
    }
    let mut p = PathParser { s: text.as_bytes(), pos: 0, fixes: Vec::new() };
    let at = if p.peek() == Some(b'[') {
        let at = p.index()?;
        if at == Index::Each {
            return Err("[each] cannot lead a path".into());
        }
        Some(at)
    } else {
        None
    };
    // `[1]` alone: the first instance of the hosting element itself.
    let steps = match at {
        Some(_) if p.pos == p.s.len() => Vec::new(),
        Some(_) if !p.eat(b'.') => return Err("a leading [n] must be followed by '.'".into()),
        _ => p.steps(0)?,
    };
    // Parentheses the text never closed: the path ends inside the target.
    if p.pos < p.s.len() {
        return Err(format!("unexpected {:?} at {}", p.rest(), p.pos));
    }
    let mut fixes = p.fixes;
    fixes.sort_unstable();
    fixes.dedup();
    Ok(Parsed { path: RawPath { at, steps, value: false, this: false }, fixes })
}

struct PathParser<'a> {
    s: &'a [u8],
    pos: usize,
    fixes: Vec<&'static str>,
}

impl PathParser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.pos).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn rest(&self) -> String {
        String::from_utf8_lossy(&self.s[self.pos..]).into_owned()
    }

    fn name(&mut self) -> Result<String, String> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(format!("expected a name at {:?}", self.rest()));
        }
        Ok(String::from_utf8_lossy(&self.s[start..self.pos]).into_owned())
    }

    fn number(&mut self) -> Result<u32, String> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        std::str::from_utf8(&self.s[start..self.pos])
            .ok()
            .and_then(|n| n.parse().ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("expected an instance number at {:?}", self.rest()))
    }

    /// `[2]`, `[each]`, `[1-3]`. Tolerates `[2}` and a bracket left open
    /// before a dot (`coding[3.version`).
    fn index(&mut self) -> Result<Index, String> {
        if !self.eat(b'[') {
            return Err("expected '['".into());
        }
        let index = if self.s[self.pos..].starts_with(b"each") {
            self.pos += 4;
            Index::Each
        } else {
            let a = self.number()?;
            if self.eat(b'-') {
                let b = self.number()?;
                if b < a {
                    return Err(format!("empty range [{a}-{b}]"));
                }
                Index::Range(a, b)
            } else {
                Index::Slot(a)
            }
        };
        if !self.eat(b']') {
            if self.eat(b'}') {
                self.fixes.push("bracket closed with a brace");
            } else if self.peek() == Some(b'.') {
                self.fixes.push("unclosed bracket");
            } else {
                return Err(format!("expected ']' at {:?}", self.rest()));
            }
        }
        Ok(index)
    }

    /// Steps until the end, or the `)` closing a target at `depth`.
    fn steps(&mut self, depth: usize) -> Result<Vec<RawStep>, String> {
        let mut steps = Vec::new();
        loop {
            let name = self.name()?;
            let index = if self.peek() == Some(b'[') { Some(self.index()?) } else { None };
            let mut target = None;
            // `organization.(Organization)`: a dot before the target.
            if self.s[self.pos..].starts_with(b".(") {
                self.pos += 1;
                self.fixes.push("dot before a reference target");
            }
            if self.eat(b'(') {
                target = Some(self.target(depth + 1)?);
            }
            let mut step = RawStep { name, index, target };
            // `partOf.reference(Location[2])`: the target written on the
            // Reference's `reference` element rather than on the Reference.
            if step.name == "reference" && step.index.is_none() && step.target.is_some() {
                if let Some(prev) = steps.last_mut() {
                    let prev: &mut RawStep = prev;
                    if prev.target.is_none() {
                        prev.target = step.target.take();
                        self.fixes.push("target on .reference");
                        step = RawStep { name: String::new(), index: None, target: None };
                    }
                }
            }
            if !step.name.is_empty() {
                steps.push(step);
            }
            if steps.last().is_some_and(|s| s.target.is_some()) {
                // Nothing may follow a target but the end of the path or
                // of the enclosing target.
                return Ok(steps);
            }
            if self.eat(b'.') {
                continue;
            }
            return Ok(steps);
        }
    }

    /// `Organization`, `Location[2]`, `Condition.code`, after the `(`.
    fn target(&mut self, depth: usize) -> Result<RawTarget, String> {
        let type_name = self.name()?;
        if !type_name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(format!("reference target {type_name:?} is not a type"));
        }
        let n = if self.peek() == Some(b'[') {
            match self.index()? {
                Index::Slot(n) => Some(n),
                other => return Err(format!("reference target index {other:?}")),
            }
        } else {
            None
        };
        let steps = if self.eat(b'.') { self.steps(depth)? } else { Vec::new() };
        if !self.eat(b')') {
            if self.pos >= self.s.len() {
                self.fixes.push("unclosed parenthesis");
            } else {
                return Err(format!("expected ')' at {:?}", self.rest()));
            }
        }
        Ok(RawTarget { type_name, n, steps })
    }
}

/// A path resolved against R4.
#[derive(Debug, Clone)]
pub struct Resolved {
    pub path: Path,
    /// The type at its end (`None` for `$this`).
    pub leaf: Option<String>,
    pub fixes: Vec<&'static str>,
    /// For each step, the resource types R4 lets it reference (empty: any,
    /// or not a Reference). Checked by [`check_targets`] once the targets
    /// are final.
    pub targets: Vec<Vec<String>>,
    /// For each step, the value set of a `required` binding on it.
    pub bindings: Vec<Option<String>>,
}

/// Resolve a parsed path from `host` against R4.
pub fn resolve(raw: &RawPath, host: &At, r4: &R4) -> Result<Resolved, String> {
    let mut fixes = Vec::new();
    if raw.value {
        if !r4.is_primitive(&host.type_name) || host.prefix != host.type_name {
            return Err(format!("$value in a map for {}, which is not a primitive", host.prefix));
        }
        let path = Path { value: true, ..Default::default() };
        return Ok(Resolved { path, leaf: Some(host.type_name.clone()), fixes, targets: Vec::new(), bindings: Vec::new() });
    }
    if raw.this {
        let path = Path { this: true, ..Default::default() };
        return Ok(Resolved { path, leaf: None, fixes, targets: Vec::new(), bindings: Vec::new() });
    }
    let mut targets = Vec::new();
    let mut bindings = Vec::new();
    let mut steps = Vec::new();
    let mut at = host.clone();
    let mut last_ty = host.prefix.clone();
    let mut raw_steps = raw.steps.as_slice();
    // `Quantity.code` in CWE[Quantity]: the host type written first.
    if let Some(first) = raw_steps.first() {
        if first.name == host.prefix && first.index.is_none() && first.target.is_none() && raw_steps.len() > 1 {
            fixes.push("host type written first");
            raw_steps = &raw_steps[1..];
        }
    }
    let mut out = Out { steps: &mut steps, targets: &mut targets, bindings: &mut bindings };
    resolve_steps(raw_steps, &mut at, &mut last_ty, &mut out, &mut fixes, r4)?;
    let path = Path { at: raw.at, steps, value: false, this: false };
    Ok(Resolved { path, leaf: Some(last_ty), fixes, targets, bindings })
}

/// Every Reference step that names its target must name one R4 allows:
/// `PractitionerRole.practitioner` is a Reference(Practitioner), and a
/// PractitionerRole there would be invalid FHIR whatever the converter
/// does. `targets` is [`Resolved::targets`], for the steps as they now are
/// (a step dropped from the end leaves an unused entry).
pub fn check_targets(path: &Path, targets: &[Vec<String>]) -> Result<(), String> {
    for (step, allowed) in path.steps.iter().zip(targets) {
        if let Some(r) = &step.reference {
            if !allowed.is_empty() && !allowed.contains(&r.t) {
                return Err(format!("{} may reference {}, not {}", step.e, allowed.join("|"), r.t));
            }
        }
    }
    Ok(())
}

/// What resolving collects, one entry per step.
struct Out<'a> {
    steps: &'a mut Vec<Step>,
    targets: &'a mut Vec<Vec<String>>,
    bindings: &'a mut Vec<Option<String>>,
}

impl Out<'_> {
    fn push(&mut self, step: Step, child: &crate::r4::Child) {
        self.steps.push(step);
        self.targets.push(child.targets.clone());
        self.bindings.push(child.binding.clone());
    }
}

fn resolve_steps(
    raw: &[RawStep],
    at: &mut At,
    last_ty: &mut String,
    out: &mut Out,
    fixes: &mut Vec<&'static str>,
    r4: &R4,
) -> Result<(), String> {
    for step in raw {
        let child = r4.child(at, &step.name)?;
        fixes.extend(child.fixes.iter().copied());
        if let Some(Index::Each | Index::Range(..)) = step.index {
            if !child.repeats {
                return Err(format!("{}.{} does not repeat", at.prefix, child.json));
            }
        }
        let mut compiled = Step {
            e: child.json.clone(),
            i: step.index,
            ty: child.ty.clone(),
            rep: child.repeats,
            x: child.choice.clone(),
            reference: None,
        };
        *at = child.next.clone();
        *last_ty = child.ty.clone();
        if let Some(target) = &step.target {
            if child.ty != "Reference" {
                // `note(Annotation.text)`: the element's own type named as
                // if it were a reference target; the path goes on inside it.
                if child.ty == target.type_name && target.n.is_none() {
                    fixes.push("own type named as a reference target");
                    out.push(compiled, &child);
                    resolve_steps(&target.steps, at, last_ty, out, fixes, r4)?;
                    continue;
                }
                return Err(format!("{} is a {}, not a Reference to {}", child.json, child.ty, target.type_name));
            }
            let type_name = r4
                .type_named(&target.type_name)
                .filter(|t| r4.is_resource(t))
                .ok_or_else(|| format!("reference target {} is not an R4 resource", target.type_name))?
                .to_string();
            if type_name != target.type_name {
                fixes.push("type name case");
            }
            compiled.reference = Some(RefTarget { t: type_name.clone(), n: target.n });
            out.push(compiled, &child);
            *at = At::root(&type_name);
            *last_ty = type_name;
            resolve_steps(&target.steps, at, last_ty, out, fixes, r4)?;
            continue;
        }
        out.push(compiled, &child);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(text: &str) -> Vec<(String, Option<Index>, Option<String>)> {
        fn flat(steps: &[RawStep], out: &mut Vec<(String, Option<Index>, Option<String>)>) {
            for s in steps {
                out.push((s.name.clone(), s.index, s.target.as_ref().map(|t| t.type_name.clone())));
                if let Some(t) = &s.target {
                    flat(&t.steps, out);
                }
            }
        }
        let mut out = Vec::new();
        flat(&parse(text).unwrap().path.steps, &mut out);
        out
    }

    #[test]
    fn plain_and_indexed_paths() {
        assert_eq!(
            steps("identifier[2].type.coding.code"),
            vec![
                ("identifier".into(), Some(Index::Slot(2)), None),
                ("type".into(), None, None),
                ("coding".into(), None, None),
                ("code".into(), None, None),
            ]
        );
        assert_eq!(steps("component[each].code")[0].1, Some(Index::Each));
        assert_eq!(steps("line[1-3]")[0].1, Some(Index::Range(1, 3)));
        let parsed = parse("[2].given").unwrap();
        assert_eq!(parsed.path.at, Some(Index::Slot(2)));
        assert_eq!(parse("[1-6].identifier[1].assigner(Organization)").unwrap().path.at, Some(Index::Range(1, 6)));
        assert!(parse("$value").unwrap().path.value);
        assert!(parse("$this").unwrap().path.this);
    }

    #[test]
    fn reference_targets_nest() {
        assert_eq!(
            steps("generalPractitioner(PractitionerRole.organization(Organization.address))"),
            vec![
                ("generalPractitioner".into(), None, Some("PractitionerRole".into())),
                ("organization".into(), None, Some("Organization".into())),
                ("address".into(), None, None),
            ]
        );
        let p = parse("assigner(Organization[1].identifier[2].value)").unwrap();
        assert_eq!(p.path.steps[0].target.as_ref().unwrap().n, Some(1));
    }

    #[test]
    fn broken_paths_from_the_guide_are_read_or_refused() {
        // Read, with the liberty recorded.
        let p = parse("[1].partOf.reference(Location[2])").unwrap();
        assert_eq!(p.fixes, vec!["target on .reference"]);
        assert_eq!(p.path.steps.len(), 1);
        assert_eq!(p.path.steps[0].target.as_ref().unwrap().n, Some(2));
        assert_eq!(parse("generalPractitioner(PractitionerRole.organization.(Organization))").unwrap().fixes, vec![
            "dot before a reference target"
        ]);
        assert_eq!(parse("name.suffix[2}").unwrap().fixes, vec!["bracket closed with a brace"]);
        assert_eq!(parse("coding[3.version").unwrap().fixes, vec!["unclosed bracket"]);
        assert_eq!(parse("diagnosis.condition(Condition.verificationStatus.coding.system").unwrap().fixes, vec![
            "unclosed parenthesis"
        ]);
        // Refused.
        for bad in [
            "extension[1]:group.url",
            "system.extension-data-absent-reason",
            "policyHolder([1]Organization.identifier)",
            "status=\"finished\"",
            "",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// The R4 core the app embeds: the importer checks paths against it.
    fn r4() -> &'static R4 {
        use std::sync::OnceLock;
        static R4_CORE: OnceLock<R4> = OnceLock::new();
        R4_CORE.get_or_init(|| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../src-tauri/resources/fhir/hl7.fhir.r4.core-4.0.1.json.gz");
            R4::load(&path).expect("the embedded R4 core loads")
        })
    }

    fn compile(text: &str, host: &str) -> Result<(Path, Option<String>, Vec<&'static str>), String> {
        let parsed = parse(text)?;
        let resolved = resolve(&parsed.path, &r4().host(host).expect("host"), r4())?;
        check_targets(&resolved.path, &resolved.targets)?;
        let mut fixes = resolved.fixes;
        fixes.extend(parsed.fixes);
        fixes.sort_unstable();
        Ok((resolved.path, resolved.leaf, fixes))
    }

    #[test]
    fn paths_resolve_against_r4_with_types_and_repetition() {
        let (path, leaf, fixes) = compile("identifier[2].type.coding.code", "Patient").unwrap();
        assert!(fixes.is_empty());
        assert_eq!(leaf.as_deref(), Some("code"));
        let summary: Vec<(&str, &str, bool)> = path.steps.iter().map(|s| (s.e.as_str(), s.ty.as_str(), s.rep)).collect();
        assert_eq!(
            summary,
            [("identifier", "Identifier", true), ("type", "CodeableConcept", false), ("coding", "Coding", true), ("code", "code", false)]
        );
        assert_eq!(path.steps[0].i, Some(Index::Slot(2)));
        // A backbone element is named by its path; a choice by its type.
        let (path, _, _) = compile("component[each].valueQuantity", "Observation").unwrap();
        assert_eq!(path.steps[0].ty, "Observation.component");
        assert_eq!(path.steps[1].ty, "Quantity");
        // A content reference resolves to the element it points at.
        let (path, _, _) = compile("component[each].referenceRange.text", "Observation").unwrap();
        assert_eq!(path.steps[1].ty, "Observation.referenceRange");
        // Primitives carry extensions; Extension.url is a uri.
        let (path, leaf, _) = compile("birthDate.extension[1].url", "Patient").unwrap();
        assert_eq!(path.steps[0].ty, "date");
        assert_eq!(leaf.as_deref(), Some("uri"));
        // A reference target, and a path inside it.
        let (path, leaf, _) = compile("diagnosis.condition(Condition.code)", "Encounter").unwrap();
        assert_eq!(path.steps[1].reference.as_ref().map(|r| r.t.as_str()), Some("Condition"));
        assert_eq!(leaf.as_deref(), Some("CodeableConcept"));
        // A data type map's backbone host.
        let (path, _, _) = compile("endpoint", "MessageHeader.source").unwrap();
        assert_eq!(path.steps[0].ty, "url");
    }

    #[test]
    fn references_must_point_where_r4_allows() {
        // PractitionerRole.practitioner is a Reference(Practitioner).
        assert!(compile("practitioner(Practitioner.name)", "PractitionerRole").is_ok());
        let err = compile("practitioner(PractitionerRole)", "PractitionerRole").unwrap_err();
        assert_eq!(err, "practitioner may reference Practitioner, not PractitionerRole");
        // Observation.performer allows several, an Organization among them…
        assert!(compile("performer[2](PractitionerRole[1])", "Observation").is_ok());
        assert!(compile("performer[2](Organization.address)", "Observation").is_ok());
        // …but not a Location; Observation.subject not an Organization.
        assert!(compile("performer[1](Location)", "Observation").is_err());
        assert!(compile("subject(Organization)", "Observation").is_err());
        // Reference(Any) (Resource) takes any resource.
        assert!(compile("entity[1].what(Device)", "Provenance").is_ok());
        assert!(compile("target(Bundle)", "Provenance").is_ok());
        // A nested target is checked at its own level.
        assert!(compile("performer[2](PractitionerRole[1].organization(Organization))", "Observation").is_ok());
        assert!(compile("performer[2](PractitionerRole[1].organization(Location))", "Observation").is_err());
    }

    /// The guide's own mistakes, refused or read as noted.
    #[test]
    fn broken_r4_paths_from_the_guide() {
        for (text, host) in [
            ("valueSampedData", "Observation"),
            ("extension[2].uri", "Observation"),
            ("diagnosis.reference", "Encounter"),
            ("participant.coveragePeriod.start", "CareTeam"),
            ("occurred", "Provenance"),
            ("type.coding.sytem", "Identifier"),
            ("payer[1](Organization.address)", "Coverage"),
            ("practitioner(Practioner.identifier[1].system)", "PractitionerRole"),
            ("extension[1].valueCodeableReference.concept", "ServiceRequest"),
            ("meta.security(Organization)", "MessageHeader"),
            ("gender[each]", "Patient"),
        ] {
            assert!(compile(text, host).is_err(), "{text} on {host} resolved");
        }
        let (path, _, fixes) = compile("extension[2].extension[1].valuedateTime", "ServiceRequest").unwrap();
        assert_eq!(path.steps[2].e, "valueDateTime");
        assert_eq!(fixes, vec!["choice type case"]);
        let (_, _, fixes) = compile("generalPractitioner(PractitionerRole.Practitioner(Practitioner.address))", "Patient").unwrap();
        assert_eq!(fixes, vec!["element name case"]);
        let (path, _, fixes) = compile("note(Annotation.text)", "Specimen").unwrap();
        assert_eq!(fixes, vec!["own type named as a reference target"]);
        assert_eq!(path.steps.iter().map(|s| s.e.as_str()).collect::<Vec<_>>(), ["note", "text"]);
        let (path, _, fixes) = compile("Quantity.code", "Quantity").unwrap();
        assert_eq!(fixes, vec!["host type written first"]);
        assert_eq!(path.steps.len(), 1);
    }
}

