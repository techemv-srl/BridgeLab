//! Evaluating the guide's compiled conditions against a message.
//!
//! Comparisons follow the guide's conventions: a value that is not there
//! (or the HL7 null `""`) is "not valued" and equals nothing; `IN` holds
//! when the value is one of the listed strings; ordering comparisons are
//! numeric and fail on anything that is not a number.

use super::model::{Cond, Operand, SrcRef};

/// What a condition reads: values at places of the message, as seen from
/// the segment (and the value of a data type map) being converted.
pub(crate) trait Facts {
    /// The text at `r` (escapes resolved, trimmed; for a composite, its
    /// first part); None when there is none.
    fn text(&self, r: &SrcRef) -> Option<String>;
    /// Whether anything at `r` is valued (any part of a composite).
    fn valued(&self, r: &SrcRef) -> bool;
    /// How many valued repetitions the field at `r` has.
    fn count(&self, r: &SrcRef) -> usize;
    /// Whether the segment is in the message (a reference with no field).
    fn segment_present(&self, seg: &str) -> bool;
}

pub(crate) fn holds(c: &Cond, f: &dyn Facts) -> bool {
    match c {
        Cond::And(cs) => cs.iter().all(|c| holds(c, f)),
        Cond::Or(cs) => cs.iter().any(|c| holds(c, f)),
        Cond::Not(c) => !holds(c, f),
        Cond::Valued(o) => match o {
            Operand::Ref(r) if r.f.is_none() && r.c.is_none() && r.dt.is_none() => r.seg.as_deref().is_some_and(|s| f.segment_present(s)),
            Operand::Ref(r) => f.valued(r),
            _ => operand(o, f).is_some(),
        },
        Cond::Eq(a, b) => match (operand(a, f), operand(b, f)) {
            (Some(x), Some(y)) => equal(&x, &y),
            _ => false,
        },
        Cond::In { of, vals } => operand(of, f).is_some_and(|v| vals.iter().any(|x| *x == *v)),
        Cond::Gt(a, b) => compare(a, b, f).is_some_and(|o| o.is_gt()),
        Cond::Ge(a, b) => compare(a, b, f).is_some_and(|o| o.is_ge()),
        Cond::Lt(a, b) => compare(a, b, f).is_some_and(|o| o.is_lt()),
        Cond::Le(a, b) => compare(a, b, f).is_some_and(|o| o.is_le()),
    }
}

fn operand<'c>(o: &'c Operand, f: &dyn Facts) -> Option<std::borrow::Cow<'c, str>> {
    use std::borrow::Cow;
    match o {
        Operand::Ref(r) => f.text(r).map(Cow::Owned),
        Operand::Lit(s) => Some(Cow::Borrowed(s)),
        Operand::Num(n) => Some(Cow::Owned(n.to_string())),
        Operand::Count(r) => Some(Cow::Owned(f.count(r).to_string())),
        Operand::Len(r) => Some(Cow::Owned(f.text(r).map(|t| t.chars().count()).unwrap_or(0).to_string())),
    }
}

fn equal(a: &str, b: &str) -> bool {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

fn compare(a: &Operand, b: &Operand, f: &dyn Facts) -> Option<std::cmp::Ordering> {
    let x: f64 = operand(a, f)?.parse().ok()?;
    let y: f64 = operand(b, f)?.parse().ok()?;
    x.partial_cmp(&y)
}

/// The places a condition reads a value of and compares (`OBX-2 EQUALS
/// "NM"`, `HD.3 IN (…)`), outside a negation: a row that applies used
/// them to decide what to write (OBX-2 picks the type of the value).
pub(crate) fn compared<'c>(c: &'c Cond, out: &mut Vec<&'c SrcRef>) {
    match c {
        Cond::And(cs) | Cond::Or(cs) => cs.iter().for_each(|c| compared(c, out)),
        Cond::Eq(a, b) => {
            for o in [a, b] {
                if let Operand::Ref(r) = o {
                    out.push(r);
                }
            }
        }
        Cond::In { of: Operand::Ref(r), .. } => out.push(r),
        _ => {}
    }
}

