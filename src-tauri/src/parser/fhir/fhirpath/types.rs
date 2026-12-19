//! Type inspection for FHIRPath over FHIR's JSON encoding.
//!
//! FHIR's JSON representation is lossy about types: a `date`, a `code` and a
//! free-text `string` are all JSON strings, and a `Quantity` is just an
//! object. A conforming implementation recovers the declared type from the
//! StructureDefinitions; without those loaded, types are inferred from the
//! JSON shape. That covers the cases people actually write — `ofType(Quantity)`
//! on a choice element, `is Boolean`, date comparisons — and the inference
//! rules are documented here so the limits are visible.

use std::cmp::Ordering;

use serde_json::{Map, Number, Value};

/// Name reported by `type()` and used in error messages.
pub fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "empty",
        Value::Bool(_) => "Boolean",
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                "Integer"
            } else {
                "Decimal"
            }
        }
        Value::String(s) => match as_temporal(s) {
            Some(t) => match t.kind {
                TemporalKind::Date => "Date",
                TemporalKind::DateTime => "DateTime",
                TemporalKind::Time => "Time",
            },
            None => "String",
        },
        Value::Array(_) => "Collection",
        Value::Object(o) => {
            if o.contains_key("resourceType") {
                "Resource"
            } else if is_quantity_map(o) {
                "Quantity"
            } else {
                "Element"
            }
        }
    }
}

/// Namespace and name as reported by `type()`. System primitives live in
/// `System`; everything recovered from the FHIR encoding lives in `FHIR`.
///
/// A resource reports its own `resourceType` rather than the generic
/// "Resource", since that is the one FHIR type the JSON does carry.
pub fn namespaced_type(v: &Value) -> (&'static str, String) {
    if let Some(rt) = v.get("resourceType").and_then(|t| t.as_str()) {
        return ("FHIR", rt.to_string());
    }
    let name = type_name(v);
    let namespace = match name {
        "Boolean" | "Integer" | "Decimal" | "String" | "Date" | "DateTime" | "Time" => "System",
        _ => "FHIR",
    };
    (namespace, name.to_string())
}

/// Does `value` match the (optionally namespace-qualified) `type_name`?
///
/// Resource types are matched against `resourceType`, so `Bundle.entry
/// .resource.ofType(Patient)` works exactly. Element and system types fall
/// back to shape inference.
pub fn is_type(value: &Value, type_name: &str) -> bool {
    // `System.` restricts the match to the primitive types; no FHIR resource
    // or element lives in that namespace, so `Patient is System.Patient` is
    // false however the JSON looks.
    let system_only = type_name.starts_with("System.");
    let name = type_name
        .strip_prefix("System.")
        .or_else(|| type_name.strip_prefix("FHIR."))
        .unwrap_or(type_name);

    // A resource is its own declared type, and also matches the abstract
    // supertypes every resource has.
    if let Some(rt) = value.get("resourceType").and_then(|v| v.as_str()) {
        if system_only {
            return false;
        }
        if rt == name {
            return true;
        }
        if matches!(name, "Resource" | "DomainResource" | "Any") {
            return true;
        }
        return false;
    }

    match name {
        "Any" => true,
        "Boolean" | "boolean" => value.is_boolean(),
        "Integer" | "integer" | "positiveInt" | "unsignedInt" => value.is_i64() || value.is_u64(),
        // Integer and Decimal are distinct types even though an Integer
        // converts implicitly to one, so `1 is Decimal` is false.
        "Decimal" | "decimal" => value.is_number() && !(value.is_i64() || value.is_u64()),
        "Quantity" | "Age" | "Duration" | "Count" | "Distance" | "Money" | "SimpleQuantity" => {
            is_quantity(value)
        }
        "Date" | "date" => matches_temporal(value, TemporalKind::Date),
        "DateTime" | "dateTime" | "instant" => matches_temporal(value, TemporalKind::DateTime),
        "Time" | "time" => matches_temporal(value, TemporalKind::Time),
        // Every FHIR primitive that serialises as a JSON string.
        "String" | "string" | "code" | "uri" | "url" | "canonical" | "id" | "oid" | "uuid"
        | "markdown" | "base64Binary" | "xhtml" => value.is_string(),
        // Complex types are recognised by their characteristic fields; this
        // is inference, not a StructureDefinition lookup.
        "Coding" => is_coding(value),
        "CodeableConcept" => value.get("coding").is_some() || value.get("text").is_some(),
        "Period" => value.get("start").is_some() || value.get("end").is_some(),
        "Reference" => value.get("reference").is_some(),
        "Identifier" => value.get("system").is_some() && value.get("value").is_some(),
        "HumanName" => value.get("family").is_some() || value.get("given").is_some(),
        "Range" => value.get("low").is_some() || value.get("high").is_some(),
        "Ratio" => value.get("numerator").is_some() || value.get("denominator").is_some(),
        // Unknown or unmodelled type: only an object can be one, and we
        // cannot tell which, so say no rather than guess yes.
        _ => false,
    }
}

/// FHIR primitive types, as a choice element's key spells them after the
/// element name with the first letter upper-cased (`valueDateTime`).
const FHIR_PRIMITIVES: &[&str] = &[
    "base64Binary", "boolean", "canonical", "code", "date", "dateTime", "decimal", "id",
    "instant", "integer", "integer64", "markdown", "oid", "positiveInt", "string", "time",
    "unsignedInt", "uri", "url", "uuid", "xhtml",
];

/// Like [`is_type`], for a value whose FHIR type may be known from its key.
///
/// `declared` is the suffix of a choice element's key (`DateTime` for
/// `effectiveDateTime`); `None` falls back to inference from the JSON
/// shape. A declared type matches itself, its FHIR supertypes (a `code` is
/// a `string`, an `Age` a `Quantity`) and the System type it maps to.
pub fn is_declared_type(value: &Value, declared: Option<&str>, type_name: &str) -> bool {
    let Some(suffix) = declared else { return is_type(value, type_name) };
    let mut lower = suffix.to_string();
    if let Some(first) = lower.get_mut(0..1) {
        first.make_ascii_lowercase();
    }
    let declared = if FHIR_PRIMITIVES.contains(&lower.as_str()) { lower } else { suffix.to_string() };
    let system_only = type_name.starts_with("System.");
    let name = type_name
        .strip_prefix("System.")
        .or_else(|| type_name.strip_prefix("FHIR."))
        .unwrap_or(type_name);
    if matches!(name, "Any") {
        return true;
    }
    // The System type a FHIR primitive's value is.
    let system = match declared.as_str() {
        "boolean" => Some("Boolean"),
        "integer" | "positiveInt" | "unsignedInt" => Some("Integer"),
        "integer64" => Some("Long"),
        "decimal" => Some("Decimal"),
        "date" => Some("Date"),
        "dateTime" | "instant" => Some("DateTime"),
        "time" => Some("Time"),
        "string" | "code" | "id" | "markdown" | "uri" | "url" | "canonical" | "oid" | "uuid"
        | "base64Binary" | "xhtml" => Some("String"),
        _ => None,
    };
    if system == Some(name) {
        return true;
    }
    if system_only {
        return false;
    }
    let supertypes: &[&str] = match declared.as_str() {
        "code" | "id" | "markdown" => &["string"],
        "url" | "canonical" | "oid" | "uuid" => &["uri"],
        "positiveInt" | "unsignedInt" => &["integer"],
        "Age" | "Count" | "Distance" | "Duration" | "SimpleQuantity" | "MoneyQuantity" => &["Quantity"],
        _ => &[],
    };
    name == declared
        || supertypes.contains(&name)
        || matches!(name, "Element" | "DataType")
        || (system.is_some() && name == "PrimitiveType")
}

fn is_coding(v: &Value) -> bool {
    let Some(o) = v.as_object() else { return false };
    o.contains_key("code") && !o.contains_key("value") && !o.contains_key("coding")
}

pub fn is_quantity(v: &Value) -> bool {
    v.as_object().is_some_and(is_quantity_map)
}

fn is_quantity_map(o: &Map<String, Value>) -> bool {
    // A value no double holds (`1e2147483647`, readable now that numbers
    // keep their text) cannot be measured or converted: such an object is
    // not taken for a quantity, so `quantity_parts` always has a number.
    o.get("value").is_some_and(|v| v.as_f64().is_some())
        && (o.contains_key("unit") || o.contains_key("code") || o.contains_key("system"))
}

/// Numeric value and unit of a quantity, for comparison and arithmetic.
///
/// The unit prefers the UCUM `code` over the human-readable `unit`, and
/// calendar words are mapped to their UCUM equivalents so `1 week` and
/// `1 'wk'` are the same quantity.
pub fn quantity_parts(v: &Value) -> Option<(f64, String)> {
    let o = v.as_object()?;
    let value = o.get("value")?.as_f64()?;
    let raw = quantity_raw_unit(v)?;
    let unit = ucum_for_time_unit(&raw).map(str::to_string).unwrap_or(raw);
    Some((value, unit))
}

/// The unit exactly as stored, which is what `toString()` renders.
pub fn quantity_raw_unit(v: &Value) -> Option<String> {
    let o = v.as_object()?;
    Some(
        o.get("code")
            .and_then(|u| u.as_str())
            .or_else(|| o.get("unit").and_then(|u| u.as_str()))
            .unwrap_or("")
            .to_string(),
    )
}

pub fn make_quantity(value: f64, unit: &str) -> Value {
    quantity_with(magnitude(value), unit)
}

