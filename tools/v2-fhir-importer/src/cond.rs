//! Compiling the guide's conditions.
//!
//! The guide documents a small language (`IF X VALUED`, `IF X EQUALS "A"`,
//! `IN (…)`, `LST.COUNT`, `LENGTH`, `GREATER THAN`, `AND`/`OR`/`NOT`,
//! parentheses) and the published ANTLR grammar knows even less. The
//! spreadsheets use more: `IS` (its most frequent word), `=`, `COUNT`,
//! `DOES NOT EXIST`, a subject shared by two references (`IF PID-33 AND
//! PID-34 VALUED`), a subject left out (`IF NOT VALUED`), a repeated `IF`,
//! unclosed parentheses and quotes, and typos (`VALUE`, `AREA`).
//!
//! The parser accepts the documented language and, on top of it, each of
//! those habits whose meaning is not in doubt. Every one it had to accept
//! is recorded as a fix, so the report can tell a condition read as
//! written from one read with goodwill. What it cannot read, it refuses:
//! the row is then not shipped.

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::model::{Cond, Operand, SrcRef};

/// Where a condition is read: what an implicit subject or a bare
/// component number refers to.
#[derive(Debug, Clone, Default)]
pub struct Ctx {
    /// Segment id of a segment map (`PID`), or None.
    pub segment: Option<String>,
    /// Data type of a data type map (`XAD`), or None.
    pub datatype: Option<String>,
    /// The row's own field or component number.
    pub src: Option<u32>,
    /// The v2 data type of the row's field (`CWE`), so that `CWE.3` in a
    /// segment map reads as a component of that field.
    pub v2_type: Option<String>,
    /// Every segment id the guide knows, to tell `ORC.1` (a field written
    /// with a dot) from `XAD.7` (a component).
    pub segments: Rc<BTreeSet<String>>,
}

impl Ctx {
    /// The row's own source as a reference: the subject of `IF NOT VALUED`.
    fn own_source(&self) -> Option<SrcRef> {
        let src = self.src?;
        if let Some(dt) = &self.datatype {
            return Some(SrcRef { dt: Some(dt.clone()), c: Some(src), ..Default::default() });
        }
        let seg = self.segment.as_ref()?;
        Some(SrcRef { seg: Some(seg.clone()), f: Some(src), ..Default::default() })
    }
}

/// A condition that compiled.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    pub cond: Cond,
    /// `NOT VALUED ERROR`: the condition marks a message that cannot be
    /// converted.
    pub error: bool,
    /// The liberties taken to read it; empty when it follows the
    /// documented syntax.
    pub fixes: Vec<&'static str>,
}

pub fn compile(text: &str, ctx: &Ctx) -> Result<Compiled, String> {
    let mut fixes = Vec::new();
    let tokens = lex(text, &mut fixes)?;
    let mut p = Parser { tokens, pos: 0, fixes, ctx, error: false, last_subject: None };
    let cond = p.parse()?;
    let mut fixes = p.fixes;
    fixes.extend(reference_fixes(text, ctx));
    fixes.sort_unstable();
    fixes.dedup();
    Ok(Compiled { cond, error: p.error, fixes })
}

// ---------------------------------------------------------------------------
// Lexer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Str(String),
    Num(u32),
    LParen,
    RParen,
    Comma,
    Sym(&'static str),
}

fn lex(text: &str, fixes: &mut Vec<&'static str>) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            _ if c.is_whitespace() => i += 1,
            '(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            ',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            '"' | '\'' | '\u{201c}' | '\u{201d}' => {
                if c == '\'' {
                    fixes.push("single quotes");
                }
                if c != '"' && c != '\'' {
                    fixes.push("typographic quotes");
                }
                let close = |ch: char| if c == '\'' { ch == '\'' } else { matches!(ch, '"' | '\u{201c}' | '\u{201d}') };
                let start = i + 1;
                let mut j = start;
                while j < chars.len() && !close(chars[j]) {
                    j += 1;
                }
                if j >= chars.len() {
                    return Err("unterminated quote".into());
                }
                out.push(Tok::Str(chars[start..j].iter().collect()));
                i = j + 1;
            }
            '=' => {
                out.push(Tok::Sym("="));
                i += 1;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                out.push(Tok::Sym("!="));
                i += 2;
            }
            '<' | '>' => {
                let eq = chars.get(i + 1) == Some(&'=');
                out.push(Tok::Sym(match (c, eq) {
                    ('<', false) => "<",
                    ('<', true) => "<=",
                    ('>', false) => ">",
                    _ => ">=",
                }));
                i += if eq { 2 } else { 1 };
            }
            _ if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '-' | '_')) {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                // `("A", "S", "U", X")`: a quote opened by mistake after
                // the value instead of before it, closing a list.
                if chars.get(i) == Some(&'"') && matches!(chars.get(i + 1), Some(')') | Some(',')) {
                    fixes.push("unbalanced quote");
                    out.push(Tok::Str(word));
                    i += 1;
                    continue;
                }
                match word.parse::<u32>() {
                    Ok(n) => out.push(Tok::Num(n)),
                    Err(_) => out.push(Tok::Word(word)),
                }
            }
            other => return Err(format!("unexpected character {other:?}")),
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