/// The condition as the guide would write it, for the report.
pub(crate) fn describe(c: &Cond) -> String {
    fn r(s: &SrcRef) -> String {
        let mut t = s.seg.clone().or_else(|| s.dt.clone()).unwrap_or_default();
        if let Some(f) = s.f {
            t.push_str(&format!("-{f}"));
        }
        if let Some(c) = s.c {
            t.push_str(&format!(".{c}"));
        }
        if let Some(x) = s.s {
            t.push_str(&format!(".{x}"));
        }
        t
    }
    fn o(x: &Operand) -> String {
        match x {
            Operand::Ref(s) => r(s),
            Operand::Lit(s) => format!("\"{s}\""),
            Operand::Num(n) => n.to_string(),
            Operand::Count(s) => format!("{} LST.COUNT", r(s)),
            Operand::Len(s) => format!("{} LENGTH", r(s)),
        }
    }
    match c {
        Cond::And(cs) => cs.iter().map(paren).collect::<Vec<_>>().join(" AND "),
        Cond::Or(cs) => cs.iter().map(paren).collect::<Vec<_>>().join(" OR "),
        Cond::Not(inner) => match &**inner {
            Cond::Valued(x) => format!("{} NOT VALUED", o(x)),
            Cond::Eq(a, b) => format!("{} NOT EQUALS {}", o(a), o(b)),
            Cond::In { of, vals } => format!("{} NOT IN ({})", o(of), quoted(vals)),
            other => format!("NOT ({})", describe(other)),
        },
        Cond::Valued(x) => format!("{} VALUED", o(x)),
        Cond::Eq(a, b) => format!("{} EQUALS {}", o(a), o(b)),
        Cond::In { of, vals } => format!("{} IN ({})", o(of), quoted(vals)),
        Cond::Gt(a, b) => format!("{} GREATER THAN {}", o(a), o(b)),
        Cond::Ge(a, b) => format!("{} GREATER THAN OR EQUALS {}", o(a), o(b)),
        Cond::Lt(a, b) => format!("{} LESS THAN {}", o(a), o(b)),
        Cond::Le(a, b) => format!("{} LESS THAN OR EQUALS {}", o(a), o(b)),
    }
}

fn paren(c: &Cond) -> String {
    match c {
        Cond::And(_) | Cond::Or(_) => format!("({})", describe(c)),
        _ => describe(c),
    }
}

fn quoted(vals: &[String]) -> String {
    vals.iter().map(|v| format!("\"{v}\"")).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Map(HashMap<String, Vec<&'static str>>, Vec<&'static str>);

    fn key(r: &SrcRef) -> String {
        format!("{}{}-{}.{}", r.seg.as_deref().unwrap_or(""), r.dt.as_deref().unwrap_or(""), r.f.unwrap_or(0), r.c.unwrap_or(0))
    }

    impl Facts for Map {
        fn text(&self, r: &SrcRef) -> Option<String> {
            self.0.get(&key(r)).and_then(|v| v.first()).filter(|t| !t.is_empty() && **t != "\"\"").map(|t| t.to_string())
        }
        fn count(&self, r: &SrcRef) -> usize {
            self.0.get(&key(r)).map(|v| v.len()).unwrap_or(0)
        }
        fn valued(&self, r: &SrcRef) -> bool {
            self.text(r).is_some()
        }
        fn segment_present(&self, seg: &str) -> bool {
            self.1.contains(&seg)
        }
    }

    fn seg(s: &str, f: u32) -> SrcRef {
        SrcRef { seg: Some(s.into()), f: Some(f), ..Default::default() }
    }

    #[test]
    fn the_guides_conditions_evaluate() {
        let facts = Map(
            [("OBX-2.0", vec!["NM"]), ("OBX-5.0", vec!["1", "2"]), ("PID-7.0", vec!["197403221230"]), ("PID-8.0", vec!["\"\""])]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
            vec!["OBX", "PID"],
        );
        let r = |s, f| Operand::Ref(seg(s, f));
        assert!(holds(&Cond::Eq(r("OBX", 2), Operand::Lit("NM".into())), &facts));
        assert!(holds(&Cond::In { of: r("OBX", 2), vals: vec!["ST".into(), "NM".into()] }, &facts));
        assert!(holds(&Cond::Gt(Operand::Count(seg("OBX", 5)), Operand::Num(1)), &facts));
        assert!(holds(&Cond::Gt(Operand::Len(seg("PID", 7)), Operand::Num(8)), &facts));
        // The HL7 null is not valued, and equals nothing.
        assert!(!holds(&Cond::Valued(r("PID", 8)), &facts));
        assert!(!holds(&Cond::Eq(r("PID", 8), Operand::Lit("\"\"".into())), &facts));
        assert!(holds(&Cond::Not(Box::new(Cond::Eq(r("PID", 9), Operand::Lit("X".into())))), &facts));
        // A segment's presence.
        let present = |s: &str| Cond::Valued(Operand::Ref(SrcRef { seg: Some(s.into()), ..Default::default() }));
        assert!(holds(&present("OBX"), &facts) && !holds(&present("ORC"), &facts));
        assert!(!holds(&Cond::Lt(r("OBX", 2), Operand::Num(3)), &facts), "not a number");
        assert_eq!(
            describe(&Cond::And(vec![Cond::Not(Box::new(Cond::Valued(r("PID", 8)))), Cond::Le(Operand::Count(seg("OBX", 5)), Operand::Num(1))])),
            "PID-8 NOT VALUED AND OBX-5 LST.COUNT LESS THAN OR EQUALS 1"
        );
    }
}
