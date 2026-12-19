//! v2 values to FHIR primitives: dates and times with their time zone,
//! numbers, and the lexical rules of the other primitive types.
//!
//! A value that does not fit its FHIR type is refused with the reason, and
//! the converter reports it instead of writing invalid FHIR.

use std::cell::Cell;

use chrono::{NaiveDate, Offset, TimeZone as _};

use super::options::TimeZone;
use super::tree::PValue;

/// A v2 DTM (or TS.1, DT, TM), as precise as it was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Dtm {
    pub year: i32,
    pub month: Option<u32>,
    pub day: Option<u32>,
    pub hour: Option<u32>,
    pub minute: Option<u32>,
    pub second: Option<u32>,
    /// The fraction of a second's digits, without the dot.
    pub fraction: Option<String>,
    /// Minutes east of UTC, when the value says.
    pub offset: Option<i32>,
}

/// Read `YYYY[MM[DD[HH[MM[SS[.S…]]]]]][+/-ZZZZ]`.
pub(crate) fn parse_dtm(text: &str) -> Result<Dtm, String> {
    let t = text.trim();
    let (body, offset) = split_offset(t)?;
    let (digits, fraction) = match body.split_once('.') {
        Some((d, f)) => {
            if f.is_empty() || f.len() > 9 || !f.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("'{text}' has an invalid fraction of a second"));
            }
            (d, Some(f.to_string()))
        }
        None => (body, None),
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) || !matches!(digits.len(), 4 | 6 | 8 | 10 | 12 | 14) {
        return Err(format!("'{text}' is not an HL7 date/time (YYYY[MM[DD[HH[MM[SS]]]]])"));
    }
    if fraction.is_some() && digits.len() != 14 {
        return Err(format!("'{text}' has a fraction of a second without seconds"));
    }
    let num = |a: usize, b: usize| -> Option<u32> { digits.get(a..b).map(|s| s.parse().unwrap_or(0)) };
    let d = Dtm {
        year: num(0, 4).unwrap_or(0) as i32,
        month: num(4, 6),
        day: num(6, 8),
        hour: num(8, 10),
        minute: num(10, 12),
        second: num(12, 14),
        fraction,
        offset,
    };
    if d.year == 0 {
        return Err(format!("'{text}': year 0000"));
    }
    if let Some(m) = d.month {
        if !(1..=12).contains(&m) {
            return Err(format!("'{text}': month {m:02}"));
        }
        if let Some(day) = d.day {
            if NaiveDate::from_ymd_opt(d.year, m, day).is_none() {
                return Err(format!("'{text}': there is no day {day:02} in {:04}-{m:02}", d.year));
            }
        }
    }
    if d.hour.is_some_and(|h| h > 23) || d.minute.is_some_and(|m| m > 59) || d.second.is_some_and(|s| s > 59) {
        return Err(format!("'{text}': the time of day is out of range"));
    }
    Ok(d)
}

/// Read a v2 TM: `HH[MM[SS[.S…]]][+/-ZZZZ]`.
pub(crate) fn parse_tm(text: &str) -> Result<Dtm, String> {
    let t = text.trim();
    let (body, offset) = split_offset(t)?;
    let (digits, fraction) = match body.split_once('.') {
        Some((d, f)) if !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) => (d, Some(f.to_string())),
        Some(_) => return Err(format!("'{text}' has an invalid fraction of a second")),
        None => (body, None),
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) || !matches!(digits.len(), 2 | 4 | 6) || (fraction.is_some() && digits.len() != 6) {
        return Err(format!("'{text}' is not an HL7 time (HH[MM[SS]])"));
    }
    let num = |a: usize, b: usize| -> Option<u32> { digits.get(a..b).map(|s| s.parse().unwrap_or(0)) };
    let d = Dtm { year: 1, month: None, day: None, hour: num(0, 2), minute: num(2, 4), second: num(4, 6), fraction, offset };
    if d.hour.is_some_and(|h| h > 23) || d.minute.is_some_and(|m| m > 59) || d.second.is_some_and(|s| s > 59) {
        return Err(format!("'{text}': the time of day is out of range"));
    }
    Ok(d)
}