/// What follows a subject: kept apart from the subject so a postfix can be
/// shared by several subjects (`IF PL.1 AND PL.2 NOT VALUED`).
#[derive(Debug, Clone)]
enum Post {
    Valued { neg: bool },
    In { neg: bool, vals: Vec<String> },
    Eq { neg: bool, rhs: Operand },
    Cmp { op: CmpOp, func: Func, rhs: Operand },
}

#[derive(Debug, Clone, Copy)]
enum CmpOp {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

#[derive(Debug, Clone, Copy)]
enum Func {
    Count,
    Length,
}

/// One term of an AND/OR chain before the shared postfixes are spread.
enum Item {
    Cond(Cond),
    /// A subject without a postfix, waiting for the next one in the chain.
    Bare(SrcRef),
    /// A predicate whose postfix bare subjects before it share.
    Pred(SrcRef, Post),
}

struct Parser<'a> {
    tokens: Vec<Tok>,
    pos: usize,
    fixes: Vec<&'static str>,
    ctx: &'a Ctx,
    error: bool,
    /// The subject of the last predicate read: what a predicate without
    /// one (`… AND NOT "SEL"`) tests.
    last_subject: Option<SrcRef>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn peek_at(&self, k: usize) -> Option<&Tok> {
        self.tokens.get(self.pos + k)
    }

    /// The keyword at the cursor, upper-cased, if it is one. Records the
    /// case and spelling liberties it takes.
    fn kw_at(&self, k: usize) -> Option<String> {
        match self.peek_at(k) {
            Some(Tok::Word(w)) => Some(w.to_ascii_uppercase()),
            _ => None,
        }
    }

    fn is_kw(&self, k: usize, kw: &str) -> bool {
        self.kw_at(k).as_deref() == Some(kw)
    }

    /// Consume keyword `kw` if it is next, noting a case liberty.
    fn eat_kw(&mut self, kw: &str) -> bool {
        if let Some(Tok::Word(w)) = self.peek() {
            if w.eq_ignore_ascii_case(kw) {
                if w != kw {
                    self.fixes.push("keyword case");
                }
                self.pos += 1;
                return true;
            }
        }
        false
    }

    fn parse(&mut self) -> Result<Cond, String> {
        if !self.eat_kw("IF") {
            return Err("does not start with IF".into());
        }
        let cond = self.or_expr()?;
        if self.pos < self.tokens.len() {
            return Err(format!("unexpected {:?}", self.tokens[self.pos]));
        }
        Ok(cond)
    }

    fn or_expr(&mut self) -> Result<Cond, String> {
        let mut items = vec![self.and_expr()?];
        while self.eat_kw("OR") {
            if self.eat_kw("IF") {
                self.fixes.push("repeated IF");
            }
            items.push(self.and_expr()?);
        }
        let items = self.spread(items)?;
        Ok(if items.len() == 1 { items.into_iter().next().unwrap() } else { Cond::Or(items) })
    }

    fn and_expr(&mut self) -> Result<Item, String> {
        let mut items = vec![self.unary()?];
        loop {
            if self.eat_kw("AND") {
                if self.eat_kw("IF") {
                    self.fixes.push("repeated IF");
                }
            } else if self.starts_term() {
                // `IF XCN.19 NOT VALUED XCN.20 NOT VALUED`.
                self.fixes.push("missing AND");
            } else {
                break;
            }
            items.push(self.unary()?);
        }
        if items.len() == 1 {
            return Ok(items.into_iter().next().unwrap());
        }
        let conds = self.spread(items)?;
        Ok(Item::Cond(Cond::And(conds)))
    }