/// A double as a quantity's magnitude: an integral one stays an integer,
/// so `4 'mg'` does not render as `4.0 'mg'` on the way back out.
pub fn magnitude(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// A quantity of `value` (a JSON number, kept as written) in `unit`.
pub fn quantity_with(value: Value, unit: &str) -> Value {
    let mut m = Map::new();
    m.insert("value".into(), value);
    m.insert("unit".into(), Value::from(unit.to_string()));
    Value::Object(m)
}

/// `4 'mg'` — the rendering `toString()` produces for a quantity. Calendar
/// units keep their word and their lack of quotes: `1 week`. The value is
/// written as it was given, `6.30 'mmol/L'` keeping its trailing zero, in
/// plain notation (`9.5e2` is `950 'mg'`).
pub fn quantity_to_string(v: &Value) -> Option<String> {
    if !is_quantity(v) {
        return None;
    }
    let magnitude = decimal_text(v.get("value")?.as_number()?);
    let unit = quantity_raw_unit(v)?;
    Some(if ucum_for_time_unit(&unit).is_some() {
        format!("{} {}", magnitude, unit)
    } else {
        format!("{} '{}'", magnitude, unit)
    })
}

/// A UCUM unit as a multiple of its base: `num / den × 10^exp base`, the
/// two factors written as decimals. The power of ten is kept apart so that
/// metric prefixes convert exactly: 1000 'umol/L' is 1 'mmol/L', where
/// 1e-6 / 1e-3 in floating point is not 0.001; and the factors are read
/// digit for digit where a conversion is exact (see [`convert_exact`]).
struct Scale {
    num: &'static str,
    den: &'static str,
    exp: i32,
    base: String,
}

impl Scale {
    /// The factor apart from the power of ten, as a double.
    fn mantissa(&self) -> f64 {
        let read = |t: &str| t.parse::<f64>().unwrap_or(f64::NAN);
        read(self.num) / read(self.den)
    }
}

/// Units that are not a metric prefix on a base unit.
fn special_atom(unit: &str) -> Option<(&'static str, &'static str)> {
    Some(match unit {
        "min" => ("60", "s"),
        "h" => ("3600", "s"),
        "d" => ("86400", "s"),
        "wk" => ("604800", "s"),
        "[in_i]" => ("0.0254", "m"),
        "[ft_i]" => ("0.3048", "m"),
        "[lb_av]" => ("453.59237", "g"),
        "[oz_av]" => ("28.349523125", "g"),
        _ => return None,
    })
}

/// The UCUM metric units that take a prefix, with the base each counts in
/// (`l` and `L` are both the litre).
const METRIC: &[(&str, &str)] = &[
    ("g", "g"),
    ("m", "m"),
    ("L", "L"),
    ("l", "L"),
    ("s", "s"),
    ("mol", "mol"),
    ("eq", "eq"),
    ("Pa", "Pa"),
    ("U", "U"),
    ("kat", "kat"),
    ("[IU]", "[IU]"),
];

/// UCUM's decimal prefixes; `da` before `d`, which it starts with.
const PREFIXES: &[(&str, i32)] = &[
    ("da", 1), ("Y", 24), ("Z", 21), ("E", 18), ("P", 15), ("T", 12), ("G", 9), ("M", 6),
    ("k", 3), ("h", 2), ("d", -1), ("c", -2), ("m", -3), ("u", -6), ("n", -9), ("p", -12),
    ("f", -15), ("a", -18), ("z", -21), ("y", -24),
];

/// One unit with no `/`: a special unit, a metric one, or a prefixed one.
fn atom_scale(unit: &str) -> Option<Scale> {
    // Calendar months and years are not fixed multiples of a second, so
    // they only compare against themselves.
    if matches!(unit, "mo" | "a") {
        return None;
    }
    if let Some((num, base)) = special_atom(unit) {
        return Some(Scale { num, den: "1", exp: 0, base: base.into() });
    }
    let metric = |u: &str| METRIC.iter().find(|(m, _)| *m == u).map(|(_, base)| base.to_string());
    if let Some(base) = metric(unit) {
        return Some(Scale { num: "1", den: "1", exp: 0, base });
    }
    PREFIXES.iter().find_map(|(prefix, exp)| {
        let base = metric(unit.strip_prefix(prefix)?)?;
        Some(Scale { num: "1", den: "1", exp: *exp, base })
    })
}

/// The scale of a UCUM unit BridgeLab converts: the time units, inches,
/// feet, pounds and ounces, any metric prefix on g, m, L, s, mol, eq, Pa,
/// U, kat and [IU], and one of those over another (`mmol/L`, `mg/dL`,
/// `ng/mL`). Not a UCUM engine: anything else (exponents, `10*3/uL`,
/// temperatures) keeps its own unit, so comparing it against a different
/// one stays indeterminate rather than silently wrong.
fn scale_of(unit: &str) -> Option<Scale> {
    // The calendar words normalise into the time units.
    let unit = ucum_for_time_unit(unit).unwrap_or(unit);
    match unit.split_once('/') {
        None => atom_scale(unit),
        Some((num, den)) => {
            // An atom's factor is a whole `num`: the fraction is the two.
            let (n, d) = (atom_scale(num)?, atom_scale(den)?);
            Some(Scale { num: n.num, den: d.num, exp: n.exp - d.exp, base: format!("{}/{}", n.base, d.base) })
        }
    }
}

/// Factor and base unit for the UCUM units BridgeLab converts between
/// (see [`scale_of`]).
pub fn ucum_scale(unit: &str) -> Option<(f64, String)> {
    scale_of(unit).map(|s| (s.mantissa() * 10f64.powi(s.exp), s.base))
}

/// The magnitude of `value` expressed in `to`, when both units share a base.
pub fn convert_quantity(value: f64, from: &str, to: &str) -> Option<f64> {
    if from == to {
        return Some(value);
    }
    let (from, to) = (scale_of(from)?, scale_of(to)?);
    if from.base != to.base {
        return None;
    }
    let v = if from.mantissa() == to.mantissa() { value } else { value * from.mantissa() / to.mantissa() };
    // Multiplying or dividing by an exact power of ten rounds once.
    let k = from.exp - to.exp;
    Some(match k {
        0 => v,
        k if k > 0 => v * 10f64.powi(k),
        k => v / 10f64.powi(-k),
    })
}

/// `value` in `from` written in `to`, as the fraction `num / den` of two
/// exact decimals: `value × from / to`, each unit's factor read digit for
/// digit. `None` when the units do not share a base.
fn conversion(value: &Number, from: &str, to: &str) -> Option<(LongDecimal, LongDecimal)> {
    let (f, t) = (scale_of(from)?, scale_of(to)?);
    if f.base != t.base {
        return None;
    }
    let factor = |text: &str| LongDecimal::of_number(&text.parse().ok()?);
    let num = LongDecimal::of_number(value)?
        .mul(&factor(f.num)?)?
        .mul(&factor(t.den)?)?
        .scaled(i64::from(f.exp) - i64::from(t.exp))?;
    let den = factor(f.den)?.mul(&factor(t.num)?)?;
    Some((num, den))
}

/// The magnitude of `value` expressed in `to`, exactly: `1 'mg'` is 0.001
/// 'g' and `1 '[lb_av]'` 453.59237 'g'. [`Quotient::Endless`] for a
/// conversion with no end (1 'min' is 0.01666… 'h'). `None` when the units
/// do not convert, as for [`convert_quantity`].
pub fn convert_exact(value: &Number, from: &str, to: &str) -> Option<Quotient> {
    if from == to {
        return Some(Quotient::Exact(LongDecimal::of_number(value)?));
    }
    let (num, den) = conversion(value, from, to)?;
    num.div(&den)
}

/// The magnitude of `value` expressed in `to`, to `places` digits after
/// the point, a half rounding away from zero, whether or not the
/// conversion ends.
pub fn convert_rounded(value: &Number, from: &str, to: &str, places: i64) -> Option<LongDecimal> {
    if from == to {
        return Some(LongDecimal::of_number(value)?.rounded(places));
    }
    let (num, den) = conversion(value, from, to)?;
    num.div_rounded(&den, places)
}

/// The order of `a` in `ua` against `b` in `ub`, by value. In one unit
/// numbers are ordered digit for digit (see [`compare_numbers`]); across
/// two, the same when each converts exactly into the other's unit (`4 'g'`
/// and `4000 'mg'`). When either conversion has no end (minutes into hours,
/// days into weeks) the two are compared as floating point compares them,
/// as before: `(1 week + 1 day) = 8 days` is true, though the sum, 1.142857…
/// weeks, is rounded. Both are then put in the same unit whichever order
/// they come in, the smaller of the two, so that `a = b` and `b = a`, or
/// `a < b` and `b > a`, always agree. `None` when the units do not convert.
pub fn compare_quantities(a: &Number, ua: &str, b: &Number, ub: &str) -> Option<Ordering> {
    if ua == ub {
        return compare_numbers(a, b);
    }
    let b_in_ua = convert_exact(b, ub, ua)?;
    let a_in_ub = convert_exact(a, ua, ub)?;
    if let (Quotient::Exact(b_in_ua), Quotient::Exact(_)) = (&b_in_ua, &a_in_ub) {
        return Some(LongDecimal::of_number(a)?.cmp_value(b_in_ua));
    }
    // One unit for both, whatever the order: the smaller one, or by name
    // for two of the same size.
    let ua_per_ub = convert_quantity(1.0, ub, ua)?;
    let in_ua = if ua_per_ub > 1.0 { true } else if ua_per_ub < 1.0 { false } else { ua <= ub };
    let (a, b) = (a.as_f64()?, b.as_f64()?);
    if in_ua {
        a.partial_cmp(&convert_quantity(b, ub, ua)?)
    } else {
        convert_quantity(a, ua, ub)?.partial_cmp(&b)
    }
}

/// Calendar durations have UCUM equivalents; FHIRPath treats `1 day` and
/// `1 'd'` as the same quantity.
pub fn ucum_for_time_unit(word: &str) -> Option<&'static str> {
    Some(match word.trim_end_matches('s') {
        "year" => "a",
        "month" => "mo",
        "week" => "wk",
        "day" => "d",
        "hour" => "h",
        "minute" => "min",
        "second" => "s",
        "millisecond" => "ms",
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Decimals
// ---------------------------------------------------------------------------

/// The digits after the point a number was written with: `6.30` has 2,
/// trailing zero included. An exponent moves the point (`1.5e-3` has 4),
/// and can leave the last digit written left of it (`9.5e2` has -1: its
/// last digit is the tens). A JSON number keeps the digits it was read with,
/// from a resource or a literal alike, so this is the precision the author
/// wrote; a number computed here carries the shortest text that reads back
/// as its double.
///
/// Counted wide, and saturating rather than wrong: an exponent beyond any
/// integer (`1.5e-99999999999999999999`) still moves the point as far as a
/// count can say. Such an exponent used to read as none at all, which made
/// the value 1.5. Callers that need a 32-bit count check that it fits.
pub fn written_scale(n: &Number) -> i64 {
    let text = n.to_string();
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(i) => {
            let e = &text[i + 1..];
            let saturated = if e.starts_with('-') { i64::MIN } else { i64::MAX };
            (&text[..i], e.parse::<i64>().unwrap_or(saturated))
        }
        None => (text.as_str(), 0),
    };
    let fraction = mantissa.split_once('.').map_or(0, |(_, f)| f.len() as i64);
    fraction.saturating_sub(exponent)
}

/// Most digits after the point an exact result is written with. Only
/// values with many leading zeros get near it; past it, a result of
/// arithmetic is empty, as an integer that overflows is, rather than a
/// number of unbounded length.
pub const MAX_EXACT_SCALE: i32 = 1_000;

/// A decimal held exactly, as `mantissa / 10^scale`: the boundary
/// functions and decimal arithmetic work on it without a double's
/// rounding, and keep the digits a decimal was written with. `scale` is
/// below zero for a number whose last digit sits left of the point
/// (`9.5e2` is 95 at scale -1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exact {
    mantissa: i128,
    scale: i32,
}

impl Exact {
    /// A JSON number, digit for digit as it was written: `6.30` is 630 at
    /// scale 2 and `1.5e-3` is 15 at scale 4. Nothing goes through a
    /// double, so a value with more digits than one holds stays exact.
    /// `None` past 38 digits or for a scale beyond 32 bits.
    pub fn of_number(n: &Number) -> Option<Exact> {
        let text = n.to_string();
        let mantissa_text = text.split(['e', 'E']).next().unwrap_or("");
        let (negative, digits) = match mantissa_text.strip_prefix('-') {
            Some(d) => (true, d),
            None => (false, mantissa_text),
        };
        let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
        let mut mantissa: i128 = 0;
        for c in int.chars().chain(frac.chars()) {
            mantissa = mantissa.checked_mul(10)?.checked_add(c.to_digit(10)? as i128)?;
        }
        Some(Exact { mantissa: if negative { -mantissa } else { mantissa }, scale: i32::try_from(written_scale(n)).ok()? })
    }

    /// Both values written to the finer of their two scales.
    fn aligned(self, other: Exact) -> Option<(i128, i128, i32)> {
        let scale = self.scale.max(other.scale);
        let widen = |e: Exact| -> Option<i128> {
            let up = u32::try_from(scale.checked_sub(e.scale)?).ok()?;
            e.mantissa.checked_mul(10i128.checked_pow(up)?)
        };
        Some((widen(self)?, widen(other)?, scale))
    }

    /// `self + other`, to the finer scale of the two: `6.30 + 1.00` is
    /// 7.30. `None` when the digits do not fit, as for the other
    /// operations below.
    pub fn add(self, other: Exact) -> Option<Exact> {
        let (a, b, scale) = self.aligned(other)?;
        Some(Exact { mantissa: a.checked_add(b)?, scale })
    }

    pub fn sub(self, other: Exact) -> Option<Exact> {
        let (a, b, scale) = self.aligned(other)?;
        Some(Exact { mantissa: a.checked_sub(b)?, scale })
    }

    /// `self * other`, with the digits of both: `6.30 * 2` is 12.60.
    pub fn mul(self, other: Exact) -> Option<Exact> {
        Some(Exact { mantissa: self.mantissa.checked_mul(other.mantissa)?, scale: self.scale.checked_add(other.scale)? })
    }

    /// The remainder of the truncated division (the sign of `self`), to the
    /// finer scale: `7.30 mod 2` is 1.30. `None` for a zero divisor.
    pub fn rem(self, other: Exact) -> Option<Exact> {
        let (a, b, scale) = self.aligned(other)?;
        Some(Exact { mantissa: a.checked_rem(b)?, scale })
    }

    /// The truncated quotient, a whole number: `7.5 div 2` is 3. `None`
    /// for a zero divisor.
    pub fn quotient(self, other: Exact) -> Option<Exact> {
        let (a, b, _) = self.aligned(other)?;
        Some(Exact { mantissa: a.checked_div(b)?, scale: 0 })
    }

    /// The value to `places` digits after the point, a half rounding away
    /// from zero: `1.005` to 2 places is 1.01 (a double holds 1.00499…),
    /// and `6.30` stays 6.30. The result has exactly `places` digits, so
    /// `7.3` to 2 places is 7.30. A negative `places` rounds left of the
    /// point (`951` to -1 places is 950).
    pub fn round(self, places: i32) -> Option<Exact> {
        if places >= self.scale {
            let up = u32::try_from(places.checked_sub(self.scale)?).ok()?;
            let mantissa = self.mantissa.checked_mul(10i128.checked_pow(up)?)?;
            return Some(Exact { mantissa, scale: places });
        }
        let down = u32::try_from(self.scale.checked_sub(places)?).ok()?;
        let magnitude = self.mantissa.unsigned_abs();
        // A divisor past what the mantissa can reach leaves less than half
        // a unit: the value rounds to zero.
        let q = match 10u128.checked_pow(down) {
            Some(div) => {
                let (q, r) = (magnitude / div, magnitude % div);
                if r >= div - r { q + 1 } else { q }
            }
            None => 0,
        };
        let q = i128::try_from(q).ok()?;
        Some(Exact { mantissa: if self.mantissa < 0 { -q } else { q }, scale: places })
    }

    /// The whole part (towards zero), and the sign of what is left over:
    /// `-7.30` is -7 and `Less`. `None` when the whole part does not fit.
    pub fn truncated(self) -> Option<(i128, Ordering)> {
        if self.mantissa == 0 {
            return Some((0, Ordering::Equal));
        }
        if self.scale <= 0 {
            let up = u32::try_from(self.scale.checked_neg()?).ok()?;
            return Some((self.mantissa.checked_mul(10i128.checked_pow(up)?)?, Ordering::Equal));
        }
        let Some(div) = 10i128.checked_pow(u32::try_from(self.scale).ok()?) else {
            // More digits after the point than the mantissa holds: under 1.
            return Some((0, self.mantissa.cmp(&0)));
        };
        Some((self.mantissa / div, (self.mantissa % div).cmp(&0)))
    }

    /// Half a unit of the last digit below (`high` false) or above the
    /// value, to `precision` digits after the point. Cutting to fewer
    /// digits than that carries rounds away from zero on the side the
    /// boundary points to (a negative low, a positive high) and towards
    /// zero on the other, as the HL7 test suite expects.
    pub fn boundary(self, precision: u32, high: bool) -> Option<Exact> {
        let scale = self.scale.checked_add(1)?;
        let precision = i32::try_from(precision).ok()?;
        let v = self.mantissa.checked_mul(10)?.checked_add(if high { 5 } else { -5 })?;
        if precision >= scale {
            let up = u32::try_from(precision.checked_sub(scale)?).ok()?;
            let mantissa = v.checked_mul(10i128.checked_pow(up)?)?;
            return Some(Exact { mantissa, scale: precision });
        }
        let div = 10i128.checked_pow(u32::try_from(scale.checked_sub(precision)?).ok()?)?;
        let (q, r) = (v.abs() / div, v.abs() % div);
        let outward = (high && v > 0) || (!high && v < 0);
        let q = if outward && r * 2 >= div { q + 1 } else { q };
        Some(Exact { mantissa: if v < 0 { -q } else { q }, scale: precision })
    }

    /// The value as a JSON decimal written to its scale, so the digits stay
    /// what they are: `1.58650000`, `7.30`. With no digit after the point
    /// it is written `945.0`: JSON tells a decimal from an integer only by
    /// its point, and the result is a Decimal.
    pub fn to_value(self) -> Option<Value> {
        self.to_number(true, 0).map(Value::Number)
    }

    /// The value to `places` digits after the point (see
    /// [`round`](Self::round)), as a JSON decimal written with exactly
    /// that many. A value with fewer digits is only written out with
    /// zeros, whatever its length: `7.3` to 2 places is 7.30, and
    /// `1.5` to 50 places is 1.5 and 49 zeros.
    pub fn rounded_value(self, places: i32) -> Option<Value> {
        let written = self.scale.max(0);
        if places >= written {
            let zeros = usize::try_from(places.checked_sub(written)?).ok()?;
            return self.to_number(true, zeros).map(Value::Number);
        }
        self.round(places)?.to_value()
    }

    /// As [`to_value`](Self::to_value), but with no point added to a whole
    /// number: a quantity's magnitude, where `4 'mg'` reads better than
    /// `4.0 'mg'`.
    pub fn to_magnitude(self) -> Option<Value> {
        self.to_number(false, 0).map(Value::Number)
    }

    /// Written to its scale, then `zeros` more zeros after the point.
    fn to_number(self, point: bool, zeros: usize) -> Option<Number> {
        // A last digit left of the point is written out in full: 950.
        let (mantissa, places) = if self.scale < 0 {
            let up = u32::try_from(self.scale.checked_neg()?).ok()?;
            (self.mantissa.checked_mul(10i128.checked_pow(up)?)?, 0)
        } else if self.scale > MAX_EXACT_SCALE {
            return None;
        } else {
            (self.mantissa, self.scale as usize)
        };
        if places.checked_add(zeros)? > MAX_EXACT_SCALE as usize {
            return None;
        }
        let digits = format!("{:0>width$}", mantissa.unsigned_abs(), width = places + 1);
        let (int, frac) = digits.split_at(digits.len() - places);
        let frac = format!("{}{}", frac, "0".repeat(zeros));
        let sign = if mantissa < 0 { "-" } else { "" };
        let text = match (frac.is_empty(), point) {
            (false, _) => format!("{}{}.{}", sign, int, frac),
            (true, true) => format!("{}{}.0", sign, int),
            (true, false) => format!("{}{}", sign, int),
        };
        text.parse().ok()
    }
}

/// Most digits [`LongDecimal`] arithmetic works with, in an operand
/// lined up with the other one or in a result. A result arithmetic can
/// write has at most 309 digits before the point (what a double reaches)
/// and [`MAX_EXACT_SCALE`] after it; past this bound the work is not done
/// and the result is empty.
pub const MAX_LONG_DIGITS: usize = 2_048;

/// A decimal of any length, for what [`Exact`] cannot hold: more than 38
/// digits, or a point further away than 32 bits count. `digits` is the
/// magnitude, last digit first and no zero on top, and `exponent` the
/// power of ten of that last digit: `6.30` is 0, 3, 6 at exponent -2.
/// Zero has no digits, and keeps its exponent (`0.00`).
#[derive(Debug, Clone, PartialEq)]
pub struct LongDecimal {
    negative: bool,
    digits: Vec<u8>,
    exponent: i64,
}

impl LongDecimal {
    /// A JSON number, digit for digit as it was written. `None` for an
    /// exponent beyond 64 bits.
    pub fn of_number(n: &Number) -> Option<LongDecimal> {
        let text = n.to_string();
        let (mantissa, exponent) = match text.find(['e', 'E']) {
            Some(i) => (&text[..i], text[i + 1..].parse::<i64>().ok()?),
            None => (text.as_str(), 0),
        };
        let (negative, unsigned) = match mantissa.strip_prefix('-') {
            Some(d) => (true, d),
            None => (false, mantissa),
        };
        let (int, frac) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let exponent = exponent.checked_sub(i64::try_from(frac.len()).ok()?)?;
        let mut digits = Vec::with_capacity(int.len() + frac.len());
        for b in int.bytes().chain(frac.bytes()).rev() {
            if !b.is_ascii_digit() {
                return None;
            }
            digits.push(b - b'0');
        }
        Some(LongDecimal::new(negative, digits, exponent))
    }

    fn new(negative: bool, mut digits: Vec<u8>, exponent: i64) -> LongDecimal {
        trim(&mut digits);
        LongDecimal { negative: negative && !digits.is_empty(), digits, exponent }
    }

    /// The order of the two values, whatever their digits: `1.0` and
    /// `1.00` are equal, `1.00000000000000000001` is above 1.
    pub fn cmp_value(&self, other: &LongDecimal) -> Ordering {
        let sign = |d: &LongDecimal| match (d.digits.is_empty(), d.negative) {
            (true, _) => 0,
            (false, true) => -1,
            (false, false) => 1,
        };
        match sign(self).cmp(&sign(other)) {
            Ordering::Equal if self.digits.is_empty() => Ordering::Equal,
            Ordering::Equal => {
                let magnitude = self.cmp_magnitude(other);
                if self.negative { magnitude.reverse() } else { magnitude }
            }
            unequal => unequal,
        }
    }

    /// The order of two magnitudes, neither zero: the power of ten of the
    /// first digit, then the digits from the top, a shorter run of them
    /// read on with zeros.
    fn cmp_magnitude(&self, other: &LongDecimal) -> Ordering {
        let top = |d: &LongDecimal| i128::from(d.exponent) + d.digits.len() as i128;
        match top(self).cmp(&top(other)) {
            Ordering::Equal => {}
            unequal => return unequal,
        }
        let (mut a, mut b) = (self.digits.iter().rev(), other.digits.iter().rev());
        loop {
            match (a.next(), b.next()) {
                (None, None) => return Ordering::Equal,
                (Some(x), Some(y)) if x != y => return x.cmp(y),
                (Some(x), None) if *x != 0 => return Ordering::Greater,
                (None, Some(y)) if *y != 0 => return Ordering::Less,
                _ => {}
            }
        }
    }

    /// The magnitude written to `exponent`, at or below its own: zeros
    /// added after the last digit. `None` past [`MAX_LONG_DIGITS`].
    fn digits_at(&self, exponent: i64) -> Option<Vec<u8>> {
        if self.digits.is_empty() {
            return Some(Vec::new());
        }
        let shift = usize::try_from(self.exponent.checked_sub(exponent)?).ok()?;
        if self.digits.len().checked_add(shift)? > MAX_LONG_DIGITS {
            return None;
        }
        let mut digits = vec![0; shift];
        digits.extend_from_slice(&self.digits);
        Some(digits)
    }

    /// `self + other`, to the finer exponent of the two, as [`Exact::add`].
    pub fn add(&self, other: &LongDecimal) -> Option<LongDecimal> {
        let exponent = self.exponent.min(other.exponent);
        let (a, b) = (self.digits_at(exponent)?, other.digits_at(exponent)?);
        let (negative, digits) = if self.negative == other.negative {
            (self.negative, magnitude_add(&a, &b))
        } else {
            match magnitude_cmp(&a, &b) {
                Ordering::Greater => (self.negative, magnitude_sub(&a, &b)),
                Ordering::Less => (other.negative, magnitude_sub(&b, &a)),
                Ordering::Equal => (false, Vec::new()),
            }
        };
        Some(LongDecimal::new(negative, digits, exponent))
    }

    pub fn sub(&self, other: &LongDecimal) -> Option<LongDecimal> {
        let negated = LongDecimal { negative: !other.negative && !other.digits.is_empty(), ..other.clone() };
        self.add(&negated)
    }

    /// `self * other`, with the digits of both, as [`Exact::mul`].
    pub fn mul(&self, other: &LongDecimal) -> Option<LongDecimal> {
        let exponent = self.exponent.checked_add(other.exponent)?;
        if self.digits.len().max(other.digits.len()) > MAX_LONG_DIGITS {
            return None;
        }
        let digits = magnitude_mul(&self.digits, &other.digits);
        (digits.len() <= MAX_LONG_DIGITS).then(|| LongDecimal::new(self.negative != other.negative, digits, exponent))
    }

    /// The truncated quotient, a whole number, and the remainder, which
    /// has the sign of `self` and the finer exponent of the two: as
    /// [`Exact::quotient`] and [`Exact::rem`]. `None` for a zero divisor.
    pub fn div_rem(&self, other: &LongDecimal) -> Option<(LongDecimal, LongDecimal)> {
        if other.digits.is_empty() {
            return None;
        }
        let exponent = self.exponent.min(other.exponent);
        let (a, b) = (self.digits_at(exponent)?, other.digits_at(exponent)?);
        let (quotient, remainder) = magnitude_div_rem(&a, &b);
        Some((
            LongDecimal::new(self.negative != other.negative, quotient, 0),
            LongDecimal::new(self.negative, remainder, exponent),
        ))
    }

    /// The value to `places` digits after the point, a half rounding away
    /// from zero; one with no more digits than that stays as it is.
    pub fn rounded(&self, places: i64) -> LongDecimal {
        let Some(target) = places.checked_neg().filter(|t| *t > self.exponent) else {
            return self.clone();
        };
        // Digits dropped: at least one, as the target is above the exponent.
        let dropped = usize::try_from(target.abs_diff(self.exponent)).unwrap_or(usize::MAX);
        if dropped > self.digits.len() {
            return LongDecimal::new(self.negative, Vec::new(), target);
        }
        let kept = &self.digits[dropped..];
        let digits = if self.digits[dropped - 1] >= 5 { magnitude_add(kept, &[1]) } else { kept.to_vec() };
        LongDecimal::new(self.negative, digits, target)
    }

    /// The value to exactly `places` digits after the point: rounded as
    /// [`rounded`](Self::rounded) when it has more, written out with zeros
    /// when it has fewer (`7.3` to 2 places is 7.30), as
    /// [`Exact::rounded_value`]. `None` past [`MAX_LONG_DIGITS`].
    pub fn to_places(&self, places: i64) -> Option<LongDecimal> {
        let target = places.checked_neg()?;
        if target >= self.exponent {
            return Some(self.rounded(places));
        }
        Some(LongDecimal { negative: self.negative, digits: self.digits_at(target)?, exponent: target })
    }

    /// The whole part (towards zero), and the sign of what is left over:
    /// `-7.30` is -7 and `Less`, as [`Exact::truncated`]. `None` when the
    /// whole part does not fit.
    pub fn truncated(&self) -> Option<(i128, Ordering)> {
        // The digits right of the point, of those written.
        let fraction = usize::try_from(self.exponent.min(0).unsigned_abs()).unwrap_or(usize::MAX).min(self.digits.len());
        let rest = match (self.digits[..fraction].iter().any(|d| *d != 0), self.negative) {
            (false, _) => Ordering::Equal,
            (true, true) => Ordering::Less,
            (true, false) => Ordering::Greater,
        };
        let whole = &self.digits[fraction..];
        if whole.is_empty() {
            return Some((0, rest));
        }
        let mut n: i128 = 0;
        for d in whole.iter().rev() {
            n = n.checked_mul(10)?.checked_add(i128::from(*d))?;
        }
        // A last digit left of the point: the zeros after it.
        let zeros = u32::try_from(self.exponent.max(0)).ok()?;
        n = n.checked_mul(10i128.checked_pow(zeros)?)?;
        Some((if self.negative { -n } else { n }, rest))
    }

    /// Times 10^`power`: the same digits, the point moved.
    fn scaled(&self, power: i64) -> Option<LongDecimal> {
        Some(LongDecimal { exponent: self.exponent.checked_add(power)?, ..self.clone() })
    }

    /// Whether a double holds the value, every digit of it: at most 15
    /// significant ones (zeros after the last are not counted), within
    /// its normal range. Floating point on two such values rounds once,
    /// in the last of the digits it shows.
    pub fn fits_double(&self) -> bool {
        let zeros = self.digits.iter().take_while(|d| **d == 0).count();
        let significant = self.digits.len() - zeros;
        if significant == 0 {
            return true;
        }
        // The power of ten of the first digit.
        let top = i128::from(self.exponent) + self.digits.len() as i128 - 1;
        significant <= 15 && (-307..=307).contains(&top)
    }

    /// `self / other`, every digit of it, when the quotient ends: with the
    /// digits of `self` less those of `other` where that is enough
    /// (`6.30 / 2` is 3.15, `4.0 / 2.0` is 2, `0.3 / 0.1` is 3), else with
    /// as many as it takes (`1 / 8` is 0.125), as decimal floating point
    /// (IEEE 754) writes a quotient. [`Quotient::Endless`] when it never
    /// ends (`1 / 3`). `None` for a zero divisor, and past
    /// [`MAX_LONG_DIGITS`].
    pub fn div(&self, other: &LongDecimal) -> Option<Quotient> {
        if other.digits.is_empty() {
            return None;
        }
        let ideal = self.exponent.checked_sub(other.exponent)?;
        if self.digits.is_empty() {
            return Some(Quotient::Exact(LongDecimal::new(false, Vec::new(), ideal)));
        }
        // a / b ends when b, rid of its factors 2 and 5, divides a. Then
        // a × 10^k / b is whole, for k the larger count of the two factors,
        // and it is not whole for any k when the quotient never ends.
        let mut rest = other.digits.clone();
        let mut count = |factor: u8| {
            let mut times = 0usize;
            while rest[0] % factor == 0 && times <= MAX_LONG_DIGITS {
                rest = magnitude_div_small(&rest, factor);
                times += 1;
            }
            times
        };
        let k = count(2).max(count(5));
        if self.digits.len().checked_add(k)? > MAX_LONG_DIGITS {
            return None;
        }
        let mut a = vec![0; k];
        a.extend_from_slice(&self.digits);
        let (quotient, remainder) = magnitude_div_rem(&a, &other.digits);
        if !remainder.is_empty() {
            return Some(Quotient::Endless);
        }
        // Zeros past the ideal exponent go: 4.0 / 2.0 is 2, not 2.00.
        let dropped = quotient.iter().take_while(|d| **d == 0).count().min(k);
        let exponent = ideal.checked_sub(i64::try_from(k - dropped).ok()?)?;
        Some(Quotient::Exact(LongDecimal::new(self.negative != other.negative, quotient[dropped..].to_vec(), exponent)))
    }

    /// `self / other` to `places` digits after the point, a half rounding
    /// away from zero, whether or not the quotient ends. `None` for a zero
    /// divisor, and past [`MAX_LONG_DIGITS`].
    pub fn div_rounded(&self, other: &LongDecimal, places: i64) -> Option<LongDecimal> {
        if other.digits.is_empty() {
            return None;
        }
        // self / other is a / b × 10^(ea - eb): to `places` digits, it is
        // a × 10^shift / b, rounded to a whole number.
        let shift = self.exponent.checked_sub(other.exponent)?.checked_add(places)?;
        let padded = |digits: &[u8], zeros: i64| -> Option<Vec<u8>> {
            let zeros = usize::try_from(zeros).ok()?;
            if digits.len().checked_add(zeros)? > MAX_LONG_DIGITS {
                return None;
            }
            let mut out = vec![0; zeros];
            out.extend_from_slice(digits);
            Some(out)
        };
        let (a, b) = if shift >= 0 {
            (padded(&self.digits, shift)?, other.digits.clone())
        } else {
            (self.digits.clone(), padded(&other.digits, shift.checked_neg()?)?)
        };
        let (quotient, remainder) = magnitude_div_rem(&a, &b);
        // Half the divisor or more left over rounds away from zero.
        let twice = magnitude_add(&remainder, &remainder);
        let quotient = if magnitude_cmp(&twice, &b) == Ordering::Less { quotient } else { magnitude_add(&quotient, &[1]) };
        Some(LongDecimal::new(self.negative != other.negative, quotient, places.checked_neg()?))
    }

    /// The value as a JSON decimal written to its exponent, as
    /// [`Exact::to_value`]. `None` for more than [`MAX_EXACT_SCALE`] digits
    /// after the point, and for a value beyond what a double holds: other
    /// operations could not read it as a number.
    pub fn to_value(&self) -> Option<Value> {
        self.to_number(true).map(Value::Number)
    }

    /// As [`to_value`](Self::to_value), with no point added to a whole
    /// number: a quantity's magnitude.
    pub fn to_magnitude(&self) -> Option<Value> {
        self.to_number(false).map(Value::Number)
    }

    fn to_number(&self, point: bool) -> Option<Number> {
        if self.exponent < -i64::from(MAX_EXACT_SCALE) {
            return None;
        }
        let places = usize::try_from(self.exponent.min(0).unsigned_abs()).ok()?;
        // A last digit left of the point is written out in full: 950.
        let zeros = if self.digits.is_empty() { 0 } else { usize::try_from(self.exponent.max(0)).ok()? };
        if self.digits.len().checked_add(zeros)? > MAX_LONG_DIGITS {
            return None;
        }
        let mut all: String = self.digits.iter().rev().map(|d| char::from(b'0' + d)).collect();
        all.push_str(&"0".repeat(zeros));
        if all.len() <= places {
            all = format!("{}{}", "0".repeat(places + 1 - all.len()), all);
        }
        let (int, frac) = all.split_at(all.len() - places);
        let sign = if self.negative { "-" } else { "" };
        let text = match (frac.is_empty(), point) {
            (false, _) => format!("{}{}.{}", sign, int, frac),
            (true, true) => format!("{}{}.0", sign, int),
            (true, false) => format!("{}{}", sign, int),
        };
        let n: Number = text.parse().ok()?;
        n.as_f64().map(|_| n)
    }
}

/// What dividing one decimal by another gives (see [`LongDecimal::div`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Quotient {
    /// The quotient, every digit of it.
    Exact(LongDecimal),
    /// A quotient whose digits never end (`1 / 3`): any written form of it
    /// is rounded.
    Endless,
}

