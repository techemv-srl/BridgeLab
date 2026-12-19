//! Synthetic files of many messages, in the shapes interface engines write
//! them, for the tests and the benchmark: no real engine log is at hand.
//! `scripts/make-message-log.mjs` writes the same shapes to disk, for
//! trying the app on them.
//!
//! What each shape rests on is noted on [`Style`]. The messages themselves
//! are made up (ADT and ORU in v2.5, fixed seed), sized like real ones:
//! about 1.3 KB on average.

/// splitmix64: a fixed seed gives the same file everywhere.
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

/// How the messages are laid out in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Style {
    /// One message after another, every segment ended by CR: what most
    /// engines' file writers produce.
    Cr,
    Lf,
    CrLf,
    /// An MLLP capture saved raw ("Follow TCP stream", both directions):
    /// `<VT>` message `<CR><FS><CR>`, an ACK frame after every fifth
    /// message, and every fourth frame glued to the next (`<FS><VT>`).
    Mllp,
    /// An FHS/BHS batch file, 100 messages to a batch, BTS-1 counting them.
    Batch,
    /// Messages that declare different field separators (`|` and `*`), LF.
    MixedDelimiters,
    /// Mirth Connect's server log, whose documented log4j pattern is
    /// `%-5p %d [%t] %c: %m%n`, when a channel logs each message it
    /// receives (`logger.info(...)` in a transformer): the message, with
    /// its CR segment ends, after the log prefix on the same line; the
    /// response logged on a line of its own.
    Mirth,
    /// Rhapsody-style log (assumed layout): a time-stamped line saying a
    /// message was received, the message on the lines after it with CR LF
    /// segment ends, a blank line.
    Rhapsody,
    /// Cloverleaf's "nl" file protocol: one message per line, segments
    /// ended by CR, messages by LF.
    Cloverleaf,
    /// Iguana-style log export (assumed layout): a bracketed time stamp and
    /// channel, the message with LF segment ends, a dashed separator line.
    Iguana,
}

impl Style {
    pub(crate) const ALL: [Style; 10] = [
        Style::Cr,
        Style::Lf,
        Style::CrLf,
        Style::Mllp,
        Style::Batch,
        Style::MixedDelimiters,
        Style::Mirth,
        Style::Rhapsody,
        Style::Cloverleaf,
        Style::Iguana,
    ];

    /// Whether messages come with a log line or prefix.
    pub(crate) fn has_log(self) -> bool {
        matches!(self, Style::Mirth | Style::Rhapsody | Style::Iguana)
    }
}

/// A generated file and what the list should find in it.
pub(crate) struct Sample {
    pub text: String,
    /// MSH-10 of each message, in order (ACK frames included).
    pub ids: Vec<String>,
    /// Segments of each message.
    pub segments: Vec<u32>,
}

const FAMILY: [&str; 12] = ["ROSSI", "BIANCHI", "MÜLLER", "O\\T\\BRIEN", "DUPONT", "GARCÍA", "SMITH", "KOWALSKI", "NGUYEN", "JANSEN", "FERRARI", "LEBLANC"];
const GIVEN: [&str; 10] = ["MARIO", "ANNA", "JÜRGEN", "MARIE", "JOSÉ", "JOHN", "ZOFIA", "LINH", "PIETER", "GIULIA"];
const TESTS: [(&str, &str, &str); 8] = [
    ("718-7", "Hemoglobin", "g/dL"),
    ("2345-7", "Glucose", "mg/dL"),
    ("2160-0", "Creatinine", "mg/dL"),
    ("6690-2", "Leukocytes", "10*3/uL"),
    ("777-3", "Platelets", "10*3/uL"),
    ("2951-2", "Sodium", "mmol/L"),
    ("2823-3", "Potassium", "mmol/L"),
    ("1742-6", "ALT", "U/L"),
];