    /// Whether the cursor starts another term (for a missing AND).
    fn starts_term(&self) -> bool {
        match self.peek() {
            Some(Tok::LParen) => true,
            Some(Tok::Word(w)) => {
                let up = w.to_ascii_uppercase();
                up == "NOT" || (!is_keyword(&up) && self.reference(w).is_some())
            }
            _ => false,
        }
    }

    /// Give bare subjects the postfix of the next predicate in the chain,
    /// then turn every item into a condition.
    fn spread(&mut self, items: Vec<Item>) -> Result<Vec<Cond>, String> {
        let mut out = Vec::with_capacity(items.len());
        let mut pending: Vec<SrcRef> = Vec::new();
        for item in items {
            match item {
                Item::Bare(r) => pending.push(r),
                Item::Pred(r, post) => {
                    if !pending.is_empty() {
                        self.fixes.push("shared postfix");
                        for p in pending.drain(..) {
                            out.push(build(p, post.clone()));
                        }
                    }
                    out.push(build(r, post));
                }
                Item::Cond(c) => {
                    if !pending.is_empty() {
                        return Err("a reference without a test".into());
                    }
                    out.push(c);
                }
            }
        }
        if !pending.is_empty() {
            return Err("a reference without a test".into());
        }
        Ok(out)
    }

    fn unary(&mut self) -> Result<Item, String> {
        if self.is_kw(0, "NOT") && !self.postfix_follows_not() {
            self.eat_kw("NOT");
            let inner = self.unary()?;
            let cond = match inner {
                Item::Cond(c) => c,
                Item::Pred(r, post) => build(r, post),
                Item::Bare(_) => return Err("NOT before a reference without a test".into()),
            };
            return Ok(Item::Cond(Cond::Not(Box::new(cond))));
        }
        self.primary()
    }

    /// `NOT VALUED`, `NOT IN`, `NOT EQUAL`, `NOT "SEL"` with no subject
    /// before them: a postfix, not a negation of what follows.
    fn postfix_follows_not(&self) -> bool {
        match self.peek_at(1) {
            Some(Tok::Str(_)) => true,
            Some(Tok::Word(w)) => {
                matches!(w.to_ascii_uppercase().as_str(), "VALUED" | "VALUE" | "IN" | "EQUALS" | "EQUAL")
            }
            _ => false,
        }
    }

    fn primary(&mut self) -> Result<Item, String> {
        if self.peek() == Some(&Tok::LParen) {
            self.pos += 1;
            if self.eat_kw("IF") {
                self.fixes.push("repeated IF");
            }
            let inner = self.or_expr()?;
            if self.peek() == Some(&Tok::RParen) {
                self.pos += 1;
            } else if self.pos >= self.tokens.len() {
                self.fixes.push("unclosed parenthesis");
            } else {
                return Err(format!("expected ) at {:?}", self.tokens[self.pos]));
            }
            return Ok(Item::Cond(inner));
        }
        // A subject, or none: `IF NOT VALUED` tests the row's own source.
        let subject = match self.peek() {
            Some(Tok::Word(w)) if !is_keyword(&w.to_ascii_uppercase()) => {
                let w = w.clone();
                let r = self.reference(&w).ok_or_else(|| format!("{w:?} is not a reference"))?;
                self.pos += 1;
                Some(r)
            }
            _ => None,
        };
        let post = self.postfix()?;
        match (subject, post) {
            (Some(r), Some(post)) => {
                self.last_subject = Some(r.clone());
                Ok(Item::Pred(r, post))
            }
            (Some(r), None) => Ok(Item::Bare(r)),
            (None, Some(post)) => {
                // The subject of the predicate before (`IF PID-11.9 IS
                // VALUED NOT EQUAL PID-12`), else the row's own source
                // (`IF NOT VALUED`).
                self.fixes.push("implicit subject");
                let r = match &self.last_subject {
                    Some(r) => r.clone(),
                    None => self.ctx.own_source().ok_or("no subject, and the row has no source")?,
                };
                self.last_subject = Some(r.clone());
                Ok(Item::Pred(r, post))
            }
            (None, None) => Err(match self.peek() {
                Some(t) => format!("unexpected {t:?}"),
                None => "condition ends early".into(),
            }),
        }
    }

