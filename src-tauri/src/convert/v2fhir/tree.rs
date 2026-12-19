//! The resources being built: an ordered tree whose repeating elements know
//! which instance each map row addressed, written out as JSON in FHIR's
//! element order.
//!
//! `serde_json::Map` sorts its keys (the crate does not enable
//! `preserve_order`, and turning it on would change every other user), so
//! the converter keeps its own tree and serialises it itself: `resourceType`
//! first, then the elements in the order R4 defines, which the importer
//! ships per type (`fhir.order`). Numbers keep the digits they were sent
//! with.

use std::collections::HashMap;

use super::report::Position;

/// A primitive's value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum PValue {
    Str(String),
    /// A decimal or integer, as its digits.
    Num(String),
    Bool(bool),
}

impl PValue {
    pub fn as_text(&self) -> String {
        match self {
            PValue::Str(s) | PValue::Num(s) => s.clone(),
            PValue::Bool(b) => b.to_string(),
        }
    }
}

/// What a Reference points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    /// A resource of the conversion, by its index in the arena.
    Res(usize),
    /// The Bundle itself, which is no entry.
    Bundle,
}

/// An element: a resource, a complex value, a backbone element or a
/// primitive (with its extensions).
#[derive(Debug, Clone)]
pub(crate) struct Node {
    /// The FHIR type (`Identifier`, `code`) or, for a backbone element,
    /// its path (`Patient.contact`); for a resource, the resource type.
    pub ty: Box<str>,
    pub value: Option<PValue>,
    pub fields: Vec<Field>,
    /// For a Reference: the resource it points at.
    pub target: Option<Target>,
    /// Where in the message the value came from.
    pub src: Option<Position>,
    /// A resource root (written with its `resourceType`).
    pub resource: bool,
}

/// One element name of a node, with its instances.
#[derive(Debug, Clone)]
pub(crate) struct Field {
    /// The JSON name: `valueQuantity`.
    pub name: Box<str>,
    /// For a choice element, its name without the type: `value`.
    pub choice: Option<Box<str>>,
    /// Repeats in R4 (a JSON array).
    pub rep: bool,
    pub items: Vec<Item>,
    /// Item by key, for the keyed ones.
    keys: HashMap<Box<str>, usize>,
}

#[derive(Debug, Clone)]
pub(crate) struct Item {
    /// The instance key a map row addressed it by; None for an instance
    /// made for one value (an appended primitive, a fresh instance).
    pub key: Option<Box<str>>,
    pub node: Node,
}

/// Why a child could not be had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The element is a choice and another type of it is there already.
    ChoiceTaken(String),
    /// The element holds one value, given by an earlier repetition.
    Taken,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::ChoiceTaken(other) => write!(f, "the element already holds {other}"),
            Refused::Taken => f.write_str("the element holds one value, given by an earlier repetition"),
        }
    }
}

pub(crate) fn is_primitive(ty: &str) -> bool {
    ty.as_bytes().first().is_some_and(|b| b.is_ascii_lowercase())
}

