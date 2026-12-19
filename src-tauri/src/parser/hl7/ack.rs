use super::delimiters::Delimiters;
use chrono::Local;
use std::borrow::Cow;

/// MSA-1 of an acknowledgment message: the code that says whether the
/// message was accepted ("AA"), rejected for an application error ("AE") or
/// refused outright ("AR"), or the commit-mode equivalents ("CA", "CE",
/// "CR"). None when `response` carries no MSA segment — an empty reply, a
/// non-HL7 payload, or a message that is not an acknowledgment at all.
///
/// The segment separator is the HL7 `\r`, but responses copied through
/// tools that normalise line endings arrive with `\n` too, so both are
/// accepted. The field separator is whatever the ACK's own MSH-1 declares
/// (the character right after `MSH`), `|` when there is no MSH to read it
/// from. The code is returned as sent: the standard's codes are upper
/// case, and a lower-case one is a sender's deviation worth seeing.
pub fn ack_code_of(response: &str) -> Option<String> {
    msa_field(response, 1)
}

/// The codes of HL7 table 0008 (acknowledgment code), the only values
/// MSA-1 takes, upper case as the standard writes them.
pub const ACK_CODES: [&str; 6] = ["AA", "AE", "AR", "CA", "CE", "CR"];

/// Whether `code` is one of [`ACK_CODES`] as it is: Cyrillic `АА`, `AA`
/// with a zero-width space, `aa` or `AR   AA` are not.
pub fn is_ack_code(code: &str) -> bool {
    ACK_CODES.contains(&code)
}

/// MSA-2 of an acknowledgment: the control ID (MSH-10) of the message it
/// acknowledges. None when there is no MSA or the field is empty.
pub fn acknowledged_control_id(response: &str) -> Option<String> {
    msa_field(response, 2)
}

/// Why a reply does not acknowledge the message it answers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReplyProblem {
    /// No MSA segment with an acknowledgement code: the peer answered with
    /// something that is not an HL7 acknowledgement (an HTTP error page, a
    /// banner, free text), so nothing says the message was accepted.
    NotAnAck,
    /// MSA-1 holds something that is not a code of HL7 table 0008 (see
    /// [`ACK_CODES`]): letters that only look like AA, an invisible
    /// character, a lower-case or a second code. Nothing says the message
    /// was accepted, or refused. `code` is MSA-1 as it can be shown: every
    /// character outside printable ASCII escaped (`\u{410}\u{410}`).
    NotAnAckCode { code: String },
    /// MSA-2 names another message than the MSH-10 of the one sent: the
    /// peer acknowledged a different message (a stale reply on a shared
    /// connection, a peer answering with a fixed ACK).
    OtherMessage { acknowledged: String, sent: String },
    /// An acceptance (AA or CA) whose MSA-2 is empty, for a message sent
    /// with an MSH-10: it names no message, so nothing ties it to this one.
    /// MSA-2 is required in every HL7 v2 version; a peer that leaves it out
    /// may be answering anything.
    Unmatched { sent: String },
}

impl std::fmt::Display for ReplyProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAnAck => {
                write!(f, "the reply is not an HL7 acknowledgement (no MSA segment with an acknowledgement code)")
            }
            Self::NotAnAckCode { code } => write!(
                f,
                "MSA-1 \"{}\" is not an HL7 acknowledgement code (AA, AE, AR, CA, CE or CR)",
                code
            ),
            Self::OtherMessage { acknowledged, sent } => write!(
                f,
                "the ACK acknowledges message control ID {}, not {} (MSA-2 does not match MSH-10)",
                acknowledged, sent
            ),
            Self::Unmatched { sent } => write!(
                f,
                "the ACK names no message (MSA-2 is empty), so it cannot be matched to message control ID {}; MSA-2 must repeat the MSH-10 of the message acknowledged",
                sent
            ),
        }
    }
}

