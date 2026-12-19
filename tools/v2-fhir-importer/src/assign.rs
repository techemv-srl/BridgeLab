//! Compiling the Assignment column.
//!
//! Three kinds of text live there:
//!
//! - constants (`"home"`) and concatenations (`"urn:oid:"+HD.2`,
//!   `MSG.1+"^"+MSG.2`), compiled to [`Part`]s;
//! - instructions to the implementer between slashes. The ones that name
//!   something a converter knows (`/time of transformation/`, the policy
//!   URI, the original message in base64) become [`Var`]s; one that only
//!   says "convert the date format" means the source value, converted by
//!   type, which is what a row without an assignment does anyway; the rest
//!   (`/to be determined by the implementer/`) cannot be executed;
//! - expressions over FHIR elements (`occurrenceTiming.boundPeriod.start +
//!   TQ1-6`), which the converter does not evaluate.

use crate::cond::{reference, Ctx};
use crate::model::{DropReason, Part, Var};

/// What an Assignment cell compiles to.
#[derive(Debug, Clone, PartialEq)]
pub enum Assigned {
    /// A value to write.
    Parts(Vec<Part>),
    /// Nothing to write instead of the source: the instruction only
    /// describes the conversion every row of that type gets.
    SourceValue,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    pub value: Assigned,
    pub fixes: Vec<&'static str>,
}

/// The instructions the converter can carry out, by their text (lower
/// case, without the slashes).
const VARIABLES: &[(&str, Var)] = &[
    ("time of transformation", Var::Now),
    ("timestamp of tranformation", Var::Now),
    ("the organization owning or device performing the transformation by the mapping tool", Var::ConverterDevice),
    ("uri of the policy governing transformation of the v2 to fhir", Var::IgPolicy),
    ("v2.txt or v2.xml into base 64", Var::SourceBase64),
    ("map hl7 code system to appropriate url", Var::CodingSystemUri),
];

/// Instructions that describe the conversion by type and nothing more.
const TYPE_CONVERSION: &[&str] = &["must convert v2 date time format to fhir date time format"];

pub fn compile(text: &str, ctx: &Ctx) -> Result<Compiled, (DropReason, String)> {
    let text = text.trim();
    let mut fixes = Vec::new();
    if let Some(inner) = text.strip_prefix('/') {
        // `/…/`; one instruction in the guide lost its closing slash.
        let inner = match inner.strip_suffix('/') {
            Some(i) => i,
            None => {
                fixes.push("unclosed instruction");
                inner
            }
        };
        let key = inner.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
        if let Some((_, var)) = VARIABLES.iter().find(|(k, _)| *k == key) {
            return Ok(Compiled { value: Assigned::Parts(vec![Part::Var(*var)]), fixes });
        }
        if TYPE_CONVERSION.iter().any(|k| key.starts_with(k)) {
            return Ok(Compiled { value: Assigned::SourceValue, fixes });
        }
        if key.starts_with("extension??") {
            return Err((DropReason::ExtensionUndefined, text.to_string()));
        }
        return Err((DropReason::ImplementerInstruction, text.to_string()));
    }
    if text.starts_with('#') && text.ends_with('#') && text.len() > 1 {
        return Err((DropReason::ImplementerInstruction, text.to_string()));
    }

    let tokens = lex(text).map_err(|e| (DropReason::AssignmentNotComputable, format!("{text}: {e}")))?;
    let mut parts = Vec::new();
    let mut expect_operand = true;
    for (tok, unclosed) in &tokens {
        match tok {
            Tok::Plus => {
                if expect_operand {
                    return Err((DropReason::AssignmentNotComputable, format!("{text}: '+' without an operand")));
                }
                expect_operand = true;
                continue;
            }
            Tok::Str(s) => {
                if *unclosed {
                    fixes.push("unclosed quote");
                }
                // A URI or code with spaces around it inside the quotes
                // (`" http://hl7.org/…"`) is the same value without them.
                let trimmed = s.trim();
                if trimmed.len() != s.len() && tokens.len() == 1 {
                    fixes.push("spaces inside a constant");
                }
                let s = if tokens.len() == 1 { trimmed } else { s.as_str() };
                // `"#add-on#"`: the guide's placeholder for a value it has
                // yet to define, quoted like a constant.
                if tokens.len() == 1 && s.len() > 2 && s.starts_with('#') && s.ends_with('#') {
                    return Err((DropReason::ImplementerInstruction, text.to_string()));
                }
                // A stray quote at the end (`…+OBX-6"`) opens an empty
                // string: nothing to add.
                if s.is_empty() && *unclosed {
                    continue;
                }
                if !expect_operand {
                    fixes.push("missing +");
                }
                parts.push(Part::Lit(s.to_string()));
            }
            Tok::Word(w) => {
                if !expect_operand {
                    fixes.push("missing +");
                }
                match reference(w, ctx) {
                    Some((r, ref_fixes)) => {
                        fixes.extend(ref_fixes);
                        parts.push(Part::Ref(r));
                    }
                    // `enterer`, a URI: a constant written without quotes.
                    None if tokens.len() == 1 && !w.contains(' ') && looks_like_constant(w) => {
                        fixes.push("unquoted constant");
                        parts.push(Part::Lit(w.clone()));
                    }
                    None => {
                        return Err((DropReason::AssignmentNotComputable, format!("{text}: {w:?} is not a v2 reference")));
                    }
                }
            }
        }
        expect_operand = false;
    }
    if expect_operand {
        return Err((DropReason::AssignmentNotComputable, format!("{text}: incomplete expression")));
    }
    fixes.sort_unstable();
    fixes.dedup();
    Ok(Compiled { value: Assigned::Parts(merge_literals(parts)), fixes })
}