impl Node {
    pub fn new(ty: &str) -> Node {
        Node { ty: ty.into(), value: None, fields: Vec::new(), target: None, src: None, resource: false }
    }

    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| &*f.name == name)
    }

    pub fn field_mut(&mut self, name: &str) -> Option<&mut Field> {
        self.fields.iter_mut().find(|f| &*f.name == name)
    }

    /// The child instance of element `name` addressed by `key` (None: a new
    /// instance, or the only one of an element that does not repeat),
    /// created when missing. Returns its field and item indexes.
    pub fn child(&mut self, name: &str, choice: Option<&str>, rep: bool, ty: &str, key: Option<&str>) -> Result<(usize, usize), Refused> {
        if let Some(base) = choice {
            if let Some(other) = self.fields.iter().find(|f| f.choice.as_deref() == Some(base) && &*f.name != name && !f.items.is_empty()) {
                return Err(Refused::ChoiceTaken(other.name.to_string()));
            }
        }
        let fi = match self.fields.iter().position(|f| &*f.name == name) {
            Some(i) => i,
            None => {
                self.fields.push(Field { name: name.into(), choice: choice.map(Into::into), rep, items: Vec::new(), keys: HashMap::new() });
                self.fields.len() - 1
            }
        };
        let field = &mut self.fields[fi];
        if !rep {
            if field.items.is_empty() {
                field.items.push(Item { key: None, node: Node::new(ty) });
            }
            return Ok((fi, 0));
        }
        if let Some(k) = key {
            if let Some(&ii) = field.keys.get(k) {
                return Ok((fi, ii));
            }
            field.items.push(Item { key: Some(k.into()), node: Node::new(ty) });
            let ii = field.items.len() - 1;
            field.keys.insert(k.into(), ii);
            return Ok((fi, ii));
        }
        field.items.push(Item { key: None, node: Node::new(ty) });
        Ok((fi, field.items.len() - 1))
    }

    /// The item of `name` with `key`, if there is one.
    pub fn keyed(&self, name: &str, key: &str) -> Option<&Node> {
        let f = self.field(name)?;
        f.keys.get(key).map(|&i| &f.items[i].node)
    }

    /// Whether the node holds anything: a value, a link, or a child.
    pub fn has_content(&self) -> bool {
        self.value.is_some() || self.target.is_some() || self.fields.iter().any(|f| f.items.iter().any(|i| i.node.has_content()))
    }

    /// Remove the items `keep` refuses, keeping the key index right.
    pub fn retain_items(field: &mut Field, mut keep: impl FnMut(&mut Node) -> bool) {
        field.items.retain_mut(|i| keep(&mut i.node));
        field.keys.clear();
        for (n, item) in field.items.iter().enumerate() {
            if let Some(k) = &item.key {
                field.keys.insert(k.clone(), n);
            }
        }
    }

    /// Every node below this one (itself included), depth first.
    pub fn walk(&self, f: &mut dyn FnMut(&Node)) {
        f(self);
        for field in &self.fields {
            for item in &field.items {
                item.node.walk(f);
            }
        }
    }

    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Node)) {
        f(self);
        for field in &mut self.fields {
            for item in &mut field.items {
                item.node.walk_mut(f);
            }
        }
    }
}

/// What writing JSON needs to know from outside the tree.
pub(crate) trait JsonContext {
    /// The element order of a type or backbone element.
    fn order(&self, ty: &str) -> Option<&[String]>;
    /// Where element `name` (`value[x]` for a choice) comes in the order of
    /// `ty`. The default searches [`order`](Self::order); a context
    /// writing many resources indexes it.
    fn position(&self, ty: &str, name: &str) -> Option<usize> {
        self.order(ty).and_then(|o| o.iter().position(|n| n == name))
    }
    /// The `reference` text for a target; None leaves the link out.
    fn reference(&self, target: Target) -> Option<String>;
}