/// Digits with the zeros on top taken off.
fn trim(digits: &mut Vec<u8>) {
    while digits.last() == Some(&0) {
        digits.pop();
    }
}

/// The order of two magnitudes with no zero on top.
fn magnitude_cmp(a: &[u8], b: &[u8]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn magnitude_add(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut carry = 0;
    for i in 0..a.len().max(b.len()) {
        let sum = a.get(i).copied().unwrap_or(0) + b.get(i).copied().unwrap_or(0) + carry;
        out.push(sum % 10);
        carry = sum / 10;
    }
    if carry > 0 {
        out.push(carry);
    }
    out
}

/// `a - b`, for `a` at least `b`.
fn magnitude_sub(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0;
    for (i, &x) in a.iter().enumerate() {
        let y = b.get(i).copied().unwrap_or(0) + borrow;
        let (digit, next) = if x >= y { (x - y, 0) } else { (x + 10 - y, 1) };
        out.push(digit);
        borrow = next;
    }
    trim(&mut out);
    out
}

fn magnitude_mul(a: &[u8], b: &[u8]) -> Vec<u8> {
    // Each column adds at most MAX_LONG_DIGITS products of two digits.
    let mut columns = vec![0u32; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            columns[i + j] += u32::from(x) * u32::from(y);
        }
    }
    let mut out = Vec::with_capacity(columns.len() + 1);
    let mut carry = 0u32;
    for column in columns {
        let total = column + carry;
        out.push((total % 10) as u8);
        carry = total / 10;
    }
    while carry > 0 {
        out.push((carry % 10) as u8);
        carry /= 10;
    }
    trim(&mut out);
    out
}

