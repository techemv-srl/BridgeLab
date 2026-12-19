//! The shipped JSON's layout: indented down to the rows, one row per line.
//!
//! Fully indented, the data would be several times its compact size, most
//! of it whitespace around short keys; compact, a review diff would be one
//! line. One map row, one coding, one element list per line keeps both
//! small and reviewable: a corrected row shows as a one-line change.

use serde_json::Value;

pub fn to_string<T: serde::Serialize>(value: &T) -> serde_json::Result<String> {
    let v = serde_json::to_value(value)?;
    let mut out = String::new();
    write(&v, 0, &mut out);
    out.push('\n');
    Ok(out)
}

/// Written on one line: a row (it has an origin, `o`), a list of plain
/// values or of flat objects, or anything short.
fn one_line(v: &Value) -> bool {
    match v {
        Value::Object(m) => m.contains_key("o") || is_flat(v) && compact_len(v) <= 100,
        Value::Array(a) => a.iter().all(|x| !x.is_object() && !x.is_array()) || a.iter().all(is_flat),
        _ => true,
    }
}

fn is_flat(v: &Value) -> bool {
    match v {
        Value::Object(m) => m.values().all(|x| !x.is_object() && !x.is_array()),
        _ => false,
    }
}

fn compact_len(v: &Value) -> usize {
    serde_json::to_string(v).map(|s| s.len()).unwrap_or(usize::MAX)
}

fn write(v: &Value, indent: usize, out: &mut String) {
    if one_line(v) {
        out.push_str(&serde_json::to_string(v).expect("a Value always serialises"));
        return;
    }
    let pad = "  ".repeat(indent + 1);
    match v {
        Value::Object(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (k, x)) in m.iter().enumerate() {
                out.push_str(&pad);
                out.push_str(&serde_json::to_string(k).expect("a key always serialises"));
                out.push_str(": ");
                write(x, indent + 1, out);
                if i + 1 < m.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&"  ".repeat(indent));
            out.push('}');
        }
        Value::Array(a) => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                out.push_str(&pad);
                write(x, indent + 1, out);
                if i + 1 < a.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&"  ".repeat(indent));
            out.push(']');
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rows_stay_on_one_line_and_the_rest_is_indented() {
        let v = json!({
            "segments": {
                "PID[Patient]": {
                    "host": "Patient",
                    "rows": [
                        {"o": "PID[Patient]:10", "src": 8, "t": {"steps": [{"e": "gender", "ty": "code"}]}},
                        {"o": "PID[Patient]:11", "src": 9, "t": {"steps": [{"e": "name", "ty": "HumanName", "rep": true}]}}
                    ]
                }
            },
            "order": {"Patient": ["id", "meta", "name"]}
        });
        let mut out = String::new();
        write(&v, 0, &mut out);
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines.iter().any(|l| l.trim_start().starts_with(r#"{"o":"PID[Patient]:10","src":8"#)), "{out}");
        assert!(lines.iter().any(|l| l.trim() == r#""Patient": ["id","meta","name"]"#), "{out}");
        // And it is still the same JSON.
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), v);
    }
}
