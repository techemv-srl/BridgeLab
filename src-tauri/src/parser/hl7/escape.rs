//! HL7 v2 escape sequences, resolved into plain text for another format.
//!
//! [`interpret::unescape`](super::interpret::unescape) resolves only the
//! delimiter escapes, for showing a value as it reads in the message: the
//! formatting commands (`\.br\`, `\H\`) stay visible there on purpose. A
//! value converted to another standard (FHIR) is text, not v2 markup, so
//! [`to_text`] resolves everything it can:
//!
//! - `\F\ \S\ \T\ \R\ \E\` become the delimiters they stand for;
//! - `\.br\` and `\.sp\` (`\.sp3\`: three) become line breaks;
//! - the formatting commands that only style the text (`\H\ \N\ \.in\
//!   \.ti\ \.ce\ \.fi\ \.nf\ \.sk\`) are removed;
//! - `\Xhh…\` becomes the bytes it encodes, read in the message's
//!   character set (MSH-18) when it names one, else as UTF-8 when they
//!   are valid UTF-8, else as Windows-1252;
//! - the character set switches (`\Cxxyy\ \Mxxyyzz\`) and locally defined
//!   escapes (`\Z…\`) cannot be resolved without knowing the sender's
//!   setup: they stay as written and are reported.

use encoding_rs::Encoding;

use super::delimiters::Delimiters;

/// An escape sequence [`to_text`] kept as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptEscape {
    /// The sequence, delimiters included: `\C2842\`.
    pub sequence: String,
}

/// The text a v2 value stands for, with every escape it can resolve
/// resolved (see the module comment), and the sequences it kept.
pub fn to_text(raw: &str, d: &Delimiters, charset: Option<&'static Encoding>) -> (String, Vec<KeptEscape>) {
    let esc = d.escape as char;
    if d.escape == 0 || !raw.contains(esc) {
        return (raw.to_string(), Vec::new());
    }
    let mut out = String::with_capacity(raw.len());
    let mut kept = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find(esc) {
        out.push_str(&rest[..start]);
        let after = &rest[start + esc.len_utf8()..];
        let Some(end) = after.find(esc) else {
            // An escape character with no closing one is a literal.
            out.push(esc);
            rest = after;
            continue;
        };
        let body = &after[..end];
        rest = &after[end + esc.len_utf8()..];
        match body {
            "F" => out.push(d.field as char),
            "S" => out.push(d.component as char),
            "T" => out.push(d.subcomponent as char),
            "R" => out.push(d.repetition as char),
            "E" => out.push(esc),
            "H" | "N" => {}
            _ if body.starts_with(".br") && body.len() == 3 => out.push('\n'),
            _ if body.starts_with(".sp") => {
                let n = body[3..].trim_start_matches('+').parse::<usize>().unwrap_or(1).clamp(1, 100);
                for _ in 0..n {
                    out.push('\n');
                }
            }
            _ if [".in", ".ti", ".sk", ".ce", ".fi", ".nf"].iter().any(|c| body.starts_with(c)) => {}
            _ if body.starts_with('X') => match hex_text(&body[1..], charset) {
                Some(text) => out.push_str(&text),
                None => {
                    kept.push(KeptEscape { sequence: format!("{esc}{body}{esc}") });
                    out.push(esc);
                    out.push_str(body);
                    out.push(esc);
                }
            },
            _ => {
                kept.push(KeptEscape { sequence: format!("{esc}{body}{esc}") });
                out.push(esc);
                out.push_str(body);
                out.push(esc);
            }
        }
    }
    out.push_str(rest);
    (out, kept)
}

/// The text of a `\Xhh…\` escape: hexadecimal pairs read in the message's
/// character set. None when the digits are not pairs of hex digits.
fn hex_text(digits: &str, charset: Option<&'static Encoding>) -> Option<String> {
    // Pairs of ASCII hex digits only, read as bytes: a payload with other
    // characters (`\XAéA\`) is no hex escape, and slicing it by byte
    // offsets could cut a character in two.
    let raw = digits.as_bytes();
    if raw.is_empty() || !raw.len().is_multiple_of(2) || !raw.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let nibble = |b: u8| (b as char).to_digit(16).unwrap_or(0) as u8;
    let bytes: Vec<u8> = raw.chunks(2).map(|p| nibble(p[0]) << 4 | nibble(p[1])).collect();
    let text = match charset {
        Some(enc) => enc.decode_without_bom_handling(&bytes).0.into_owned(),
        None => match std::str::from_utf8(&bytes) {
            Ok(s) => s.to_string(),
            Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(&bytes).0.into_owned(),
        },
    };
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d() -> Delimiters {
        Delimiters::from_msh(b"MSH|^~\\&|").unwrap()
    }

    #[test]
    fn delimiter_escapes_and_formatting_resolve_to_text() {
        let (text, kept) = to_text("Smith\\T\\Jones \\F\\ a\\S\\b\\R\\c\\E\\d", &d(), None);
        assert_eq!(text, "Smith&Jones | a^b~c\\d");
        assert!(kept.is_empty());
        let (text, _) = to_text("line one\\.br\\line two\\.sp2\\end", &d(), None);
        assert_eq!(text, "line one\nline two\n\nend");
        let (text, _) = to_text("\\H\\bold\\N\\ \\.in+4\\indented\\.ce\\", &d(), None);
        assert_eq!(text, "bold indented");
    }

    #[test]
    fn hex_escapes_use_the_message_character_set() {
        // é in ISO-8859-1 is E9; in UTF-8 C3 A9.
        let latin1 = Encoding::for_label(b"ISO-8859-1");
        assert_eq!(to_text("caf\\XE9\\", &d(), latin1).0, "café");
        assert_eq!(to_text("caf\\XC3A9\\", &d(), None).0, "café");
        // Not valid UTF-8 and no charset: read as Windows-1252.
        assert_eq!(to_text("caf\\XE9\\", &d(), None).0, "café");
        assert_eq!(to_text("\\X41\\", &d(), latin1).0, "A");
    }

    #[test]
    fn unresolvable_escapes_stay_and_are_reported() {
        let (text, kept) = to_text("a\\C2842\\b\\Zlocal\\c\\X4\\", &d(), None);
        assert_eq!(text, "a\\C2842\\b\\Zlocal\\c\\X4\\");
        let sequences: Vec<&str> = kept.iter().map(|k| k.sequence.as_str()).collect();
        assert_eq!(sequences, ["\\C2842\\", "\\Zlocal\\", "\\X4\\"]);
        // A lone escape character is a literal.
        assert_eq!(to_text("50\\", &d(), None).0, "50\\");
        // Not hex digits, even in an even number of bytes: kept, no panic.
        let (text, kept) = to_text("a\\XA\u{e9}A\\b\\X\u{e9}\\c\\X+1\\", &d(), None);
        assert_eq!(text, "a\\XA\u{e9}A\\b\\X\u{e9}\\c\\X+1\\");
        assert_eq!(kept.len(), 3);
    }
}