/// The segments of message `n` (from 1), written with field separator `f`.
fn message(rng: &mut Rng, n: usize, f: char) -> Vec<String> {
    let id = format!("MSG{n:06}");
    let seconds = n * 7;
    let ts = format!("20260302{:02}{:02}{:02}", (8 + seconds / 3600) % 24, seconds / 60 % 60, seconds % 60);
    let (family, given) = (rng.pick(&FAMILY), rng.pick(&GIVEN));
    let sex = if rng.below(2) == 0 { "F" } else { "M" };
    let mrn = 100_000 + rng.below(900_000);
    let dob = format!("19{:02}{:02}{:02}", 30 + rng.below(70), 1 + rng.below(12), 1 + rng.below(28));
    let pid = format!(
        "PID{f}1{f}{f}{mrn}^^^OSP^MR~{nat}^^^NAT^SS{f}{f}{family}^{given}^^^^^L{f}{f}{dob}{f}{sex}{f}{f}2106-3^White^HL70005{f}VIA ROMA {house}^^MILANO^MI^20100^ITA^H{f}{f}^PRN^PH^^39^02^{phone}{f}{f}ITA^Italian^HL70296{f}M{f}{f}{account}^^^OSP^AN",
        nat = 10_000_000 + rng.below(90_000_000),
        house = 1 + rng.below(200),
        phone = 1_000_000 + rng.below(9_000_000),
        account = 500_000 + rng.below(500_000),
    );
    let pv1 = format!(
        "PV1{f}1{f}{class}{f}MED^{room}^{bed}^OSP^^^^MEDICINA{f}{f}{f}{f}{doc}^VERDI^LUCA^^^DR^^^OSP^L^^^DN{f}{f}{f}MED{f}{f}{f}{f}{f}{f}{f}{f}{f}V{visit}^^^OSP^VN{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{f}{ts}",
        class = rng.pick(&["I", "O", "E"]),
        room = 100 + rng.below(300),
        bed = 1 + rng.below(4),
        doc = 1000 + rng.below(9000),
        visit = 700_000 + rng.below(300_000),
    );
    let msh = |kind: &str| format!("MSH{f}^~\\&{f}PAS{f}OSPEDALE^1.2.3.4^ISO{f}LIS{f}LAB{f}{ts}{f}{f}{kind}{f}{id}{f}P{f}2.5{f}{f}{f}AL{f}NE{f}ITA{f}UNICODE UTF-8");
    let mut out = Vec::new();
    if n.is_multiple_of(3) {
        out.push(msh("ADT^A01^ADT_A01"));
        out.push(format!("EVN{f}A01{f}{ts}{f}{f}{f}OPER^ROSSI^ANNA"));
        out.push(pid);
        out.push(format!("NK1{f}1{f}{}^{}{f}SPO^Spouse^HL70063{f}VIA ROMA 1^^MILANO^MI^20100^ITA{f}^PRN^PH^^39^02^5550101", rng.pick(&FAMILY), rng.pick(&GIVEN)));
        out.push(pv1);
        for k in 1..=1 + rng.below(3) {
            out.push(format!("AL1{f}{k}{f}DA{f}{}^{}^L{f}MO{f}Rash", 70_000 + rng.below(1000), rng.pick(&["Penicillin", "Aspirin", "Latex", "Iodine"])));
        }
        out.push(format!("DG1{f}1{f}I10{f}I10^Essential hypertension^I10{f}{f}{ts}{f}A"));
    } else {
        let order = 300_000 + rng.below(700_000);
        out.push(msh("ORU^R01^ORU_R01"));
        out.push(pid);
        out.push(pv1);
        out.push(format!("ORC{f}RE{f}{order}^PAS{f}{order}^LIS{f}{f}CM{f}{f}{f}{f}{ts}"));
        out.push(format!("OBR{f}1{f}{order}^PAS{f}{order}^LIS{f}24323-8^Comprehensive metabolic panel^LN{f}{f}{f}{ts}{f}{f}{f}{f}{f}{f}{f}{ts}{f}BLD^Blood{f}{f}{f}{f}{f}{f}{f}{ts}{f}{f}LAB{f}F"));
        for k in 1..=7 + rng.below(9) {
            let (code, name, unit) = TESTS[rng.below(TESTS.len())];
            // "10*3/uL" would split a field under the `*` separator.
            let unit = if f == '*' { unit.replace('*', "E") } else { unit.to_string() };
            let (kind, value) = match rng.below(10) {
                0 => ("SN", format!("<^{}", 1 + rng.below(50))),
                1 => ("ST", "See note".to_string()),
                _ => ("NM", format!("{}.{}", rng.below(300), rng.below(10))),
            };
            out.push(format!("OBX{f}{k}{f}{kind}{f}{code}^{name}^LN{f}{f}{value}{f}{unit}{f}3.5-5.0{f}{flag}{f}{f}{f}F{f}{f}{f}{ts}{f}LAB^Laboratorio^L", flag = rng.pick(&["", "", "", "H", "L"])));
        }
        if rng.below(4) == 0 {
            out.push(format!("NTE{f}1{f}L{f}Specimen slightly hemolyzed \\T\\ recollected"));
        }
    }
    out
}