/// A word that can only be a constant: a code (`enterer`) or a URI. A
/// dotted lower-case word (`occurrenceTiming.boundPeriod.start`) is a FHIR
/// path, which is not.
fn looks_like_constant(w: &str) -> bool {
    w.contains("://") || w.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Adjacent constants as one (`"+" + " "` is `"+ "`).
fn merge_literals(parts: Vec<Part>) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    for p in parts {
        if let (Some(Part::Lit(prev)), Part::Lit(s)) = (out.last_mut(), &p) {
            prev.push_str(s);
            continue;
        }
        out.push(p);
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Str(String),
    Word(String),
    Plus,
}

/// Tokens, each with whether it is a quote the text never closed.
fn lex(text: &str) -> Result<Vec<(Tok, bool)>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '+' {
            out.push((Tok::Plus, false));
            i += 1;
        } else if c == '"' {
            let start = i + 1;
            let mut j = start;
            while j < chars.len() && chars[j] != '"' {
                j += 1;
            }
            let closed = j < chars.len();
            out.push((Tok::Str(chars[start..j].iter().collect()), !closed));
            i = j + 1;
        } else {
            let start = i;
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '+' && chars[i] != '"' {
                i += 1;
            }
            out.push((Tok::Word(chars[start..i].iter().collect()), false));
        }
    }
    if out.is_empty() {
        return Err("empty".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SrcRef;

    fn hd_ctx() -> Ctx {
        Ctx { datatype: Some("HD".into()), src: Some(2), ..Default::default() }
    }

    fn parts(text: &str, ctx: &Ctx) -> (Vec<Part>, Vec<&'static str>) {
        let c = compile(text, ctx).unwrap();
        match c.value {
            Assigned::Parts(p) => (p, c.fixes),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn constants_and_concatenations() {
        let (p, fixes) = parts("\"home\"", &Ctx::default());
        assert_eq!(p, vec![Part::Lit("home".into())]);
        assert!(fixes.is_empty());
        let (p, _) = parts("\"urn:oid:\"+HD.2", &hd_ctx());
        assert_eq!(
            p,
            vec![
                Part::Lit("urn:oid:".into()),
                Part::Ref(SrcRef { dt: Some("HD".into()), c: Some(2), ..Default::default() })
            ]
        );
    }

    #[test]
    fn the_guides_broken_expressions() {
        // Two '+' missing, from OBX[Observation].
        let ctx = Ctx { segment: Some("OBX".into()), src: Some(5), segments: Default::default(), ..Default::default() };
        let mut ctx = ctx;
        ctx.segments = std::rc::Rc::new(["OBX".to_string()].into_iter().collect());
        let (p, fixes) = parts("OBX-5.1+\" \"+OBX-5.2+\" \"+OBX-5.3+\" \"+OBX-5.4\" \"OBX-6\"", &ctx);
        assert_eq!(p.len(), 9);
        assert!(fixes.contains(&"missing +"), "{fixes:?}");
        assert!(fixes.contains(&"unclosed quote"), "{fixes:?}");
        // A leading space inside a constant URI.
        let (p, fixes) = parts("\" http://hl7.org/fhir/ValueSet/subject-location\"", &Ctx::default());
        assert_eq!(p, vec![Part::Lit("http://hl7.org/fhir/ValueSet/subject-location".into())]);
        assert_eq!(fixes, vec!["spaces inside a constant"]);
        // A quote never closed.
        let (_, fixes) =
            parts("\"http://hl7.org/fhir/5.0/StructureDefinition/extension-EncounterHistory.location", &Ctx::default());
        assert_eq!(fixes, vec!["unclosed quote"]);
        // A constant with no quotes.
        let (p, fixes) = parts("enterer", &Ctx::default());
        assert_eq!(p, vec![Part::Lit("enterer".into())]);
        assert_eq!(fixes, vec!["unquoted constant"]);
    }

    #[test]
    fn instructions() {
        let var = |t: &str| compile(t, &Ctx::default()).unwrap().value;
        assert_eq!(var("/time of transformation/"), Assigned::Parts(vec![Part::Var(Var::Now)]));
        assert_eq!(var("/timestamp of tranformation/"), Assigned::Parts(vec![Part::Var(Var::Now)]));
        assert_eq!(
            var("/uri of the policy governing transformation of the v2 to FHIR/"),
            Assigned::Parts(vec![Part::Var(Var::IgPolicy)])
        );
        assert_eq!(
            var("/must convert v2 date time format to FHIR date time format before populating/"),
            Assigned::SourceValue
        );
        let why = |t: &str| compile(t, &Ctx::default()).unwrap_err().0;
        assert_eq!(why("/to be determined by the implementer/"), DropReason::ImplementerInstruction);
        assert_eq!(why("/extension??-poc/"), DropReason::ExtensionUndefined);
        assert_eq!(why("#filler contact#"), DropReason::ImplementerInstruction);
        assert_eq!(why("\"#add-on#\""), DropReason::ImplementerInstruction);
        assert_eq!(why("occurrenceTiming.boundPeriod.start + TQ1-6"), DropReason::AssignmentNotComputable);
    }
}