/// `a / d` for a one-digit `d` that divides it: long division from the
/// top, with the zeros on top taken off.
fn magnitude_div_small(a: &[u8], d: u8) -> Vec<u8> {
    let mut out = vec![0; a.len()];
    let mut carry = 0u8;
    for i in (0..a.len()).rev() {
        let n = carry * 10 + a[i];
        out[i] = n / d;
        carry = n % d;
    }
    trim(&mut out);
    out
}

/// Long division, from the top digit of `a`: the truncated quotient and
/// the remainder. `b` is not zero.
fn magnitude_div_rem(a: &[u8], b: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut quotient = vec![0; a.len()];
    let mut remainder: Vec<u8> = Vec::new();
    for i in (0..a.len()).rev() {
        remainder.insert(0, a[i]);
        trim(&mut remainder);
        let mut times = 0;
        while magnitude_cmp(&remainder, b) != Ordering::Less {
            remainder = magnitude_sub(&remainder, b);
            times += 1;
        }
        quotient[i] = times;
    }
    trim(&mut quotient);
    (quotient, remainder)
}

/// The order of two numbers by value, digits and all. A double keeps the
/// order of the values it rounds (`1.00000000000000000001` and 1 both
/// become 1.0, never the other way round), so only two numbers it cannot
/// tell apart, or one beyond its range, are compared digit by digit.
/// `None` for a number whose exponent goes beyond 64 bits.
pub fn compare_numbers(a: &Number, b: &Number) -> Option<Ordering> {
    if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
        if x != y {
            return x.partial_cmp(&y);
        }
    }
    Some(LongDecimal::of_number(a)?.cmp_value(&LongDecimal::of_number(b)?))
}