/// A file of `count` messages laid out in `style`.
pub(crate) fn sample(style: Style, count: usize, seed: u64) -> Sample {
    let mut rng = Rng::new(seed);
    let mut s = Sample { text: String::new(), ids: Vec::new(), segments: Vec::new() };
    if style == Style::Batch {
        s.text.push_str("FHS|^~\\&|LIS|LAB|PAS|OSP|20260302080000||results.hl7\r");
    }
    let mut in_batch = 0;
    for n in 1..=count {
        let f = if style == Style::MixedDelimiters && n.is_multiple_of(2) { '*' } else { '|' };
        let segs = message(&mut rng, n, f);
        s.ids.push(format!("MSG{n:06}"));
        s.segments.push(segs.len() as u32);
        let ts = format!("2026-03-02 {:02}:{:02}:{:02}", (8 + n * 7 / 3600) % 24, n * 7 / 60 % 60, n * 7 % 60);
        let t = &mut s.text;
        match style {
            Style::Cr | Style::Lf | Style::CrLf | Style::MixedDelimiters => {
                let eol = match style {
                    Style::Cr => "\r",
                    Style::CrLf => "\r\n",
                    _ => "\n",
                };
                for seg in &segs {
                    t.push_str(seg);
                    t.push_str(eol);
                }
            }
            Style::Mllp => {
                t.push('\u{0B}');
                t.push_str(&segs.join("\r"));
                t.push_str(if n.is_multiple_of(4) { "\r\u{1C}" } else { "\r\u{1C}\r" });
                if n.is_multiple_of(5) {
                    let ack = format!("ACK{n:06}");
                    t.push_str(&format!("\u{0B}MSH|^~\\&|LIS|LAB|PAS|OSP|20260302080000||ACK^R01^ACK|{ack}|P|2.5\rMSA|AA|MSG{n:06}\r\u{1C}\r"));
                    s.ids.push(ack);
                    s.segments.push(2);
                }
            }
            Style::Batch => {
                if in_batch == 0 {
                    t.push_str(&format!("BHS|^~\\&|LIS|LAB|PAS|OSP|20260302080000||||B{n:06}\r"));
                }
                for seg in &segs {
                    t.push_str(seg);
                    t.push('\r');
                }
                in_batch += 1;
                if in_batch == 100 || n == count {
                    t.push_str(&format!("BTS|{in_batch}\r"));
                    in_batch = 0;
                }
            }
            Style::Mirth => {
                t.push_str(&format!("INFO  {ts},{:03} [ADT_IN Source Connector] transformer: Received: ", n % 1000));
                t.push_str(&segs.join("\r"));
                t.push('\n');
                if n.is_multiple_of(2) {
                    t.push_str(&format!("INFO  {ts},{:03} [ADT_IN Destination 1] response: AA (MSG{n:06})\n", (n + 37) % 1000));
                }
            }
            Style::Rhapsody => {
                t.push_str(&format!("{ts}.{:03} INFO  [Route 'Lab results'] Message {} received from input 'TCP server':\r\n", n % 1000, 900_000 + n));
                for seg in &segs {
                    t.push_str(seg);
                    t.push_str("\r\n");
                }
                t.push_str("\r\n");
            }
            Style::Cloverleaf => {
                t.push_str(&segs.join("\r"));
                t.push('\n');
            }
            Style::Iguana => {
                t.push_str(&format!("[{}] [Lab In] Message 0-{n} (inbound):\n", ts.replace('-', "/")));
                for seg in &segs {
                    t.push_str(seg);
                    t.push('\n');
                }
                t.push_str("--------------------------------------------------------------------\n");
            }
        }
    }
    if style == Style::Batch {
        s.text.push_str("FTS|1\r");
    }
    s
}