    fn postfix(&mut self) -> Result<Option<Post>, String> {
        let mut is = false;
        if self.eat_kw("IS") {
            is = true;
            self.fixes.push("IS");
        } else if self.eat_kw("ARE") || self.eat_kw("AREA") {
            is = true;
            self.fixes.push("IS");
            self.fixes.push("typo");
        }
        let neg = self.eat_kw("NOT");
        if self.eat_kw("IS") {
            self.fixes.push("IS");
        }
        // VALUED, and the typos of it.
        for kw in ["VALUED", "VALUE"] {
            if self.eat_kw(kw) {
                if kw == "VALUE" {
                    self.fixes.push("typo");
                }
                if self.eat_kw("ERROR") {
                    if !neg {
                        return Err("VALUED ERROR".into());
                    }
                    self.error = true;
                }
                return Ok(Some(Post::Valued { neg }));
            }
        }
        if !neg && self.eat_kw("EMPTY") {
            self.fixes.push("IS EMPTY");
            return Ok(Some(Post::Valued { neg: true }));
        }
        if !is && !neg && self.is_kw(0, "DOES") && self.is_kw(1, "NOT") && (self.is_kw(2, "EXIST") || self.is_kw(2, "EXISTS")) {
            self.pos += 3;
            self.fixes.push("DOES NOT EXIST");
            return Ok(Some(Post::Valued { neg: true }));
        }
        if self.eat_kw("IN") {
            return Ok(Some(Post::In { neg, vals: self.list()? }));
        }
        if self.is_kw(0, "EQUALS") || self.is_kw(0, "EQUAL") || self.peek() == Some(&Tok::Sym("=")) {
            if self.eat_kw("EQUAL") {
                self.fixes.push("EQUAL");
                self.eat_kw("TO");
            } else if !self.eat_kw("EQUALS") {
                self.pos += 1;
                self.fixes.push("=");
            }
            return Ok(Some(Post::Eq { neg, rhs: self.operand()? }));
        }
        if self.peek() == Some(&Tok::Sym("!=")) {
            self.pos += 1;
            self.fixes.push("=");
            return Ok(Some(Post::Eq { neg: !neg, rhs: self.operand()? }));
        }
        // `IS "PP"`, `IS NOT "PP"`, `NOT "U"`.
        if (is || neg) && matches!(self.peek(), Some(Tok::Str(_))) {
            if !is {
                self.fixes.push("NOT before a value");
            }
            return Ok(Some(Post::Eq { neg, rhs: self.operand()? }));
        }
        if neg || is {
            return Err(format!("unexpected {:?} after IS/NOT", self.peek()));
        }
        // Counting and length.
        let func = if self.eat_kw("LST.COUNT") {
            Some(Func::Count)
        } else if self.eat_kw("COUNT") {
            self.fixes.push("COUNT");
            Some(Func::Count)
        } else if self.eat_kw("LENGTH") {
            Some(Func::Length)
        } else {
            None
        };
        if let Some(func) = func {
            let op = self.comparison()?.ok_or("COUNT or LENGTH without a comparison")?;
            let rhs = self.operand()?;
            return Ok(Some(Post::Cmp { op, func, rhs }));
        }
        Ok(None)
    }

    /// `EQUALS`, `NOT EQUALS`, `GREATER THAN [OR EQUALS]`, `LESS THAN [OR
    /// EQUALS]` and their symbols.
    fn comparison(&mut self) -> Result<Option<CmpOp>, String> {
        if let Some(Tok::Sym(s)) = self.peek().cloned() {
            self.pos += 1;
            self.fixes.push("=");
            return Ok(Some(match s {
                "=" => CmpOp::Eq,
                "!=" => CmpOp::Ne,
                ">" => CmpOp::Gt,
                ">=" => CmpOp::Ge,
                "<" => CmpOp::Lt,
                _ => CmpOp::Le,
            }));
        }
        let neg = self.eat_kw("NOT");
        if self.eat_kw("EQUALS") {
            return Ok(Some(if neg { CmpOp::Ne } else { CmpOp::Eq }));
        }
        if neg {
            return Err("NOT without EQUALS".into());
        }
        let greater = if self.eat_kw("GREATER") {
            true
        } else if self.eat_kw("LESS") {
            false
        } else {
            return Ok(None);
        };
        if !self.eat_kw("THAN") {
            return Err("GREATER/LESS without THAN".into());
        }
        let or_equal = if self.is_kw(0, "OR") && self.is_kw(1, "EQUALS") {
            self.pos += 2;
            true
        } else {
            false
        };
        Ok(Some(match (greater, or_equal) {
            (true, false) => CmpOp::Gt,
            (true, true) => CmpOp::Ge,
            (false, false) => CmpOp::Lt,
            (false, true) => CmpOp::Le,
        }))
    }