/// A number written as FHIRPath converts one from a string,
/// `(\+|-)?\d+(\.\d+)?`, with the digits as written: `'6.30'` is 6.30, not
/// the double 6.3. `decimal` writes a whole number with a point (`6.0`),
/// as JSON tells a Decimal by it; without it a whole number stays an
/// integer, as a quantity's magnitude does. `None` for any other text (an
/// exponent, `NaN`, `inf`) and for a value no double holds.
pub fn number_from_text(s: &str, decimal: bool) -> Option<Number> {
    let (sign, digits) = match s.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", s.strip_prefix('+').unwrap_or(s)),
    };
    let (int, frac) = match digits.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (digits, None),
    };
    let all_digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(int) || frac.is_some_and(|f| !all_digits(f)) {
        return None;
    }
    // JSON takes no leading zeros: `'007.50'` is 7.50.
    let int = match int.trim_start_matches('0') {
        "" => "0",
        rest => rest,
    };
    let text = match (frac, decimal) {
        (Some(f), _) => format!("{}{}.{}", sign, int, f),
        (None, true) => format!("{}{}.0", sign, int),
        (None, false) => format!("{}{}", sign, int),
    };
    let n: Number = text.parse().ok()?;
    n.as_f64().is_some().then_some(n)
}

/// A number as `toString()` writes it: the digits it was written with, in
/// the plain form a string converts back from. A resource may write a
/// decimal with an exponent (`9.5e2`, `1.5E-3`); that is 950 and 0.0015
/// here, as `toDecimal()` and `toQuantity()` read only the plain form. A
/// value whose plain form would run past a thousand zeros keeps its text.
pub fn decimal_text(n: &Number) -> String {
    let text = n.to_string();
    plain_notation(&text).unwrap_or(text)
}

fn plain_notation(text: &str) -> Option<String> {
    let i = text.find(['e', 'E'])?;
    let exponent: i64 = text[i + 1..].parse().ok()?;
    let (sign, mantissa) = match text[..i].strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", &text[..i]),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{}{}", int, frac);
    let len = digits.len() as i64;
    // Where the point falls, counted in digits from the first one written.
    let point = (int.len() as i64).checked_add(exponent)?;
    let limit = i64::from(MAX_EXACT_SCALE);
    if point < -limit || point.checked_sub(len)? > limit {
        return None;
    }
    let plain = if point <= 0 {
        format!("0.{}{}", "0".repeat(point.unsigned_abs() as usize), digits)
    } else if point >= len {
        format!("{}{}", digits, "0".repeat((point - len) as usize))
    } else {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{}.{}", whole, fraction)
    };
    // Leading zeros of the whole part go, as in any number (`0.15e1` is 1.5).
    let (whole, fraction) = match plain.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (plain.as_str(), None),
    };
    let whole = match whole.trim_start_matches('0') {
        "" => "0",
        rest => rest,
    };
    Some(match fraction {
        Some(f) => format!("{}{}.{}", sign, whole, f),
        None => format!("{}{}", sign, whole),
    })
}

/// `-n`, keeping the digits `n` was written with (`-6.30`, not `-6.3`).
pub fn negated(n: &Number) -> Number {
    if let Some(i) = n.as_i64().and_then(i64::checked_neg) {
        return Number::from(i);
    }
    let text = n.to_string();
    let flipped = match text.strip_prefix('-') {
        Some(positive) => positive.to_string(),
        None => format!("-{}", text),
    };
    flipped
        .parse()
        .ok()
        .or_else(|| n.as_f64().and_then(|f| Number::from_f64(-f)))
        .unwrap_or_else(|| n.clone())
}

// ---------------------------------------------------------------------------
// Date / time
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalKind {
    Date,
    DateTime,
    Time,
}

/// A partial-precision date, dateTime or time.
///
/// FHIR allows any prefix of a timestamp (`2015`, `2015-02`, `2015-02-04`,
/// …), and FHIRPath says comparing two values whose precisions differ is
/// *indeterminate* — it returns the empty collection rather than a guess —
/// unless they already differ at a precision both carry.
#[derive(Debug, Clone)]
pub struct Temporal {
    pub kind: TemporalKind,
    /// Components in descending significance, normalised to UTC-naive text:
    /// year, month, day, hour, minute, second (with fraction).
    parts: Vec<String>,
    /// Timezone offset in minutes, when the literal carried one.
    offset: Option<i32>,
}

fn matches_temporal(v: &Value, kind: TemporalKind) -> bool {
    v.as_str()
        .and_then(as_temporal)
        .is_some_and(|t| t.kind == kind)
}

/// Parse a time for the explicit `toTime()` / `convertsToTime()`
/// conversions, which accept a bare hour (`'14'`) that [`as_temporal`]
/// deliberately does not — otherwise every two-digit string in a resource
/// would infer as a Time.
pub fn as_time_lenient(s: &str) -> Option<Temporal> {
    if let Some(t) = as_temporal(s) {
        return (t.kind == TemporalKind::Time).then_some(t);
    }
    let body = s.strip_prefix('T').unwrap_or(s);
    if body.len() == 2 && body.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Temporal {
            kind: TemporalKind::Time,
            parts: vec![body.to_string()],
            offset: None,
        });
    }
    None
}

/// Parse a FHIR/FHIRPath date, dateTime or time literal. Returns `None` for
/// anything that is not shaped like one, so ordinary strings stay strings.
pub fn as_temporal(s: &str) -> Option<Temporal> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }

    if let Some(time) = s.strip_prefix('T') {
        let (parts, offset) = split_time(time)?;
        return Some(Temporal {
            kind: TemporalKind::Time,
            parts,
            offset,
        });
    }

    // A bare time, as written in FHIR `time` elements.
    if s.as_bytes()[0].is_ascii_digit() && s.contains(':') && !s.contains('-') {
        let (parts, offset) = split_time(s)?;
        return Some(Temporal {
            kind: TemporalKind::Time,
            parts,
            offset,
        });
    }

    let (date_part, time_part) = match s.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (s, None),
    };

    let mut parts = split_date(date_part)?;
    let mut offset = None;
    if let Some(t) = time_part {
        // A trailing 'T' with nothing after it is a DateTime at date
        // precision: `@2015T`, `@2015-02-04T`.
        if !t.is_empty() {
            let (tp, off) = split_time(t)?;
            parts.extend(tp);
            offset = off;
        }
        return Some(Temporal {
            kind: TemporalKind::DateTime,
            parts,
            offset,
        });
    }
    Some(Temporal {
        kind: TemporalKind::Date,
        parts,
        offset,
    })
}