/// Whether `reply` acknowledges `sent`: None when it does, whatever its
/// code of table 0008 (an AE for this message is an answer about it); any
/// other MSA-1 acknowledges nothing (see [`ReplyProblem::NotAnAckCode`]).
/// An acceptance that names no message (MSA-2 empty) is not taken as one
/// of this message; a rejection naming none is still a rejection. A
/// message sent without MSH-10 cannot be matched, and its reply is taken
/// at its word.
pub fn reply_problem(sent: &str, reply: &str) -> Option<ReplyProblem> {
    let Some(code) = ack_code_of(reply) else {
        return Some(ReplyProblem::NotAnAck);
    };
    if !is_ack_code(&code) {
        return Some(ReplyProblem::NotAnAckCode { code: code.escape_default().to_string() });
    }
    let sent_id = extract_message_control_id(sent)?;
    match acknowledged_control_id(reply) {
        Some(acknowledged) => {
            (acknowledged != sent_id).then(|| ReplyProblem::OtherMessage { acknowledged, sent: sent_id })
        }
        None => matches!(code.as_str(), "AA" | "CA").then(|| ReplyProblem::Unmatched { sent: sent_id }),
    }
}

fn msa_field(response: &str, n: usize) -> Option<String> {
    let segments: Vec<&str> = response.split(['\r', '\n']).collect();
    let sep = segments
        .iter()
        .find_map(|seg| seg.strip_prefix("MSH").and_then(|rest| rest.chars().next()))
        .unwrap_or('|');
    segments
        .iter()
        .find(|seg| seg.starts_with("MSA") && seg[3..].starts_with(sep))
        .and_then(|msa| msa.split(sep).nth(n))
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(str::to_string)
}

/// The MSH segment of `message`, split on the field separator its MSH-1
/// declares: `["MSH", MSH-2, MSH-3, …]`, so MSH-n sits at index n - 1.
///
/// Segments end with CR, LF or CR LF; a byte-order mark and blank lines
/// before the header are skipped. None when there is no MSH segment.
fn msh_fields(message: &str) -> Option<(char, Vec<&str>)> {
    let msh = msh_segment(message)?;
    let sep = msh[3..].chars().next().filter(|c| !c.is_alphanumeric() && !c.is_whitespace())?;
    Some((sep, msh.split(sep).collect()))
}

/// The MSH segment of `message`, without its segment terminator.
fn msh_segment(message: &str) -> Option<&str> {
    message
        .trim_start_matches('\u{FEFF}')
        .split(['\r', '\n'])
        .map(|seg| seg.trim_start_matches('\u{FEFF}'))
        .find(|seg| seg.starts_with("MSH"))
}

/// Whether the MSH of `message` declares its delimiters as the parser
/// reads them (MSH-1 and MSH-2: see [`Delimiters::from_msh`]).
fn declares_delimiters(message: &str) -> bool {
    // With its terminator, as the parser sees it inside a message.
    msh_segment(message).is_some_and(|msh| Delimiters::from_msh(format!("{msh}\r").as_bytes()).is_ok())
}

/// `value` as text in a field of a message with the standard delimiters
/// `|^~\&`: each of them written as its escape sequence.
fn escaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '|' => out.push_str("\\F\\"),
            '^' => out.push_str("\\S\\"),
            '~' => out.push_str("\\R\\"),
            '\\' => out.push_str("\\E\\"),
            '&' => out.push_str("\\T\\"),
            _ => out.push(c),
        }
    }
    out
}

/// MSH-`n` of `message` (n >= 2), trimmed; None when absent or empty.
fn msh_field(message: &str, n: usize) -> Option<String> {
    let (_, fields) = msh_fields(message)?;
    fields.get(n - 1).map(|f| f.trim()).filter(|f| !f.is_empty()).map(str::to_string)
}

/// Extract MSH-10 (Message Control ID) from raw HL7 text, whatever field
/// separator MSH-1 declares.
pub fn extract_message_control_id(message: &str) -> Option<String> {
    msh_field(message, 10)
}

/// Extract MSH-3 (Sending Application) from raw HL7 text.
pub fn extract_sending_app(message: &str) -> Option<String> {
    msh_field(message, 3)
}

/// Whether an HL7 version (MSH-12, e.g. "2.3.1") is at least `min`.
fn version_at_least(version: &str, min: &[u32]) -> bool {
    let parts: Vec<u32> = version.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect();
    for (i, want) in min.iter().enumerate() {
        let have = parts.get(i).copied().unwrap_or(0);
        if have != *want {
            return have > *want;
        }
    }
    true
}