    fn list(&mut self) -> Result<Vec<String>, String> {
        if self.peek() != Some(&Tok::LParen) {
            return Err(format!("IN without a list: {:?}", self.peek()));
        }
        self.pos += 1;
        let mut vals = Vec::new();
        loop {
            match self.peek().cloned() {
                Some(Tok::Str(s)) => vals.push(s),
                Some(Tok::Num(n)) => {
                    self.fixes.push("unquoted value");
                    vals.push(n.to_string());
                }
                other => return Err(format!("IN list: unexpected {other:?}")),
            }
            self.pos += 1;
            match self.peek() {
                Some(Tok::Comma) => self.pos += 1,
                Some(Tok::RParen) => {
                    self.pos += 1;
                    break;
                }
                None => {
                    self.fixes.push("unclosed parenthesis");
                    break;
                }
                other => return Err(format!("IN list: unexpected {other:?}")),
            }
        }
        if vals.is_empty() {
            return Err("empty IN list".into());
        }
        Ok(vals)
    }

    fn operand(&mut self) -> Result<Operand, String> {
        match self.peek().cloned() {
            Some(Tok::Str(s)) => {
                self.pos += 1;
                Ok(Operand::Lit(s))
            }
            Some(Tok::Num(n)) => {
                self.pos += 1;
                Ok(Operand::Num(n))
            }
            Some(Tok::Word(w)) if !is_keyword(&w.to_ascii_uppercase()) => {
                let r = self.reference(&w).ok_or_else(|| format!("{w:?} is not a value"))?;
                self.pos += 1;
                Ok(Operand::Ref(r))
            }
            other => Err(format!("expected a value, found {other:?}")),
        }
    }

    /// Read a reference: `PID-11.9`, `XAD.7`, `ORC`. Side-effect free, for
    /// the lookahead in `starts_term`: the liberties a reading takes are
    /// collected once the whole condition has compiled
    /// ([`reference_fixes`]).
    fn reference(&self, word: &str) -> Option<SrcRef> {
        parse_reference(word, self.ctx).map(|(r, _)| r)
    }
}

/// Read one reference outside a condition (an assignment's operand).
pub fn reference(word: &str, ctx: &Ctx) -> Option<(SrcRef, Vec<&'static str>)> {
    parse_reference(word, ctx)
}

/// `PID-11.9` → (seg PID, f 11, c 9); the fixes the reading needed.
fn parse_reference(word: &str, ctx: &Ctx) -> Option<(SrcRef, Vec<&'static str>)> {
    let mut fixes = Vec::new();
    let (name, rest, sep) = match word.find(['-', '.']) {
        Some(i) => (&word[..i], &word[i + 1..], word.as_bytes()[i]),
        None => (word, "", 0),
    };
    if !(2..=3).contains(&name.len())
        || !name.chars().next()?.is_ascii_uppercase()
        || !name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return None;
    }
    let nums: Vec<u32> = if rest.is_empty() {
        Vec::new()
    } else {
        rest.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<_>>>()?
    };
    if nums.len() > 3 || nums.contains(&0) {
        return None;
    }
    let known_segment = ctx.segments.contains(name);
    if nums.is_empty() {
        // A bare name: a segment (present or not).
        return (known_segment && sep == 0).then(|| (SrcRef { seg: Some(name.into()), ..Default::default() }, fixes));
    }
    let is_datatype_here = ctx.datatype.as_deref() == Some(name);
    let is_segment_here = ctx.segment.as_deref() == Some(name);
    let is_row_type = ctx.datatype.is_none() && ctx.v2_type.as_deref() == Some(name) && !is_segment_here;
    if is_datatype_here {
        if sep == b'-' {
            fixes.push("dash for a component");
        }
        if nums.len() > 2 {
            return None;
        }
        return Some((SrcRef { dt: Some(name.into()), c: Some(nums[0]), s: nums.get(1).copied(), ..Default::default() }, fixes));
    }
    if is_row_type {
        // `IF CWE.3 IS "HL70276"` in a segment map: a component of the
        // row's own field.
        fixes.push("data type named for the row's field");
        if nums.len() > 2 {
            return None;
        }
        return Some((
            SrcRef {
                seg: ctx.segment.clone(),
                f: ctx.src,
                c: Some(nums[0]),
                s: nums.get(1).copied(),
                ..Default::default()
            },
            fixes,
        ));
    }
    if !known_segment {
        // A component of some other data type: meaningless here.
        return None;
    }
    if sep == b'.' {
        fixes.push("dot for a field");
    }
    Some((
        SrcRef {
            seg: Some(name.into()),
            f: Some(nums[0]),
            c: nums.get(1).copied(),
            s: nums.get(2).copied(),
            ..Default::default()
        },
        fixes,
    ))
}