fn split_offset(t: &str) -> Result<(&str, Option<i32>), String> {
    match t.rfind(['+', '-']) {
        Some(i) => {
            let zone = &t[i + 1..];
            if zone.len() != 4 || !zone.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("'{t}' has an invalid time zone (+/-HHMM)"));
            }
            let (h, m): (i32, i32) = (zone[..2].parse().unwrap_or(99), zone[2..].parse().unwrap_or(99));
            if h > 14 || m > 59 || (h == 14 && m > 0) {
                return Err(format!("'{t}' has an invalid time zone (+/-HHMM)"));
            }
            let sign = if &t[i..i + 1] == "-" { -1 } else { 1 };
            Ok((&t[..i], Some(sign * (h * 60 + m))))
        }
        None => Ok((t, None)),
    }
}

/// Where a time without its own offset takes one from.
pub(crate) struct Zones {
    /// MSH-7's offset, when it has one.
    pub message: Option<i32>,
    /// The option's zone.
    pub fallback: TimeZone,
    /// Set when the fallback was used: the report says so once.
    pub assumed: Cell<bool>,
}

impl Zones {
    fn offset_for(&self, d: &Dtm) -> i32 {
        if let Some(o) = d.offset {
            return o;
        }
        if let Some(o) = self.message {
            return o;
        }
        self.assumed.set(true);
        match self.fallback {
            TimeZone::Offset(o) => o,
            TimeZone::Local => {
                let naive = NaiveDate::from_ymd_opt(d.year, d.month.unwrap_or(1), d.day.unwrap_or(1))
                    .and_then(|date| date.and_hms_opt(d.hour.unwrap_or(0), d.minute.unwrap_or(0), d.second.unwrap_or(0)))
                    .unwrap_or_default();
                chrono::Local
                    .offset_from_local_datetime(&naive)
                    .earliest()
                    .map(|o| o.fix().local_minus_utc() / 60)
                    .unwrap_or(0)
            }
        }
    }
}

fn zone(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let m = minutes.abs();
    format!("{sign}{:02}:{:02}", m / 60, m % 60)
}

fn date_part(d: &Dtm) -> String {
    let mut s = format!("{:04}", d.year);
    if let Some(m) = d.month {
        s.push_str(&format!("-{m:02}"));
        if let Some(day) = d.day {
            s.push_str(&format!("-{day:02}"));
        }
    }
    s
}

fn time_part(d: &Dtm) -> String {
    let mut s = format!("{:02}:{:02}:{:02}", d.hour.unwrap_or(0), d.minute.unwrap_or(0), d.second.unwrap_or(0));
    if let Some(f) = &d.fraction {
        s.push('.');
        s.push_str(f);
    }
    s
}

/// A FHIR `date`: the date part, as precise as sent (a time is dropped:
/// FHIR dates have none).
pub(crate) fn fhir_date(d: &Dtm) -> String {
    date_part(d)
}

/// A FHIR `dateTime`: a date as precise as sent, or a date and time with
/// seconds and a time zone (R4 requires both once there is a time).
pub(crate) fn fhir_date_time(d: &Dtm, zones: &Zones) -> Result<String, String> {
    if d.hour.is_none() {
        return Ok(date_part(d));
    }
    if d.day.is_none() {
        return Err("a time without a full date".into());
    }
    Ok(format!("{}T{}{}", date_part(d), time_part(d), zone(zones.offset_for(d))))
}

/// A FHIR `instant`: a full date and time with seconds and a time zone.
pub(crate) fn fhir_instant(d: &Dtm, zones: &Zones) -> Result<String, String> {
    if d.day.is_none() || d.hour.is_none() {
        return Err("an instant needs a date and a time of day".into());
    }
    Ok(format!("{}T{}{}", date_part(d), time_part(d), zone(zones.offset_for(d))))
}

/// A FHIR `time`: `hh:mm:ss`, which has no time zone.
pub(crate) fn fhir_time(d: &Dtm) -> String {
    time_part(d)
}