/// A Message Control ID for an ACK that no other ACK of this run shares:
/// "ACK" and a millisecond timestamp, 20 characters (the MSH-10 length in
/// v2.5). The timestamp is issued process-wide and never repeats: when
/// ACKs come faster than one per millisecond each takes the next
/// millisecond after the last one issued, so the IDs run briefly ahead of
/// the clock instead of wrapping.
fn next_ack_control_id() -> String {
    use std::sync::atomic::{AtomicI64, Ordering};
    static LAST_MS: AtomicI64 = AtomicI64::new(0);
    let now = Local::now().timestamp_millis();
    let prev = LAST_MS
        .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |last| Some(now.max(last + 1)))
        .unwrap_or(now);
    let ms = now.max(prev + 1);
    let at = chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.with_timezone(&Local))
        .unwrap_or_else(Local::now);
    format!("ACK{}", at.format("%Y%m%d%H%M%S%3f"))
}

/// Build the acknowledgment of `message` with MSA-1 `ack_code` ("AA",
/// "AE", "AR", or a commit-mode code) and an optional MSA-3 text.
///
/// The ACK mirrors the message it answers, as HL7 expects of a receiver:
/// - the field separator and encoding characters of its MSH;
/// - sender and receiver swapped (MSH-3/4 are the message's MSH-5/6, and
///   the other way round), with "BridgeLab" when the message named no
///   receiving application;
/// - MSH-9 `ACK^<trigger>^ACK` (the message structure from v2.3.1 on);
/// - the message's processing ID (MSH-11), version (MSH-12) and
///   character set (MSH-18);
/// - MSA-2 its Message Control ID (MSH-10).
///
/// MSH-10 of the ACK itself is unique per ACK, and MSH-7 is local time
/// with its UTC offset.
///
/// A header whose MSH-1 and MSH-2 do not declare the delimiters as the
/// parser reads them (too few, a letter, one character declared twice) is
/// not mirrored: the ACK uses the standard delimiters `|^~\&`, so that its
/// sender can read it, and what it copies from the header is written with
/// escape sequences where it holds one of them. Its MSH-9 is plain `ACK`,
/// the trigger event being unreadable. A message without MSH gets the
/// standard delimiters, P and 2.5, and an empty MSA-2.
pub fn ack_for(message: &str, ack_code: &str, text_message: Option<&str>) -> String {
    let (declared_sep, fields) = msh_fields(message).unwrap_or(('|', Vec::new()));
    let readable = declares_delimiters(message);
    let field = |n: usize| -> Cow<'_, str> {
        let value = fields.get(n - 1).map(|f| f.trim()).unwrap_or("");
        if readable { Cow::Borrowed(value) } else { Cow::Owned(escaped(value)) }
    };
    fn or(value: Cow<'_, str>, default: &str) -> String {
        if value.is_empty() { default.to_string() } else { value.into_owned() }
    }
    let (sep, encoding_chars) = match fields.get(1) {
        Some(declared) if readable => (declared_sep, *declared),
        _ => ('|', "^~\\&"),
    };
    let comp = encoding_chars.chars().next().unwrap_or('^');
    let version = or(field(12), "2.5");
    let message_type_field = field(9);
    let trigger = message_type_field.split(comp).nth(1).map(str::trim).unwrap_or("");
    let message_type = match (trigger.is_empty(), version_at_least(version.split(comp).next().unwrap_or(""), &[2, 3, 1])) {
        (true, _) => "ACK".to_string(),
        (false, true) => format!("ACK{c}{}{c}ACK", trigger, c = comp),
        (false, false) => format!("ACK{c}{}", trigger, c = comp),
    };
    let s = sep.to_string();
    let mut msh = vec![
        "MSH".to_string(),
        encoding_chars.to_string(),
        or(field(5), "BridgeLab"),
        field(6).into_owned(),
        field(3).into_owned(),
        field(4).into_owned(),
        Local::now().format("%Y%m%d%H%M%S%z").to_string(),
        String::new(),
        message_type,
        next_ack_control_id(),
        or(field(11), "P"),
        version,
    ];
    // The ACK is written in the message's character set: say so.
    if !field(18).is_empty() {
        msh.resize(17, String::new());
        msh.push(field(18).into_owned());
    }
    let mut msa = vec!["MSA".to_string(), ack_code.to_string(), field(10).into_owned()];
    if let Some(text) = text_message {
        // Our own text: never let it open a new field.
        msa.push(text.replace(sep, " "));
    }
    format!("{}\r{}\r", msh.join(&s), msa.join(&s))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a code of HL7 table 0008 acknowledges anything: an MSA-1 that
    /// only looks like AA was taken for an answer, shown as a reply and
    /// filed under no outcome at all.
    #[test]
    fn an_msa_1_outside_table_0008_acknowledges_nothing() {
        let sent = "MSH|^~\\&|A|B|C|D|20260101||ADT^A01|MSG1|P|2.5\rPID|1\r";
        let reply = |code: &str| format!("MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|{code}|MSG1\r");
        for code in ACK_CODES {
            assert_eq!(reply_problem(sent, &reply(code)), None, "{code}");
        }
        for (code, shown) in [
            ("\u{410}\u{410}", r"\u{410}\u{410}"),
            ("AA\u{200b}", r"AA\u{200b}"),
            ("aa", "aa"),
            ("Ca", "Ca"),
            ("AR      AA", "AR      AA"),
            ("AE\tAA", r"AE\tAA"),
            ("OK", "OK"),
        ] {
            let problem = reply_problem(sent, &reply(code));
            assert_eq!(problem, Some(ReplyProblem::NotAnAckCode { code: shown.into() }), "{code:?}");
            assert!(problem.unwrap().to_string().starts_with(&format!("MSA-1 \"{shown}\" is not an HL7 acknowledgement code")));
        }
        // Even naming no message: a lower-case "aa" is no acceptance to match.
        assert_eq!(
            reply_problem(sent, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|aa\r"),
            Some(ReplyProblem::NotAnAckCode { code: "aa".into() })
        );
        assert_eq!(
            serde_json::to_value(ReplyProblem::NotAnAckCode { code: "aa".into() }).unwrap(),
            serde_json::json!({ "kind": "not_an_ack_code", "code": "aa" })
        );
    }

    #[test]
    fn a_reply_for_another_message_or_not_hl7_is_not_an_acknowledgement() {
        let sent = "MSH|^~\\&|A|B|C|D|20260101||ADT^A01|MSG1|P|2.5\rPID|1\r";
        assert_eq!(reply_problem(sent, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|AA|MSG1\r"), None);
        // An AE about this message is an answer about it.
        assert_eq!(reply_problem(sent, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|AE|MSG1\r"), None);
        assert_eq!(
            reply_problem(sent, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|AA|SOMEONE_ELSE\r"),
            Some(ReplyProblem::OtherMessage { acknowledged: "SOMEONE_ELSE".into(), sent: "MSG1".into() })
        );
        assert_eq!(reply_problem(sent, "HTTP/1.1 400 Bad Request\r\n\r\n"), Some(ReplyProblem::NotAnAck));
        // Read with the reply's own separators.
        assert_eq!(reply_problem(sent, "MSH#^~\\&#C#D#A#B#20260101##ACK#X#P#2.5\rMSA#AA#MSG1\r"), None);
        // An acceptance that names no message cannot be matched to this one.
        let unmatched = Some(ReplyProblem::Unmatched { sent: "MSG1".into() });
        assert_eq!(reply_problem(sent, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|AA\r"), unmatched);
        assert_eq!(reply_problem(sent, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|CA||\r"), unmatched);
        assert!(unmatched.unwrap().to_string().starts_with("the ACK names no message (MSA-2 is empty)"));
        // A rejection naming no message is still a rejection.
        assert_eq!(reply_problem(sent, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|AE\r"), None);
        // Sent without MSH-10: nothing to match against, taken at its word.
        let no_id = "MSH|^~\\&|A|B|C|D|20260101||ADT^A01||P|2.5\r";
        assert_eq!(reply_problem(no_id, "MSA|AA|Z\r"), None);
        assert_eq!(reply_problem(no_id, "MSH|^~\\&|C|D|A|B|20260101||ACK|X|P|2.5\rMSA|AA\r"), None);
        assert_eq!(
            ReplyProblem::OtherMessage { acknowledged: "Z".into(), sent: "MSG1".into() }.to_string(),
            "the ACK acknowledges message control ID Z, not MSG1 (MSA-2 does not match MSH-10)"
        );
    }

    #[test]
    fn acknowledged_control_id_reads_msa2() {
        let ack = "MSH|^~\\&|R||S||20260101||ACK|A1|P|2.5\rMSA|AA|MSG42\r";
        assert_eq!(acknowledged_control_id(ack).as_deref(), Some("MSG42"));
        assert_eq!(acknowledged_control_id("MSA|AA\r"), None);
    }

    #[test]
    fn ack_code_is_read_from_msa_1() {
        let ack = ack_for("MSH|^~\\&|A|B|C|D|20260101||ADT^A01|MSG002|P|2.5\r", "AE", Some("Error in PID"));
        assert_eq!(ack_code_of(&ack).as_deref(), Some("AE"));
        assert_eq!(
            ack_code_of("MSH|^~\\&|R||S||20260101||ACK^A01^ACK|1|P|2.5\nMSA|CA|1\n").as_deref(),
            Some("CA"),
            "LF-separated responses are read too"
        );
        assert_eq!(ack_code_of("MSA|AR|1"), Some("AR".to_string()), "a bare MSA still counts");
        assert_eq!(ack_code_of(""), None);
        assert_eq!(ack_code_of("HTTP/1.1 200 OK"), None);
        assert_eq!(ack_code_of("MSH|^~\\&|R||S||20260101||ADT^A01|1|P|2.5\rPID|1"), None, "not an ACK");
        assert_eq!(ack_code_of("MSH|^~\\&|R||S\rMSA||1"), None, "empty MSA-1");
        assert_eq!(ack_code_of("MSH|^~\\&|R||S\rMSA|aa|1").as_deref(), Some("aa"), "returned as sent");
        // Codex review: the field separator is the ACK's own MSH-1, not
        // always "|".
        assert_eq!(
            ack_code_of("MSH*^~\\&*R**S**20260101**ACK*1*P*2.5\rMSA*AA*123").as_deref(),
            Some("AA")
        );
        assert_eq!(ack_code_of("MSH*^~\\&*R\rMSA|AE|1"), None, "MSA must use the declared separator");
        assert_eq!(ack_code_of("MSAX|AA|1"), None, "MSAX is not MSA");
    }

    /// The ACK mirrors the message: swapped sender and receiver, trigger,
    /// processing ID, version, charset and separators, and MSA-2.
    #[test]
    fn the_ack_mirrors_the_message_header() {
        let msg = "MSH|^~\\&|LAB|HOSP|EHR|WARD|20260101120000||ORU^R01^ORU_R01|C42|T|2.3|||||ITA|8859/1\rPID|1\r";
        let ack = ack_for(msg, "AA", None);
        let msh: Vec<&str> = ack.split('\r').next().unwrap().split('|').collect();
        assert_eq!(&msh[..6], ["MSH", "^~\\&", "EHR", "WARD", "LAB", "HOSP"]);
        assert_eq!(msh[8], "ACK^R01", "no message structure before v2.3.1");
        assert_eq!((msh[10], msh[11]), ("T", "2.3"));
        assert_eq!(msh[17], "8859/1");
        assert_eq!(msh[9].len(), 20);
        assert!(ack.contains("\rMSA|AA|C42\r"), "{ack}");

        let v25 = ack_for("MSH|^~\\&|A||||20260101||ADT^A01|X|P|2.5.1\r", "AE", Some("bad | text"));
        assert!(v25.starts_with("MSH|^~\\&|BridgeLab||A||"), "{v25}");
        assert!(v25.contains("|ACK^A01^ACK|"));
        assert!(v25.contains("|P|2.5.1\rMSA|AE|X|bad   text\r"), "{v25}");
    }

    /// A header whose MSH-1 and MSH-2 do not declare the delimiters gets
    /// an ACK with the standard ones, which its sender can read: mirrored,
    /// they gave an ACK no more readable than the message. What it copies
    /// is escaped, and still names the message.
    #[test]
    fn an_unreadable_header_gets_an_ack_with_the_standard_delimiters() {
        for (msg, control_id) in [
            ("MSH|^^\\&|A|B|C|D|20240101||ADT^A01|X2|P|2.5\r", "X2"),
            ("MSH|A~\\&|A|B|C|D|20240101||ADT^A01|X3|P|2.5\r", "X3"),
            ("MSH|^~|A|B|C|D|20240101||ADT^A01|X4|T|2.3\r", "X4"),
            ("MSH|^~\r", ""),
            ("MSH", ""),
        ] {
            let ack = ack_for(msg, "AR", Some("Message header cannot be read"));
            assert!(Delimiters::from_msh(ack.as_bytes()).is_ok(), "{msg:?}: {ack:?}");
            let msh: Vec<&str> = ack.split('\r').next().unwrap().split('|').collect();
            assert_eq!(msh[1], "^~\\&", "{ack:?}");
            assert_eq!(msh[8], "ACK", "the trigger event cannot be read: {ack:?}");
            assert!(ack.ends_with(&format!("\rMSA|AR|{control_id}|Message header cannot be read\r")), "{ack:?}");
        }
        let ack = ack_for("MSH|^~|A|B|C|D|20240101||ADT^A01|X4|T|2.3\r", "AR", None);
        assert!(ack.starts_with("MSH|^~\\&|C|D|A|B|"), "{ack:?}");
        assert!(ack.contains("|T|2.3\rMSA|AR|X4\r"), "{ack:?}");
        // Values holding a standard delimiter keep it as an escape sequence
        // instead of being split by it.
        let ack = ack_for("MSH#^^\\&#L|1#H&2#R~3#F\\4#20240101##ADT^A01#ID|5#P#2.5\r", "AR", None);
        assert!(ack.starts_with("MSH|^~\\&|R\\R\\3|F\\E\\4|L\\F\\1|H\\T\\2|"), "{ack:?}");
        assert!(ack.ends_with("\rMSA|AR|ID\\F\\5\r"), "{ack:?}");
        // A header read with three encoding characters is still mirrored.
        assert!(ack_for("MSH|^~\\|A|B|C|D|1||ADT^A01|Y|P|2.5\r", "AA", None).starts_with("MSH|^~\\|C|D|A|B|"));
    }

    #[test]
    fn every_ack_gets_its_own_control_id() {
        let msg = "MSH|^~\\&|A|B|C|D|20260101||ADT^A01|X|P|2.5\r";
        let ids: std::collections::HashSet<String> = (0..50)
            .map(|_| ack_for(msg, "AA", None).split('|').nth(9).unwrap().to_string())
            .collect();
        assert_eq!(ids.len(), 50);
        // Far more than any per-second or per-millisecond budget, from
        // several threads at once: still no repeat, still 20 characters.
        let handles: Vec<_> = (0..4)
            .map(|_| std::thread::spawn(|| (0..5000).map(|_| next_ack_control_id()).collect::<Vec<_>>()))
            .collect();
        let all: Vec<String> = handles.into_iter().flat_map(|h| h.join().unwrap()).collect();
        assert!(all.iter().all(|id| id.len() == 20), "{:?}", all.first());
        let unique: std::collections::HashSet<&String> = all.iter().collect();
        assert_eq!(unique.len(), all.len());
    }

    /// Other separators, CR-only segments, a BOM and leading blank lines
    /// all still give the control ID; a short MSH does not borrow a field
    /// from the next segment.
    #[test]
    fn control_id_is_read_with_the_declared_separator() {
        let hash = "MSH#^~\\&#A#B#C#D#20260101##ADT^A01#HASH1#P#2.5\rPID#1";
        assert_eq!(extract_message_control_id(hash).as_deref(), Some("HASH1"));
        let ack = ack_for(hash, "AA", None);
        assert!(ack.starts_with("MSH#^~\\&#C#D#A#B#"), "{ack}");
        assert!(ack.contains("\rMSA#AA#HASH1\r"), "{ack}");
        assert_eq!(extract_message_control_id("MSH|^~\\&|A\rPID|1||2|3|4|5|6|7|8"), None);
        assert_eq!(ack_for("MSH|^~\\&|A\rPID|1||2|3|4|5|6|7|8", "AA", None).split('\r').nth(1), Some("MSA|AA|"));
        assert_eq!(extract_message_control_id("\u{FEFF}MSH|^~\\&|A|B|C|D|E||F|BOM1|P|2.5").as_deref(), Some("BOM1"));
        assert_eq!(extract_message_control_id("\r\nMSH|^~\\&|A|B|C|D|E||F|LEAD1|P|2.5").as_deref(), Some("LEAD1"));
        assert_eq!(extract_message_control_id("PID|1"), None);
    }

    #[test]
    fn test_extract_message_control_id() {
        let msg = "MSH|^~\\&|SendApp|SF|RecvApp|RF|20230101||ADT^A01|CTRL123|P|2.5";
        assert_eq!(extract_message_control_id(msg), Some("CTRL123".into()));
    }

    #[test]
    fn test_extract_sending_app() {
        let msg = "MSH|^~\\&|MyApp|SF|RecvApp|RF|20230101||ADT^A01|CTRL|P|2.5";
        assert_eq!(extract_sending_app(msg), Some("MyApp".into()));
    }
}