fn is_keyword(up: &str) -> bool {
    matches!(
        up,
        "IF" | "AND"
            | "OR"
            | "NOT"
            | "IS"
            | "ARE"
            | "AREA"
            | "IN"
            | "EQUALS"
            | "EQUAL"
            | "TO"
            | "VALUED"
            | "VALUE"
            | "EMPTY"
            | "DOES"
            | "EXIST"
            | "EXISTS"
            | "ERROR"
            | "LST.COUNT"
            | "COUNT"
            | "LENGTH"
            | "GREATER"
            | "LESS"
            | "THAN"
    )
}

fn build(r: SrcRef, post: Post) -> Cond {
    let not = |c: Cond| Cond::Not(Box::new(c));
    match post {
        Post::Valued { neg } => {
            let c = Cond::Valued(Operand::Ref(r));
            if neg {
                not(c)
            } else {
                c
            }
        }
        Post::In { neg, vals } => {
            let c = Cond::In { of: Operand::Ref(r), vals };
            if neg {
                not(c)
            } else {
                c
            }
        }
        Post::Eq { neg, rhs } => {
            let c = Cond::Eq(Operand::Ref(r), rhs);
            if neg {
                not(c)
            } else {
                c
            }
        }
        Post::Cmp { op, func, rhs } => {
            let lhs = match func {
                Func::Count => Operand::Count(r),
                Func::Length => Operand::Len(r),
            };
            match op {
                CmpOp::Eq => Cond::Eq(lhs, rhs),
                CmpOp::Ne => not(Cond::Eq(lhs, rhs)),
                CmpOp::Gt => Cond::Gt(lhs, rhs),
                CmpOp::Ge => Cond::Ge(lhs, rhs),
                CmpOp::Lt => Cond::Lt(lhs, rhs),
                CmpOp::Le => Cond::Le(lhs, rhs),
            }
        }
    }
}