/// Serialise `node` as pretty-printed JSON (two spaces, as
/// `serde_json::to_string_pretty`).
pub(crate) fn to_json(node: &Node, cx: &dyn JsonContext) -> String {
    let mut out = String::with_capacity(4096);
    write_object(&mut out, node, cx, 0);
    out
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

/// A JSON string, escaped as `serde_json` escapes it (quote, backslash
/// and control characters), without an allocation per string.
fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_value(out: &mut String, v: &PValue) {
    match v {
        PValue::Str(s) => write_str(out, s),
        PValue::Num(n) => out.push_str(n),
        PValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
    }
}

/// One member of an object being written.
enum Member<'a> {
    Field(&'a Field),
    Reference(String),
    ResourceType(&'a str),
}

fn sort_key(cx: &dyn JsonContext, ty: &str, name: &str, choice: Option<&str>, insertion: usize) -> (usize, usize) {
    let pos = match choice {
        Some(c) => cx.position(ty, &format!("{c}[x]")),
        None => cx.position(ty, name),
    };
    (pos.unwrap_or(10_000 + insertion), insertion)
}

fn write_object(out: &mut String, node: &Node, cx: &dyn JsonContext, depth: usize) {
    let mut members: Vec<((usize, usize), Member)> = Vec::new();
    if node.resource {
        members.push(((0, 0), Member::ResourceType(&node.ty)));
    }
    for (i, f) in node.fields.iter().enumerate() {
        if f.items.iter().any(|i| i.node.has_content()) {
            members.push((sort_key(cx, &node.ty, &f.name, f.choice.as_deref(), i + 1), Member::Field(f)));
        }
    }
    if let Some(r) = node.target.and_then(|t| cx.reference(t)) {
        if node.field("reference").is_none() {
            members.push((sort_key(cx, "Reference", "reference", None, 0), Member::Reference(r)));
        }
    }
    if node.resource {
        // resourceType before everything.
        for m in members.iter_mut().skip(1) {
            m.0 .0 += 1;
        }
    }
    members.sort_by_key(|m| m.0);
    if members.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push_str("{\n");
    let mut first = true;
    for (_, m) in &members {
        let mut sep = |out: &mut String| {
            if !first {
                out.push_str(",\n");
            }
            first = false;
            indent(out, depth + 1);
        };
        match m {
            Member::ResourceType(t) => {
                sep(out);
                out.push_str("\"resourceType\": ");
                write_str(out, t);
            }
            Member::Reference(r) => {
                sep(out);
                out.push_str("\"reference\": ");
                write_str(out, r);
            }
            Member::Field(f) => {
                let live: Vec<&Node> = f.items.iter().map(|i| &i.node).filter(|n| n.has_content()).collect();
                let primitive = is_primitive(&live[0].ty) && !live[0].resource;
                if primitive {
                    let has_values = live.iter().any(|n| n.value.is_some());
                    let has_ext = live.iter().any(|n| !n.fields.is_empty() && n.fields.iter().any(|f| f.items.iter().any(|i| i.node.has_content())));
                    if has_values {
                        sep(out);
                        write_str(out, &f.name);
                        out.push_str(": ");
                        if f.rep {
                            out.push_str("[\n");
                            for (k, n) in live.iter().enumerate() {
                                indent(out, depth + 2);
                                match &n.value {
                                    Some(v) => write_value(out, v),
                                    None => out.push_str("null"),
                                }
                                out.push_str(if k + 1 < live.len() { ",\n" } else { "\n" });
                            }
                            indent(out, depth + 1);
                            out.push(']');
                        } else if let Some(v) = &live[0].value {
                            write_value(out, v);
                        }
                    }
                    if has_ext {
                        sep(out);
                        write_str(out, &format!("_{}", f.name));
                        out.push_str(": ");
                        // The primitive's id and extensions, without its value.
                        let shell = |n: &Node| Node { value: None, ..n.clone() };
                        if f.rep {
                            out.push_str("[\n");
                            for (k, n) in live.iter().enumerate() {
                                indent(out, depth + 2);
                                if n.fields.iter().any(|f| f.items.iter().any(|i| i.node.has_content())) {
                                    write_object(out, &shell(n), cx, depth + 2);
                                } else {
                                    out.push_str("null");
                                }
                                out.push_str(if k + 1 < live.len() { ",\n" } else { "\n" });
                            }
                            indent(out, depth + 1);
                            out.push(']');
                        } else {
                            write_object(out, &shell(live[0]), cx, depth + 1);
                        }
                    }
                } else {
                    sep(out);
                    write_str(out, &f.name);
                    out.push_str(": ");
                    if f.rep {
                        out.push_str("[\n");
                        for (k, n) in live.iter().enumerate() {
                            indent(out, depth + 2);
                            write_object(out, n, cx, depth + 2);
                            out.push_str(if k + 1 < live.len() { ",\n" } else { "\n" });
                        }
                        indent(out, depth + 1);
                        out.push(']');
                    } else {
                        write_object(out, live[0], cx, depth + 1);
                    }
                }
            }
        }
    }
    out.push('\n');
    indent(out, depth);
    out.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cx;
    impl JsonContext for Cx {
        fn order(&self, ty: &str) -> Option<&[String]> {
            static PATIENT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
            match ty {
                "Patient" => Some(PATIENT.get_or_init(|| ["id", "extension", "identifier", "active", "name", "birthDate", "deceased[x]"].map(String::from).to_vec())),
                _ => None,
            }
        }
        fn reference(&self, t: Target) -> Option<String> {
            match t {
                Target::Res(i) => Some(format!("urn:uuid:{i}")),
                Target::Bundle => None,
            }
        }
    }

    #[test]
    fn strings_are_escaped_as_serde_json_does() {
        for s in ["plain", "quote \" and \\ back", "lines\n\r\ttab", "ctl \u{1}\u{8}\u{c}\u{1f}", "unicode è → 😀", "/slash"] {
            let mut out = String::new();
            write_str(&mut out, s);
            assert_eq!(out, serde_json::to_string(s).unwrap(), "{s:?}");
        }
    }

    #[test]
    fn keyed_instances_are_found_again_and_fresh_ones_appended() {
        let mut p = Node::new("Patient");
        let (f, a) = p.child("identifier", None, true, "Identifier", Some("1/2")).unwrap();
        let (_, b) = p.child("identifier", None, true, "Identifier", Some("1/2")).unwrap();
        let (_, c) = p.child("identifier", None, true, "Identifier", None).unwrap();
        assert_eq!((a, b, c), (0, 0, 1));
        assert!(p.keyed("identifier", "1/2").is_some());
        // A choice holds one type.
        p.child("deceasedBoolean", Some("deceased"), false, "boolean", None).unwrap();
        p.fields.last_mut().unwrap().items[0].node.value = Some(PValue::Bool(true));
        assert_eq!(p.child("deceasedDateTime", Some("deceased"), false, "dateTime", None), Err(Refused::ChoiceTaken("deceasedBoolean".into())));
        Node::retain_items(&mut p.fields[f], |n| n.has_content());
        assert!(p.field("identifier").unwrap().items.is_empty());
    }

    #[test]
    fn json_follows_the_element_order_and_puts_extensions_beside_primitives() {
        let mut p = Node::new("Patient");
        p.resource = true;
        let (fi, ii) = p.child("birthDate", None, false, "date", None).unwrap();
        let bd = &mut p.fields[fi].items[ii].node;
        bd.value = Some(PValue::Str("1974-03-22".into()));
        let (ef, ei) = bd.child("extension", None, true, "Extension", Some("x")).unwrap();
        let ext = &mut bd.fields[ef].items[ei].node;
        let (uf, ui) = ext.child("url", None, false, "uri", None).unwrap();
        ext.fields[uf].items[ui].node.value = Some(PValue::Str("http://e".into()));
        let (nf, ni) = p.child("name", None, true, "HumanName", None).unwrap();
        let name = &mut p.fields[nf].items[ni].node;
        for g in ["Laura", "Maria"] {
            let (gf, gi) = name.child("given", None, true, "string", None).unwrap();
            name.fields[gf].items[gi].node.value = Some(PValue::Str(g.into()));
        }
        let (af, ai) = p.child("active", None, false, "boolean", None).unwrap();
        p.fields[af].items[ai].node.value = Some(PValue::Bool(true));
        let (gf, gi) = p.child("generalPractitioner", None, true, "Reference", None).unwrap();
        p.fields[gf].items[gi].node.target = Some(Target::Res(7));
        let (qf, qi) = p.child("multipleBirthInteger", Some("multipleBirth"), false, "integer", None).unwrap();
        p.fields[qf].items[qi].node.value = Some(PValue::Num("2".into()));
        let json = to_json(&p, &Cx);
        let expected = r#"{
  "resourceType": "Patient",
  "active": true,
  "name": [
    {
      "given": [
        "Laura",
        "Maria"
      ]
    }
  ],
  "birthDate": "1974-03-22",
  "_birthDate": {
    "extension": [
      {
        "url": "http://e"
      }
    ]
  },
  "generalPractitioner": [
    {
      "reference": "urn:uuid:7"
    }
  ],
  "multipleBirthInteger": 2
}"#;
        assert_eq!(json, expected);
        let back: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(back["multipleBirthInteger"], 2);
    }
}