fn split_date(s: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    for (i, piece) in s.split('-').enumerate() {
        if i > 2 || piece.is_empty() || !piece.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let expected = if i == 0 { 4 } else { 2 };
        if piece.len() != expected {
            return None;
        }
        parts.push(piece.to_string());
    }
    // A month and a day that exist: 2015-13 and 2015-02-30 are not dates.
    if let Some(month) = parts.get(1) {
        let month: u32 = month.parse().ok()?;
        if !(1..=12).contains(&month) {
            return None;
        }
        if let Some(day) = parts.get(2) {
            let day: u32 = day.parse().ok()?;
            let year: i32 = parts[0].parse().ok()?;
            if day == 0 || day > days_in_month(year, month)? {
                return None;
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

fn split_time(s: &str) -> Option<(Vec<String>, Option<i32>)> {
    let (body, offset) = match s.find(['Z', '+']) {
        Some(i) => (&s[..i], parse_offset(&s[i..])?),
        None => {
            // A '-' can only be an offset after at least hh:mm.
            match s.rfind('-') {
                Some(i) if i > 2 => (&s[..i], parse_offset(&s[i..])?),
                _ => (s, None),
            }
        }
    };

    let mut parts = Vec::new();
    for (i, piece) in body.split(':').enumerate() {
        if i > 2 || piece.is_empty() {
            return None;
        }
        let valid = if i == 2 {
            piece.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        } else {
            piece.len() == 2 && piece.bytes().all(|b| b.is_ascii_digit())
        };
        if !valid {
            return None;
        }
        parts.push(piece.to_string());
    }
    if parts.is_empty() {
        return None;
    }
    Some((parts, offset))
}

fn parse_offset(s: &str) -> Option<Option<i32>> {
    if s == "Z" {
        return Some(Some(0));
    }
    let sign = match s.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (h, m) = s[1..].split_once(':')?;
    let h: i32 = h.parse().ok()?;
    let m: i32 = m.parse().ok()?;
    Some(Some(sign * (h * 60 + m)))
}

impl Temporal {
    /// The value with its timezone offset folded into the components, so two
    /// zoned timestamps compare as instants rather than as wall-clock text.
    ///
    /// Only possible at minute precision or finer; a zoned value that stops
    /// at the date keeps its components and stays subject to the precision
    /// rules below.
    fn normalized(&self) -> Vec<String> {
        let Some(offset) = self.offset else {
            return self.parts.clone();
        };
        if offset == 0 || self.parts.len() < 5 || self.kind == TemporalKind::Time {
            return self.parts.clone();
        }
        let (Ok(y), Ok(mo), Ok(d), Ok(h), Ok(mi)) = (
            self.parts[0].parse::<i32>(),
            self.parts[1].parse::<u32>(),
            self.parts[2].parse::<u32>(),
            self.parts[3].parse::<u32>(),
            self.parts[4].parse::<u32>(),
        ) else {
            return self.parts.clone();
        };
        let Some(naive) = chrono::NaiveDate::from_ymd_opt(y, mo, d)
            .and_then(|date| date.and_hms_opt(h, mi, 0))
        else {
            return self.parts.clone();
        };
        let Some(utc) = naive.checked_sub_signed(chrono::Duration::minutes(offset as i64)) else {
            return self.parts.clone();
        };
        let mut out = vec![
            utc.format("%Y").to_string(),
            utc.format("%m").to_string(),
            utc.format("%d").to_string(),
            utc.format("%H").to_string(),
            utc.format("%M").to_string(),
        ];
        // Seconds are unaffected by a whole-minute offset, so carry them
        // across verbatim to keep any fractional part.
        out.extend(self.parts.iter().skip(5).cloned());
        out
    }
}

impl Temporal {
    /// Rebuild the literal text, preserving the original precision and zone.
    pub fn to_literal(&self) -> String {
        let mut s = String::new();
        match self.kind {
            TemporalKind::Time => {
                s.push_str(&self.parts.join(":"));
            }
            _ => {
                let date_len = self.parts.len().min(3);
                s.push_str(&self.parts[..date_len].join("-"));
                if self.parts.len() > 3 {
                    s.push('T');
                    s.push_str(&self.parts[3..].join(":"));
                } else if self.kind == TemporalKind::DateTime {
                    // A DateTime that stops at the date still carries the 'T'.
                    s.push('T');
                }
            }
        }
        match self.offset {
            None => {}
            Some(0) => s.push('Z'),
            Some(o) => {
                let sign = if o < 0 { '-' } else { '+' };
                s.push_str(&format!("{}{:02}:{:02}", sign, o.abs() / 60, o.abs() % 60));
            }
        }
        s
    }

    /// `lowBoundary()` / `highBoundary()`: the earliest (`high` false) or
    /// latest value this one can stand for, to `precision` digits as
    /// [`Temporal::precision`] counts them (4 year, 6 month, 8 day, 10 hour,
    /// 12 minute, 14 second, 15 to 17 for one to three digits of a second;
    /// a time counts from its hour: 2, 4, 6, 7 to 9). Components it lacks
    /// take their lowest or highest value (`@2014-01-01T08.highBoundary(17)`
    /// is `08:59:59.999`, as the specification's example has it), ones
    /// beyond the precision are dropped, and a dateTime cut to its date
    /// becomes a date. A dateTime with a time part and no zone takes the
    /// extreme zones, +14:00 for the low boundary and -12:00 for the high
    /// one. `None` for a precision the kind does not have.
    pub fn boundary(&self, precision: i64, high: bool) -> Option<Temporal> {
        use TemporalKind::*;
        let (count, fraction) = match (self.kind, precision) {
            (Time, 2) | (Date | DateTime, 4) => (1, 0),
            (Time, 4) | (Date | DateTime, 6) => (2, 0),
            (Time, 6) | (Date | DateTime, 8) => (3, 0),
            (Time, 7..=9) => (3, (precision - 6) as usize),
            (DateTime, 10) => (4, 0),
            (DateTime, 12) => (5, 0),
            (DateTime, 14) => (6, 0),
            (DateTime, 15..=17) => (6, (precision - 14) as usize),
            _ => return None,
        };
        // Position of each component in year, month, day, hour, minute,
        // second order; a time starts at the hour.
        let first = if self.kind == Time { 3 } else { 0 };
        let mut parts: Vec<String> = Vec::with_capacity(count);
        for i in 0..count {
            let part = match self.parts.get(i) {
                Some(p) => p.clone(),
                None => match (first + i, high) {
                    (1 | 2, false) => "01".into(),
                    (1, true) => "12".into(),
                    (2, true) => {
                        let year: i32 = parts[0].parse().ok()?;
                        let month: u32 = parts[1].parse().ok()?;
                        format!("{:02}", days_in_month(year, month)?)
                    }
                    (3, true) => "23".into(),
                    (4 | 5, true) => "59".into(),
                    _ => "00".into(),
                },
            };
            parts.push(part);
        }
        if first + count == 6 {
            let seconds = parts.pop()?;
            let (whole, frac) = seconds.split_once('.').unwrap_or((&seconds, ""));
            parts.push(if fraction > 0 {
                let fill = if high { '9' } else { '0' };
                let frac: String = frac.chars().chain(std::iter::repeat(fill)).take(fraction).collect();
                format!("{}.{}", whole, frac)
            } else {
                whole.to_string()
            });
        }
        let (kind, offset) = match self.kind {
            DateTime if count <= 3 => (Date, None),
            DateTime => (DateTime, Some(self.offset.unwrap_or(if high { -12 * 60 } else { 14 * 60 }))),
            other => (other, self.offset),
        };
        Some(Temporal { kind, parts, offset })
    }

    /// Number of significant digits, as `precision()` reports it: 4 for a
    /// year, 6 for a month, 8 for a day, then two per time component and
    /// three for milliseconds. A time starts from its hour instead.
    pub fn precision(&self) -> i64 {
        let mut total = 0i64;
        for (i, part) in self.parts.iter().enumerate() {
            let index = if self.kind == TemporalKind::Time { i + 3 } else { i };
            total += match index {
                0 => 4,
                5 | 6 => {
                    // Seconds, possibly with a fraction.
                    match part.split_once('.') {
                        Some((_, frac)) => 2 + frac.len() as i64,
                        None => 2,
                    }
                }
                _ => 2,
            };
        }
        total
    }

    /// Add a duration of `amount` whole `unit`s, keeping the original
    /// precision. A duration counts whole units of its own unit: `+ 7.7
    /// days` moves seven days, `+ 0.1 's'` moves nothing. `amount` is
    /// `None` for a count no integer holds.
    ///
    /// Calendar units (year, month) move the corresponding component;
    /// everything else is added as elapsed time. `Ok(None)` is a result
    /// outside the years 1 to 9999 a FHIRPath date can hold: empty, as for
    /// an integer that overflows. `Err` is a quantity that is not a
    /// duration this value can take.
    pub fn add_duration(&self, amount: Option<i128>, unit: &str) -> Result<Option<Temporal>, NotADuration> {
        let canonical = ucum_for_time_unit(unit).unwrap_or(unit);

        if matches!(canonical, "a" | "mo") {
            if self.kind == TemporalKind::Time {
                return Err(NotADuration);
            }
            return Ok(amount.and_then(|n| self.add_calendar(n, canonical)));
        }

        let (factor, base) = ucum_scale(canonical).ok_or(NotADuration)?;
        if base != "s" {
            return Err(NotADuration);
        }
        // Whole nanoseconds, in a type wide enough for any amount a double
        // holds exactly times a week: no step can wrap or saturate.
        let per_unit = (factor * 1e9).round() as i128;
        Ok(amount
            .and_then(|n| n.checked_mul(per_unit))
            .and_then(|nanos| self.add_nanos(nanos)))
    }

    fn add_calendar(&self, amount: i128, unit: &str) -> Option<Temporal> {
        let mut parts = self.parts.clone();
        let years: i128 = parts.first()?.parse().ok()?;
        if unit == "a" {
            let year = in_year_range(years.checked_add(amount)?)?;
            parts[0] = format!("{:04}", year);
            // 29 February + 1 year is 28 February, as for months.
            if parts.len() >= 3 {
                let month: u32 = parts[1].parse().ok()?;
                let day: u32 = parts[2].parse().ok()?;
                parts[2] = format!("{:02}", day.min(days_in_month(year, month)?));
            }
            return Some(Temporal { parts, ..self.clone() });
        }
        // Months: only meaningful once the value carries a month.
        if parts.len() < 2 {
            return None;
        }
        let months: i128 = parts[1].parse().ok()?;
        let total = (years * 12 + (months - 1)).checked_add(amount)?;
        let year = in_year_range(total.div_euclid(12))?;
        let month = total.rem_euclid(12) as u32 + 1;
        parts[0] = format!("{:04}", year);
        parts[1] = format!("{:02}", month);
        // Clamp the day to the new month's length (31 January + 1 month).
        if parts.len() >= 3 {
            let day: u32 = parts[2].parse().ok()?;
            parts[2] = format!("{:02}", day.min(days_in_month(year, month)?));
        }
        Some(Temporal { parts, ..self.clone() })
    }

    /// Move the value by `nanos` nanoseconds of elapsed time.
    fn add_nanos(&self, nanos: i128) -> Option<Temporal> {
        use chrono::{Datelike, Duration, NaiveDate};

        // Below day precision the arithmetic is on whole days, so the value
        // keeps its shape instead of gaining components it never had.
        if self.kind != TemporalKind::Time && self.parts.len() <= 3 {
            return self.add_days(nanos / NANOS_PER_DAY);
        }

        if self.kind == TemporalKind::Time {
            // A time of day goes round the clock: only the part of the
            // duration under a day moves it.
            let (h, m, s, frac_len) = self.time_components()?;
            let base = NaiveDate::from_ymd_opt(2000, 1, 1)?.and_hms_nano_opt(h, m, s.0, s.1)?;
            let within_day = Duration::nanoseconds(nanos.rem_euclid(NANOS_PER_DAY) as i64);
            let moved = base.checked_add_signed(within_day)?;
            return Some(Temporal {
                parts: render_time(&moved, self.parts.len(), frac_len),
                ..self.clone()
            });
        }

        let (y, mo, d) = (
            self.parts[0].parse::<i32>().ok()?,
            self.parts[1].parse::<u32>().ok()?,
            self.parts[2].parse::<u32>().ok()?,
        );
        let (h, m, s, frac_len) = self.time_components()?;
        let base = NaiveDate::from_ymd_opt(y, mo, d)?.and_hms_nano_opt(h, m, s.0, s.1)?;
        // Seconds plus the nanoseconds left over: a count of nanoseconds
        // alone tops out at 292 years, short of the dates FHIRPath holds.
        let seconds = i64::try_from(nanos.div_euclid(1_000_000_000)).ok()?;
        let rest = Duration::nanoseconds(nanos.rem_euclid(1_000_000_000) as i64);
        let delta = Duration::try_seconds(seconds)?.checked_add(&rest)?;
        let moved = base.checked_add_signed(delta)?;
        in_year_range(moved.year() as i128)?;
        let mut parts = vec![
            format!("{:04}", moved.year()),
            format!("{:02}", moved.month()),
            format!("{:02}", moved.day()),
        ];
        parts.extend(render_time(&moved, self.parts.len() - 3, frac_len));
        Some(Temporal { parts, ..self.clone() })
    }

    fn add_days(&self, days: i128) -> Option<Temporal> {
        use chrono::{Datelike, Duration, NaiveDate};
        let mut parts = self.parts.clone();
        let y: i32 = parts.first()?.parse().ok()?;
        let mo: u32 = parts.get(1).and_then(|p| p.parse().ok()).unwrap_or(1);
        let d: u32 = parts.get(2).and_then(|p| p.parse().ok()).unwrap_or(1);
        let delta = Duration::try_days(i64::try_from(days).ok()?)?;
        let moved = NaiveDate::from_ymd_opt(y, mo, d)?.checked_add_signed(delta)?;
        in_year_range(moved.year() as i128)?;
        parts[0] = format!("{:04}", moved.year());
        if parts.len() > 1 {
            parts[1] = format!("{:02}", moved.month());
        }
        if parts.len() > 2 {
            parts[2] = format!("{:02}", moved.day());
        }
        Some(Temporal { parts, ..self.clone() })
    }

    /// (hour, minute, (second, nanosecond), fractional digits)
    fn time_components(&self) -> Option<(u32, u32, (u32, u32), usize)> {
        let offset = if self.kind == TemporalKind::Time { 0 } else { 3 };
        let get = |i: usize| self.parts.get(offset + i);
        let h: u32 = get(0).and_then(|p| p.parse().ok()).unwrap_or(0);
        let m: u32 = get(1).and_then(|p| p.parse().ok()).unwrap_or(0);
        let (s, nanos, frac_len) = match get(2) {
            None => (0, 0, 0),
            Some(text) => match text.split_once('.') {
                None => (text.parse().ok()?, 0, 0),
                Some((whole, frac)) => {
                    let scaled: f64 = format!("0.{}", frac).parse().ok()?;
                    (whole.parse().ok()?, (scaled * 1e9).round() as u32, frac.len())
                }
            },
        };
        Some((h, m, (s, nanos), frac_len))
    }
}

fn render_time(dt: &chrono::NaiveDateTime, components: usize, frac_len: usize) -> Vec<String> {
    use chrono::Timelike;
    let mut out = Vec::new();
    if components >= 1 {
        out.push(format!("{:02}", dt.hour()));
    }
    if components >= 2 {
        out.push(format!("{:02}", dt.minute()));
    }
    if components >= 3 {
        if frac_len > 0 {
            let frac = dt.nanosecond() as f64 / 1e9;
            let text = format!("{:.*}", frac_len, frac);
            out.push(format!("{:02}{}", dt.second(), &text[1..]));
        } else {
            out.push(format!("{:02}", dt.second()));
        }
    }
    out
}

/// A quantity that cannot be added to the date or time it was given:
/// not a unit of time (`'cm'`), or a calendar unit on a time of day.
#[derive(Debug, PartialEq)]
pub struct NotADuration;

const NANOS_PER_DAY: i128 = 86_400 * 1_000_000_000;

/// The whole units a duration counts (`7.7 days` is 7), read from the
/// digits written (`exact`) where they fit, else from the double `amount`.
/// Up to 2^53 units, the most a double holds exactly and far past any
/// date: beyond that the count is `None`. Counted from the digits, 2^53 + 1
/// is beyond it; a double reads it as 2^53, and that is why a count from
/// one has to stay under 2^53.
pub fn whole_units(exact: Option<Exact>, amount: f64) -> Option<i128> {
    const LIMIT: i128 = 1 << 53;
    let whole = match exact {
        Some(e) => e.truncated()?.0,
        None => {
            let whole = amount.trunc();
            if !(whole.is_finite() && whole.abs() < LIMIT as f64) {
                return None;
            }
            whole as i128
        }
    };
    (whole.abs() <= LIMIT).then_some(whole)
}

/// `year` when a FHIRPath date can hold it (0001 to 9999): a moved date
/// with a five-digit or negative year is not a date.
fn in_year_range(year: i128) -> Option<i32> {
    (1..=9999).contains(&year).then_some(year as i32)
}

fn days_in_month(year: i32, month: u32) -> Option<u32> {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let first_next = chrono::NaiveDate::from_ymd_opt(ny, nm, 1)?;
    let last = first_next.pred_opt()?;
    Some(chrono::Datelike::day(&last))
}

/// `=` on two temporals. `None` when their precisions differ and everything
/// they share is equal, which FHIRPath treats as indeterminate.
pub fn temporal_equal(a: &Temporal, b: &Temporal) -> Option<bool> {
    if !comparable(a.kind, b.kind) {
        return Some(false);
    }
    match temporal_compare(a, b) {
        Some(Ordering::Equal) => Some(true),
        Some(_) => Some(false),
        None => None,
    }
}

/// A Date and a DateTime are the same axis at different precisions; a Time is
/// a different one.
fn comparable(a: TemporalKind, b: TemporalKind) -> bool {
    (a == TemporalKind::Time) == (b == TemporalKind::Time)
}

/// Ordering on two temporals, `None` when indeterminate.
pub fn temporal_compare(a: &Temporal, b: &Temporal) -> Option<Ordering> {
    if !comparable(a.kind, b.kind) {
        return None;
    }

    // Once a value carries a time of day its timezone decides the instant,
    // so a zoned value and a naive one are simply not comparable. Values
    // that stop at the date have no time for a zone to shift, and compare
    // normally — which is what lets `now() > Patient.birthDate` answer.
    let has_time = |t: &Temporal| t.kind == TemporalKind::Time || t.parts.len() > 3;
    if has_time(a) && has_time(b) && a.offset.is_some() != b.offset.is_some() {
        return None;
    }

    let (x, y) = (a.normalized(), b.normalized());
    let shared = x.len().min(y.len());
    for i in 0..shared {
        let ord = compare_component(i, &x[i], &y[i]);
        if ord != Ordering::Equal {
            return Some(ord);
        }
    }

    if x.len() != y.len() {
        // Equal so far but one side is more precise: indeterminate.
        return None;
    }

    // Equal wall-clock text in different zones that could not be normalised
    // (a zoned value below minute precision): the instants stay unknown.
    if a.offset != b.offset && x == a.parts && y == b.parts {
        return None;
    }

    Some(Ordering::Equal)
}

/// Seconds may carry a fraction, so compare numerically whenever either side
/// has one — `00` and `00.0` are the same second. Every other component is
/// fixed-width and compares as text.
fn compare_component(_index: usize, a: &str, b: &str) -> Ordering {
    if a.contains('.') || b.contains('.') {
        let (x, y): (f64, f64) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(0.0));
        return x.partial_cmp(&y).unwrap_or(Ordering::Equal);
    }
    a.cmp(b)
}

/// `~` on two temporals: compare only the precision they share, so
/// `@2012-04-15T15:30:31` and `@2012-04-15T15:30:31.0` are equivalent.
pub fn temporal_equivalent(a: &Temporal, b: &Temporal) -> bool {
    if !comparable(a.kind, b.kind) {
        return false;
    }
    let (x, y) = (a.normalized(), b.normalized());
    // Equivalence needs the same components — a date is not equivalent to a
    // dateTime — but compares them numerically, so `:31` and `:31.0` match.
    x.len() == y.len() && (0..x.len()).all(|i| compare_component(i, &x[i], &y[i]) == Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn long(text: &str) -> LongDecimal {
        LongDecimal::of_number(&text.parse().unwrap()).unwrap()
    }

    #[test]
    fn long_decimals_work_digit_by_digit() {
        let written = |d: Option<LongDecimal>| d.and_then(|d| d.to_value()).map(|v| v.to_string());
        assert_eq!(written(long("6.30").add(&long("1.00"))).as_deref(), Some("7.30"));
        assert_eq!(written(long("1.5").sub(&long("1.5"))).as_deref(), Some("0.0"));
        assert_eq!(written(long("-2.5").add(&long("1.25"))).as_deref(), Some("-1.25"));
        assert_eq!(written(long("9.5e2").mul(&long("2"))).as_deref(), Some("1900.0"));
        assert_eq!(written(long("0e2").mul(&long("5"))).as_deref(), Some("0.0"));
        let (q, r) = long("-7.30").div_rem(&long("2")).unwrap();
        assert_eq!((written(Some(q)).unwrap(), written(Some(r)).unwrap()), ("-3.0".into(), "-1.30".into()));
        assert!(long("1").div_rem(&long("0.0")).is_none());
        // Rounded half away from zero, to the lesser of the two precisions.
        assert_eq!(written(Some(long("1.005").rounded(2))).as_deref(), Some("1.01"));
        assert_eq!(written(Some(long("-1.005").rounded(2))).as_deref(), Some("-1.01"));
        assert_eq!(written(Some(long("0.004").rounded(2))).as_deref(), Some("0.00"));
        assert_eq!(written(Some(long("6.30").rounded(5))).as_deref(), Some("6.30"));
        // Ordered by value whatever the exponent or the trailing zeros.
        assert_eq!(long("1e400").cmp_value(&long("9e399")), Ordering::Greater);
        assert_eq!(long("-1e400").cmp_value(&long("-9e399")), Ordering::Less);
        assert_eq!(long("1.50").cmp_value(&long("15e-1")), Ordering::Equal);
        assert_eq!(long("-0.0").cmp_value(&long("0")), Ordering::Equal);
        assert_eq!(long("0.001").cmp_value(&long("-5")), Ordering::Greater);
        // Past the digits it works with, or what a double holds: nothing.
        assert!(long("1e3000").add(&long("1")).is_none());
        assert!(long("1e308").mul(&long("10")).and_then(|d| d.to_value()).is_none());
        assert!(long("1e-600").mul(&long("1e-600")).and_then(|d| d.to_value()).is_none());
    }

    /// Division, rounding and the whole part, digit by digit: what `/`,
    /// `round()`, `floor()` and unit conversion use past the 38 digits of
    /// [`Exact`].
    #[test]
    fn long_decimals_divide_and_round_digit_by_digit() {
        let exact = |a: &str, b: &str| match long(a).div(&long(b)) {
            Some(Quotient::Exact(q)) => q.to_value().map(|v| v.to_string()),
            _ => None,
        };
        assert_eq!(exact("6.30", "2").as_deref(), Some("3.15"));
        assert_eq!(exact("4.0", "2.0").as_deref(), Some("2.0"));
        assert_eq!(exact("0.3", "0.1").as_deref(), Some("3.0"));
        assert_eq!(exact("1", "8").as_deref(), Some("0.125"));
        assert_eq!(exact("-1", "40").as_deref(), Some("-0.025"));
        assert_eq!(exact("9.5e2", "5").as_deref(), Some("190.0"));
        assert_eq!(long("1").div(&long("3")), Some(Quotient::Endless));
        assert_eq!(long("1").div(&long("1.2")), Some(Quotient::Endless));
        assert_eq!(long("1").div(&long("0")), None);
        // A quotient that ends past the digits worked with is not computed:
        // 1 / 2^2100 has 2100 digits after the point.
        let mut power = vec![1u8];
        for _ in 0..2100 {
            power = magnitude_add(&power, &power);
        }
        assert_eq!(long("1").div(&LongDecimal::new(false, power, 0)), None);
        let rounded = |a: &str, b: &str, places: i64| long(a).div_rounded(&long(b), places).and_then(|d| d.to_value()).map(|v| v.to_string());
        assert_eq!(rounded("1", "3", 4).as_deref(), Some("0.3333"));
        assert_eq!(rounded("2", "3", 4).as_deref(), Some("0.6667"));
        assert_eq!(rounded("-2", "3", 0).as_deref(), Some("-1.0"));
        assert_eq!(rounded("1", "8", 2).as_deref(), Some("0.13"));
        assert_eq!(rounded("1", "300", 2).as_deref(), Some("0.00"));
        let places = |a: &str, n: i64| long(a).to_places(n).and_then(|d| d.to_value()).map(|v| v.to_string());
        assert_eq!(places("7.3", 2).as_deref(), Some("7.30"));
        assert_eq!(places("1.005", 2).as_deref(), Some("1.01"));
        assert_eq!(places("951", -1).as_deref(), Some("950.0"));
        assert_eq!(places("9.5e2", -1).as_deref(), Some("950.0"));
        assert_eq!(long("-7.30").truncated(), Some((-7, Ordering::Less)));
        assert_eq!(long("7.00").truncated(), Some((7, Ordering::Equal)));
        assert_eq!(long("0.5").truncated(), Some((0, Ordering::Greater)));
        assert_eq!(long("9.5e2").truncated(), Some((950, Ordering::Equal)));
        assert_eq!(long("1e39").truncated(), None);
        assert!(long("123456789012345").fits_double());
        assert!(long("1.000000000000000000000").fits_double());
        assert!(!long("1234567890123456").fits_double());
        assert!(!long("1e-320").fits_double());
    }

    /// A unit converts digit for digit where its factor allows: metric
    /// prefixes always, inches and pounds one way, hours into minutes.
    #[test]
    fn units_convert_digit_by_digit() {
        let n = |t: &str| -> Number { t.parse().unwrap() };
        let exact = |v: &str, from: &str, to: &str| match convert_exact(&n(v), from, to) {
            Some(Quotient::Exact(q)) => q.to_magnitude().map(|v| v.to_string()),
            _ => None,
        };
        assert_eq!(exact("1", "mg", "g").as_deref(), Some("0.001"));
        assert_eq!(exact("500", "g", "kg").as_deref(), Some("0.500"));
        assert_eq!(exact("1", "[lb_av]", "g").as_deref(), Some("453.59237"));
        assert_eq!(exact("1", "h", "min").as_deref(), Some("60"));
        assert_eq!(exact("100", "mg/dL", "g/L").as_deref(), Some("1.00"));
        assert_eq!(exact("2.54", "cm", "[in_i]").as_deref(), Some("1"));
        assert_eq!(convert_exact(&n("1"), "min", "h"), Some(Quotient::Endless));
        assert_eq!(convert_exact(&n("1"), "mg", "mL"), None);
        let to2 = |v: &str, from: &str, to: &str| convert_rounded(&n(v), from, to, 2).and_then(|d| d.to_value()).map(|v| v.to_string());
        assert_eq!(to2("1", "min", "h").as_deref(), Some("0.02"));
        assert_eq!(to2("1005", "g", "kg").as_deref(), Some("1.01"));
        assert_eq!(compare_quantities(&n("4"), "g", &n("4000"), "mg"), Some(Ordering::Equal));
        // Hours into minutes ends, minutes into hours does not: compared in
        // minutes, as floating point compares them, in either order.
        assert_eq!(compare_quantities(&n("1"), "min", &n("0.0166666666666666667"), "h"), Some(Ordering::Equal));
        assert_eq!(compare_quantities(&n("0.0166666666666666667"), "h", &n("1"), "min"), Some(Ordering::Equal));
        // Both conversions end: digit for digit, in either order.
        assert_eq!(compare_quantities(&n("1"), "g", &n("1000.000000000000000001"), "mg"), Some(Ordering::Less));
        assert_eq!(compare_quantities(&n("1000.000000000000000001"), "mg", &n("1"), "g"), Some(Ordering::Greater));
        assert_eq!(compare_quantities(&n("1.00000000000000000001"), "mg", &n("1.0"), "mg"), Some(Ordering::Greater));
        assert_eq!(compare_quantities(&n("1"), "mg", &n("1"), "[foo]"), None);
        assert_eq!(compare_quantities(&n("1"), "[foo]", &n("1.0"), "[foo]"), Some(Ordering::Equal));
    }

    #[test]
    fn infers_system_types_from_json() {
        assert_eq!(type_name(&json!(true)), "Boolean");
        assert_eq!(type_name(&json!(3)), "Integer");
        assert_eq!(type_name(&json!(3.5)), "Decimal");
        assert_eq!(type_name(&json!("hello")), "String");
        assert_eq!(type_name(&json!("2015-02-04")), "Date");
        assert_eq!(type_name(&json!("2015-02-04T14:34:28Z")), "DateTime");
    }

    #[test]
    fn a_resource_matches_its_resource_type_and_the_abstract_ones() {
        let p = json!({"resourceType": "Patient", "id": "p1"});
        assert!(is_type(&p, "Patient"));
        assert!(is_type(&p, "FHIR.Patient"));
        assert!(is_type(&p, "Resource"));
        assert!(is_type(&p, "DomainResource"));
        assert!(!is_type(&p, "Observation"));
        assert!(!is_type(&p, "Quantity"));
    }

    #[test]
    fn recognises_quantities_by_shape() {
        let q = json!({"value": 6.0, "unit": "mg", "system": "http://unitsofmeasure.org", "code": "mg"});
        assert!(is_quantity(&q));
        assert!(is_type(&q, "Quantity"));
        assert_eq!(quantity_parts(&q), Some((6.0, "mg".into())));
        // An Identifier has a value but no numeric one.
        assert!(!is_quantity(&json!({"system": "urn:oid:1.2", "value": "12345"})));
    }

    /// Metric prefixes on any base unit, and concentrations, convert
    /// exactly; units outside what is understood stay apart.
    #[test]
    fn units_convert_by_prefix_and_per_unit() {
        assert_eq!(convert_quantity(1000.0, "umol/L", "mmol/L"), Some(1.0));
        assert_eq!(convert_quantity(1.0, "mmol/L", "umol/L"), Some(1000.0));
        assert_eq!(convert_quantity(100.0, "mg/dL", "g/L"), Some(1.0));
        assert_eq!(convert_quantity(1.0, "ng/mL", "ug/L"), Some(1.0));
        assert_eq!(convert_quantity(4000.0, "mg", "g"), Some(4.0));
        assert_eq!(convert_quantity(1.0, "kPa", "Pa"), Some(1000.0));
        assert_eq!(convert_quantity(250.0, "mL", "L"), Some(0.25));
        assert_eq!(convert_quantity(1.0, "wk", "d"), Some(7.0));
        assert_eq!(convert_quantity(1.0, "dam", "m"), Some(10.0));
        assert_eq!(convert_quantity(1.0, "[lb_av]", "g"), Some(453.592_37));
        assert_eq!(convert_quantity(1.0, "mmol/L", "mg/dL"), None, "another dimension");
        assert_eq!(convert_quantity(1.0, "mo", "d"), None);
        assert_eq!(convert_quantity(1.0, "10*3/uL", "10*9/L"), None, "not understood");
        assert_eq!(convert_quantity(1.0, "mg/kg/d", "mg/kg/h"), None);
        assert_eq!(ucum_scale("ms").map(|(f, b)| (f, b)), Some((0.001, "s".to_string())));
    }

    #[test]
    fn quantity_unit_prefers_the_ucum_code() {
        let q = json!({"value": 1, "unit": "milligram", "code": "mg"});
        assert_eq!(quantity_parts(&q).unwrap().1, "mg");
    }

    #[test]
    fn parses_partial_precision_dates() {
        assert_eq!(as_temporal("2015").unwrap().kind, TemporalKind::Date);
        assert_eq!(as_temporal("2015-02").unwrap().kind, TemporalKind::Date);
        assert_eq!(as_temporal("2015-02-04").unwrap().kind, TemporalKind::Date);
        assert_eq!(
            as_temporal("2015-02-04T14:34:28Z").unwrap().kind,
            TemporalKind::DateTime
        );
        assert_eq!(as_temporal("T14:34").unwrap().kind, TemporalKind::Time);
        assert!(as_temporal("hello").is_none());
        assert!(as_temporal("2015-2-4").is_none());
        assert!(as_temporal("").is_none());
    }

    #[test]
    fn differing_precision_is_indeterminate_only_while_equal() {
        let a = as_temporal("2015-02-04").unwrap();
        let b = as_temporal("2015-02").unwrap();
        assert_eq!(temporal_equal(&a, &b), None, "equal so far, less precise");

        let c = as_temporal("2016-03").unwrap();
        assert_eq!(
            temporal_equal(&a, &c),
            Some(false),
            "already differs at a shared component"
        );
        assert_eq!(temporal_compare(&a, &c), Some(Ordering::Less));
    }

    #[test]
    fn same_precision_dates_compare_normally() {
        let a = as_temporal("2015-02-04").unwrap();
        let b = as_temporal("2015-02-04").unwrap();
        assert_eq!(temporal_equal(&a, &b), Some(true));
        let c = as_temporal("2015-02-05").unwrap();
        assert_eq!(temporal_compare(&a, &c), Some(Ordering::Less));
    }

    #[test]
    fn a_date_never_equals_a_time() {
        let d = as_temporal("2015-02-04").unwrap();
        let t = as_temporal("T14:34:28").unwrap();
        assert_eq!(temporal_equal(&d, &t), Some(false));
    }

    #[test]
    fn fractional_seconds_compare_numerically() {
        let a = as_temporal("T14:34:28.1").unwrap();
        let b = as_temporal("T14:34:28.09").unwrap();
        assert_eq!(temporal_compare(&a, &b), Some(Ordering::Greater));
    }
}