/// The fixes the references of a condition take, collected once it has
/// compiled.
fn reference_fixes(text: &str, ctx: &Ctx) -> Vec<&'static str> {
    let mut sink = Vec::new();
    let Ok(tokens) = lex(text, &mut sink) else { return Vec::new() };
    let mut out = Vec::new();
    for t in tokens {
        if let Tok::Word(w) = t {
            if is_keyword(&w.to_ascii_uppercase()) {
                continue;
            }
            if let Some((_, fixes)) = parse_reference(&w, ctx) {
                out.extend(fixes);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segs() -> Rc<BTreeSet<String>> {
        Rc::new(["MSH", "EVN", "PID", "PV1", "OBX", "OBR", "ORC", "PRT", "ROL", "NK1", "IAM", "RXA"].iter().map(|s| s.to_string()).collect())
    }

    fn seg_ctx(seg: &str, field: u32, v2_type: &str) -> Ctx {
        Ctx { segment: Some(seg.into()), src: Some(field), v2_type: Some(v2_type.into()), segments: segs(), ..Default::default() }
    }

    fn dt_ctx(dt: &str, component: u32) -> Ctx {
        Ctx { datatype: Some(dt.into()), src: Some(component), segments: segs(), ..Default::default() }
    }

    fn field(seg: &str, f: u32) -> SrcRef {
        SrcRef { seg: Some(seg.into()), f: Some(f), ..Default::default() }
    }

    fn comp(dt: &str, c: u32) -> SrcRef {
        SrcRef { dt: Some(dt.into()), c: Some(c), ..Default::default() }
    }

    fn r(x: SrcRef) -> Operand {
        Operand::Ref(x)
    }

    fn lit(s: &str) -> Operand {
        Operand::Lit(s.into())
    }

    fn not(c: Cond) -> Cond {
        Cond::Not(Box::new(c))
    }

    /// Real conditions from the guide's CSVs, with the tree each compiles
    /// to and the liberties it needs (none: the documented syntax).
    #[test]
    fn conditions_from_the_guide() {
        let pid = seg_ctx("PID", 12, "ID");
        let obx = seg_ctx("OBX", 5, "varies");
        let cases: Vec<(&str, Ctx, Cond, Vec<&str>)> = vec![
            (
                "IF OBX-2 IN (\"ST\", \"FT\", \"TX\")",
                obx.clone(),
                Cond::In { of: r(field("OBX", 2)), vals: vec!["ST".into(), "FT".into(), "TX".into()] },
                vec![],
            ),
            ("IF PID-25 NOT VALUED", pid.clone(), not(Cond::Valued(r(field("PID", 25)))), vec![]),
            (
                "IF PID-11 LST.COUNT GREATER THAN 1",
                pid.clone(),
                Cond::Gt(Operand::Count(field("PID", 11)), Operand::Num(1)),
                vec![],
            ),
            (
                "IF PID-7 LENGTH GREATER THAN 8",
                pid.clone(),
                Cond::Gt(Operand::Len(field("PID", 7)), Operand::Num(8)),
                vec![],
            ),
            (
                "IF (OBX-5 LST.count LESS THAN OR EQUALS 1 OR OBX-2 IS \"NA\") AND OBX-29 NOT IN (\"QST\", \"SCI\")",
                obx.clone(),
                Cond::And(vec![
                    Cond::Or(vec![
                        Cond::Le(Operand::Count(field("OBX", 5)), Operand::Num(1)),
                        Cond::Eq(r(field("OBX", 2)), lit("NA")),
                    ]),
                    not(Cond::In { of: r(field("OBX", 29)), vals: vec!["QST".into(), "SCI".into()] }),
                ]),
                vec!["IS", "keyword case"],
            ),
            // A subject shared by two references.
            (
                "IF PID-33 AND PID-34 VALUED",
                pid.clone(),
                Cond::And(vec![Cond::Valued(r(field("PID", 33))), Cond::Valued(r(field("PID", 34)))]),
                vec!["shared postfix"],
            ),
            // The implicit subject is the row's own source…
            ("IF NOT VALUED", dt_ctx("HD", 3), not(Cond::Valued(r(comp("HD", 3)))), vec!["implicit subject"]),
            // …or the subject before it.
            (
                "IF PID-11 LST.COUNT EQUALS 1 AND PID-11.9 IS VALUED NOT EQUAL PID-12",
                pid.clone(),
                Cond::And(vec![
                    Cond::Eq(Operand::Count(field("PID", 11)), Operand::Num(1)),
                    Cond::Valued(r(SrcRef { c: Some(9), ..field("PID", 11) })),
                    not(Cond::Eq(r(SrcRef { c: Some(9), ..field("PID", 11) }), r(field("PID", 12)))),
                ]),
                vec!["EQUAL", "IS", "implicit subject", "missing AND"],
            ),
            // HD-3 for HD.3; '=' for EQUALS.
            ("IF HD-3 = \"ISO\"", dt_ctx("HD", 2), Cond::Eq(r(comp("HD", 3)), lit("ISO")), vec!["=", "dash for a component"]),
            // A typo, and a segment's presence.
            ("IF PV1-20 VALUE", seg_ctx("PV1", 20, "CWE"), Cond::Valued(r(field("PV1", 20))), vec!["typo"]),
            (
                "IF ORC VALUED",
                Ctx { segment: Some("OBR".into()), segments: segs(), ..Default::default() },
                Cond::Valued(r(SrcRef { seg: Some("ORC".into()), ..Default::default() })),
                vec![],
            ),
            // A quote on the wrong side of the last value.
            (
                "IF PRT-2 IS IN (\"A\", \"S\", \"U\", X\")",
                seg_ctx("PRT", 2, "ID"),
                Cond::In { of: r(field("PRT", 2)), vals: vec!["A".into(), "S".into(), "U".into(), "X".into()] },
                vec!["IS", "unbalanced quote"],
            ),
            // A parenthesis never closed.
            (
                "IF (OBX-2 EQUALS \"SN\"  AND OBX-5.1  EQUALS \"<>\"",
                obx.clone(),
                Cond::And(vec![
                    Cond::Eq(r(field("OBX", 2)), lit("SN")),
                    Cond::Eq(r(SrcRef { c: Some(1), ..field("OBX", 5) }), lit("<>")),
                ]),
                vec!["unclosed parenthesis"],
            ),
            // The row's data type named in a segment map.
            (
                "IF CWE.3 IS \"HL70276\"",
                seg_ctx("OBX", 5, "CWE"),
                Cond::Eq(r(SrcRef { c: Some(3), ..field("OBX", 5) }), lit("HL70276")),
                vec!["IS", "data type named for the row's field"],
            ),
            (
                "IF OBX-33 COUNT>1",
                seg_ctx("OBX", 33, "EIP"),
                Cond::Gt(Operand::Count(field("OBX", 33)), Operand::Num(1)),
                vec!["=", "COUNT"],
            ),
            (
                "IF XCN.19 DOES NOT EXIST AND IF XCN.20 DOES NOT EXIST",
                dt_ctx("XCN", 1),
                Cond::And(vec![not(Cond::Valued(r(comp("XCN", 19)))), not(Cond::Valued(r(comp("XCN", 20))))]),
                vec!["DOES NOT EXIST", "repeated IF"],
            ),
            (
                "IF XCN.19 NOT VALUED XCN.20 NOT VALUED",
                dt_ctx("XCN", 1),
                Cond::And(vec![not(Cond::Valued(r(comp("XCN", 19)))), not(Cond::Valued(r(comp("XCN", 20))))]),
                vec!["missing AND"],
            ),
            (
                "IF IAM-15 VALUED AND NOT \"SEL\"",
                seg_ctx("IAM", 15, "CWE"),
                Cond::And(vec![Cond::Valued(r(field("IAM", 15))), not(Cond::Eq(r(field("IAM", 15)), lit("SEL")))]),
                vec!["NOT before a value", "implicit subject"],
            ),
            (
                "IF IN1-17 IS 'patient'",
                Ctx { segment: Some("IN1".into()), src: Some(16), segments: Rc::new(["IN1".to_string()].into()), ..Default::default() },
                Cond::Eq(r(field("IN1", 17)), lit("patient")),
                vec!["IS", "single quotes"],
            ),
        ];
        for (text, ctx, cond, fixes) in cases {
            let compiled = compile(text, &ctx).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(compiled.cond, cond, "{text}");
            assert_eq!(compiled.fixes, fixes, "{text}");
            assert!(!compiled.error, "{text}");
        }
    }

    #[test]
    fn not_valued_error_marks_the_row() {
        let c = compile("IF OBR-25 NOT VALUED ERROR", &seg_ctx("OBR", 25, "ID")).unwrap();
        assert!(c.error);
        assert_eq!(c.cond, not(Cond::Valued(r(field("OBR", 25)))));
        assert!(compile("IF OBR-25 VALUED ERROR", &seg_ctx("OBR", 25, "ID")).is_err());
    }

    /// What the guide writes that no reading can make computable.
    #[test]
    fn conditions_that_stay_not_computable() {
        let cx = dt_ctx("CX", 4);
        for (text, ctx) in [
            ("IF CX.4 IN http://hl7.org/implement/standards/fhir/identifier-registry.html", cx.clone()),
            ("c", cx.clone()),
            ("ic", cx.clone()),
            // PL3.NOT is no reference (an override corrects the two rows).
            ("IF PL.8 VALUED AND PL.1 NOT VALUED AND PL.2 NOT VALUED AND PL3.NOT VALUED", dt_ctx("PL", 10)),
            // PL's components in a map for NDL.
            ("IF PL.2 VALUED", dt_ctx("NDL", 1)),
            // A reference with no test.
            ("IF PID-33", seg_ctx("PID", 33, "DTM")),
            // An implicit subject where the row has none.
            ("IF NOT VALUED", Ctx { segment: Some("PID".into()), segments: segs(), ..Default::default() }),
        ] {
            assert!(compile(text, &ctx).is_err(), "{text} compiled");
        }
    }

    #[test]
    fn references_are_told_apart_by_what_the_map_is_for() {
        let ctx = seg_ctx("ORC", 1, "ID");
        // A field written with a dot in its own segment's map.
        let c = compile("IF ORC.1 IS \"NW\"", &ctx).unwrap();
        assert_eq!(c.cond, Cond::Eq(r(field("ORC", 1)), lit("NW")));
        assert!(c.fixes.contains(&"dot for a field"));
        // A component of the row's own field.
        let c = compile("IF XON.10 is valued", &seg_ctx("PRT", 8, "XON")).unwrap();
        assert_eq!(c.cond, Cond::Valued(r(SrcRef { c: Some(10), ..field("PRT", 8) })));
        // A data type that is neither the map's nor the row's.
        assert!(compile("IF XAD.7 IN (\"M\")", &seg_ctx("PRT", 8, "XON")).is_err());
    }
}