/// A v2 NM as a FHIR decimal, its digits kept (`6.30` stays `6.30`).
pub(crate) fn decimal(text: &str) -> Result<String, String> {
    let t = text.trim();
    let (neg, body) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let (int, frac) = match body.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (body, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || frac.is_some_and(|f| !digits(f)) || (int.is_empty() && frac.is_none_or(str::is_empty)) {
        return Err(format!("'{text}' is not a number"));
    }
    let int = int.trim_start_matches('0');
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.push_str(if int.is_empty() { "0" } else { int });
    if let Some(f) = frac.filter(|f| !f.is_empty()) {
        out.push('.');
        out.push_str(f);
    }
    if out == "-0" || (out.starts_with("-0.") && out[3..].bytes().all(|b| b == b'0')) {
        out.remove(0);
    }
    Ok(out)
}

fn integer(text: &str, min: i64) -> Result<String, String> {
    let t = text.trim();
    let n: i64 = t.strip_prefix('+').unwrap_or(t).parse().map_err(|_| format!("'{text}' is not a whole number"))?;
    if n < min || n > i32::MAX as i64 {
        return Err(format!("'{text}' is out of range"));
    }
    Ok(n.to_string())
}

/// Convert a value to the FHIR primitive type `ty`.
pub(crate) fn to_primitive(ty: &str, text: &str, zones: &Zones) -> Result<PValue, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("empty".into());
    }
    let s = |v: String| Ok(PValue::Str(v));
    match ty {
        // FHIR text holds no control characters but tab and line breaks
        // (a `\X00\` escape, a stray byte of the sender's).
        "string" | "markdown" => {
            let clean: String = t.chars().filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r')).collect();
            if clean.trim().is_empty() {
                return Err("only control characters".into());
            }
            s(clean.trim().to_string())
        }
        "code" => {
            if t.chars().any(|c| c == '\t' || c == '\n' || c == '\r') || t.contains("  ") {
                return Err(format!("'{t}' is not a code (no line breaks or double spaces)"));
            }
            s(t.to_string())
        }
        "id" => {
            if t.len() > 64 || !t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.') {
                return Err(format!("'{t}' is not an id (letters, digits, - and ., at most 64)"));
            }
            s(t.to_string())
        }
        "uri" | "url" | "canonical" | "oid" | "uuid" => {
            if t.chars().any(char::is_whitespace) {
                return Err(format!("'{t}' is not a URI (it has spaces)"));
            }
            s(t.to_string())
        }
        "decimal" => decimal(t).map(PValue::Num),
        "integer" => integer(t, i32::MIN as i64).map(PValue::Num),
        "unsignedInt" => integer(t, 0).map(PValue::Num),
        "positiveInt" => integer(t, 1).map(PValue::Num),
        "boolean" => match t {
            "true" | "Y" | "y" => Ok(PValue::Bool(true)),
            "false" | "N" | "n" => Ok(PValue::Bool(false)),
            _ => Err(format!("'{t}' is not a yes/no value")),
        },
        "date" => parse_dtm(t).map(|d| PValue::Str(fhir_date(&d))),
        "dateTime" => parse_dtm(t).and_then(|d| fhir_date_time(&d, zones)).map(PValue::Str),
        "instant" => parse_dtm(t).and_then(|d| fhir_instant(&d, zones)).map(PValue::Str),
        "time" => parse_tm(t).map(|d| PValue::Str(fhir_time(&d))),
        "base64Binary" => {
            let clean: String = t.chars().filter(|c| !c.is_whitespace()).collect();
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.decode(&clean).map_err(|_| "not valid base64".to_string())?;
            s(clean)
        }
        "xhtml" => Err("XHTML cannot be made from a v2 value".into()),
        other if !super::tree::is_primitive(other) => Err(format!("a {other} cannot hold a single value")),
        _ => s(t.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zones(message: Option<i32>, fallback: TimeZone) -> Zones {
        Zones { message, fallback, assumed: Cell::new(false) }
    }

    #[test]
    fn dates_keep_their_precision() {
        let z = zones(None, TimeZone::Offset(60));
        let dt = |s: &str| fhir_date_time(&parse_dtm(s).unwrap(), &z).unwrap();
        assert_eq!(dt("2026"), "2026");
        assert_eq!(dt("202609"), "2026-09");
        assert_eq!(dt("20260915"), "2026-09-15");
        assert!(!z.assumed.get(), "no time, no zone needed");
        // A time needs seconds and a zone in R4: completed.
        assert_eq!(dt("2026091508"), "2026-09-15T08:00:00+01:00");
        assert_eq!(dt("202609150830"), "2026-09-15T08:30:00+01:00");
        assert!(z.assumed.get());
        assert_eq!(dt("20260915083012.1234"), "2026-09-15T08:30:12.1234+01:00");
        assert_eq!(dt("20260915083012-0500"), "2026-09-15T08:30:12-05:00");
        assert_eq!(fhir_date(&parse_dtm("19740322").unwrap()), "1974-03-22");
        assert_eq!(fhir_date(&parse_dtm("197403221230").unwrap()), "1974-03-22");
    }

    #[test]
    fn the_time_zone_comes_from_the_value_then_msh7_then_the_option() {
        let z = zones(Some(120), TimeZone::Offset(60));
        let d = parse_dtm("20260915083012").unwrap();
        assert_eq!(fhir_date_time(&d, &z).unwrap(), "2026-09-15T08:30:12+02:00");
        assert!(!z.assumed.get());
        let z = zones(None, TimeZone::Offset(-330));
        assert_eq!(fhir_instant(&d, &z).unwrap(), "2026-09-15T08:30:12-05:30");
        assert!(z.assumed.get());
        // Local: whatever this machine's zone is, an offset is written.
        let z = zones(None, TimeZone::Local);
        let local = fhir_date_time(&d, &z).unwrap();
        assert!(local.len() == "2026-09-15T08:30:12+00:00".len(), "{local}");
    }

    #[test]
    fn impossible_dates_and_instants_without_time_are_refused() {
        for bad in ["20260230", "20261301", "2026091525", "20260915086012", "2026x", "202", "20260915+2500", "0000"] {
            assert!(parse_dtm(bad).is_err(), "{bad}");
        }
        let z = zones(None, TimeZone::Offset(0));
        assert!(fhir_instant(&parse_dtm("20260915").unwrap(), &z).is_err());
        assert_eq!(fhir_instant(&parse_dtm("202609150830").unwrap(), &z).unwrap(), "2026-09-15T08:30:00+00:00");
        assert_eq!(parse_dtm("20240229").unwrap().day, Some(29));
    }

    #[test]
    fn times_and_numbers() {
        assert_eq!(fhir_time(&parse_tm("0830").unwrap()), "08:30:00");
        assert_eq!(fhir_time(&parse_tm("083012.5+0100").unwrap()), "08:30:12.5");
        assert!(parse_tm("2560").is_err());
        assert_eq!(decimal("6.30").unwrap(), "6.30");
        assert_eq!(decimal("+007.50").unwrap(), "7.50");
        assert_eq!(decimal(".5").unwrap(), "0.5");
        assert_eq!(decimal("5.").unwrap(), "5");
        assert_eq!(decimal("-0").unwrap(), "0");
        assert_eq!(decimal("-12").unwrap(), "-12");
        for bad in ["", ".", "1.2.3", "1e5", "abc", "1,5", "--1"] {
            assert!(decimal(bad).is_err(), "{bad}");
        }
        let z = zones(None, TimeZone::Offset(0));
        assert_eq!(to_primitive("positiveInt", "3", &z), Ok(PValue::Num("3".into())));
        assert!(to_primitive("positiveInt", "0", &z).is_err());
        assert!(to_primitive("code", "a  b", &z).is_err());
        assert!(to_primitive("uri", "a b", &z).is_err());
        assert_eq!(to_primitive("boolean", "Y", &z), Ok(PValue::Bool(true)));
        assert_eq!(to_primitive("string", "  x ", &z), Ok(PValue::Str("x".into())));
        assert_eq!(to_primitive("string", "a\u{0}b\nc", &z), Ok(PValue::Str("ab\nc".into())));
    }
}
