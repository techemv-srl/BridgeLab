use serde::Serialize;
use tauri::State;

use crate::licensing::feature_gate;
use crate::message_store::MessageStore;
use crate::parser::fhir;
use crate::parser::hl7::lexer::Hl7Lexer;
use crate::parser::hl7::message::{Hl7Message, TreeNode, TreeNodeType};
use crate::parser::hl7::message_list::{starts_with_header, MessageList};
use crate::parser::hl7::schema;
use crate::parser::truncation;
use crate::utils::error::BridgeLabError;

use crate::parser::hl7::value_tables::coded;

#[derive(Debug, Serialize)]
pub struct ParseResult {
    pub message_id: String,
    pub message_type: String,
    pub format: String,
    pub version: String,
    pub truncated_text: String,
    pub tree_roots: Vec<TreeNode>,
    pub truncation_count: u32,
    pub file_size_bytes: u64,
    pub segment_count: usize,
    /// Set when the message came from a file that was not UTF-8: the
    /// charset it was decoded with, which Save / Save As write it back in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_charset: Option<String>,
    /// Set by open_file only: the whole decoded file. The frontend keeps it
    /// as the tab's content (the editor folds long fields visually), so
    /// what is saved is never the truncated view.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_text: Option<String>,
    /// Set by open_file only, when the file is not a message BridgeLab can
    /// parse: why not. The file still opens, as text the user can fix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_error: Option<String>,
    /// With `parse_error`: what kind of problem it is (`missing_m`,
    /// `invalid_json`, …; see `fileio::unparsed_kind`), so the frontend can
    /// explain it in the user's language and suggest a fix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_error_kind: Option<String>,
    /// Set by open_file only, when the file could not be decoded the way
    /// its MSH-18 says (a charset BridgeLab cannot decode, or UTF-8
    /// declared for bytes that are not): the frontend warns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charset_warning: Option<crate::parser::hl7::charset::CharsetWarning>,
    /// Set when the text holds two messages or more: the list of them,
    /// kept in the store (see commands::message_list).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<super::message_list::ListInfo>,
    /// Set when the text is read one message at a time (the list's mode is
    /// `current`): which message the rest of the result describes, and
    /// where it is in the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<Focus>,
}

/// The message of a text of several that a result describes, when the text
/// is read one message at a time, and where it is in the editor: the
/// frontend maps the parser's segments to the editor's lines with it,
/// without splitting tens of MB of text into lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Focus {
    /// The message, from 0, in file order.
    pub index: usize,
    /// 0-based lines of its MSH and of its last segment.
    pub line: u32,
    pub last_line: u32,
    /// Column of the `M` of its MSH on that line, in UTF-16 units: past a
    /// log prefix or an MLLP start byte.
    pub col: u32,
    /// The line of each segment, counted from `line`: blank lines are no
    /// segment, so segment N is not always line N.
    pub segment_lines: Vec<u32>,
}

/// Above this size, a text of several messages is read one message at a
/// time: parsed as a whole it takes the app to GB of memory. The same
/// threshold as the question before opening a large file, so that there is
/// one in the product.
const CURRENT_MODE_ABOVE: u64 = super::fileio::OPEN_CONFIRM_BYTES;

/// How the rest of the app reads a text of several messages: one message at
/// a time when it is too large to parse as a whole, or when it does not
/// start with a header (an engine log that starts with a line of its own,
/// which the parser refuses as a whole); otherwise as one message, as a
/// text without a list.
pub(crate) fn mode_for(text: &[u8]) -> super::message_list::ListMode {
    use super::message_list::ListMode;
    if text.len() as u64 > CURRENT_MODE_ABOVE || !starts_with_header(text) {
        ListMode::Current
    } else {
        ListMode::Whole
    }
}

#[derive(Debug, Serialize)]
pub struct FieldContent {
    pub full_text: String,
    pub byte_length: u64,
}

/// HL7 v2 text parsed, before it goes into the store: the message (none
/// when the current message of a text read one at a time cannot be
/// parsed), and the list of its messages when the text holds several, with
/// how the text is read.
pub(crate) struct ParsedHl7 {
    result: ParseResult,
    message: Option<Hl7Message>,
    list: Option<(MessageList, super::message_list::ListMode)>,
}

impl ParsedHl7 {
    /// Puts the message, and its list, in the store.
    pub(crate) fn store(self, store: &MessageStore) -> ParseResult {
        let mut result = self.result;
        if let Some(message) = self.message {
            store.insert(result.message_id.clone(), message);
        }
        result.list = self.list.map(|(l, mode)| super::message_list::store_list(store, l, mode));
        result
    }
}

/// The result for a parsed HL7 v2 message, without list or focus.
fn hl7_result(msg: &Hl7Message, file_size: u64) -> ParseResult {
    let truncation_count = msg
        .segments
        .iter()
        .flat_map(|s| &s.fields)
        .filter(|f| f.is_truncated)
        .count() as u32;
    ParseResult {
        message_id: uuid::Uuid::new_v4().to_string(),
        message_type: msg.message_type.clone(),
        format: "HL7v2".to_string(),
        version: msg.version.clone(),
        truncated_text: truncation::build_truncated_text(msg, 50),
        tree_roots: build_segment_tree_nodes(msg),
        truncation_count,
        file_size_bytes: file_size,
        segment_count: msg.segments.len(),
        source_charset: None,
        full_text: None,
        parse_error: None,
        parse_error_kind: None,
        charset_warning: None,
        list: None,
        focus: None,
    }
}

/// Parses HL7 v2 text and lists the messages in it when there are several.
/// `decoded_as` is the charset a file was decoded with, when known (see
/// `build_decoded`). The work of parse_message without the store, for a
/// blocking-task thread.
///
/// A text the list reads one message at a time (see [`mode_for`]) is not
/// parsed as a whole: only the message at `focus_line` (0-based, the
/// editor's caret; the first message without one) is, which takes a few
/// ms whatever the size of the text. Anything else is parsed as one
/// message, each MSH after the first a segment of it, as without a list.
pub(crate) fn parse_hl7(data: Vec<u8>, decoded_as: Option<&str>, focus_line: Option<u32>) -> Result<ParsedHl7, BridgeLabError> {
    use super::message_list::ListMode;
    // A UTF-8 BOM (and blank lines before MSH) are skipped by the lexer,
    // without copying a message that may be megabytes long.
    let file_size = data.len() as u64;
    // From the text in hand: the list adds no transfer of its own.
    match super::message_list::list_for(&data, decoded_as) {
        Some(list) if mode_for(&data) == ListMode::Current => {
            // The list keeps its own copy of the text.
            drop(data);
            let index = focus_line.and_then(|line| list.message_for_line(line)).unwrap_or(0);
            let (result, message) = parse_current(&list, index);
            Ok(ParsedHl7 { result, message, list: Some((list, ListMode::Current)) })
        }
        list => {
            let lexer = Hl7Lexer::new().with_truncation_threshold(100);
            let msg = lexer
                .parse(data)
                .map_err(|e| BridgeLabError::ParseError(e))?;
            Ok(ParsedHl7 {
                result: hl7_result(&msg, file_size),
                message: Some(msg),
                list: list.map(|l| (l, ListMode::Whole)),
            })
        }
    }
}

/// Message `index` of `list` parsed alone, as the current message of a text
/// read one message at a time: the result describes it, with where it is
/// in the text (`focus`); its file size is the list's text. When the
/// message cannot be parsed (a header whose delimiters the parser refuses)
/// the result says why, without a message, as open_file does for a file.
pub(crate) fn parse_current(list: &MessageList, index: usize) -> (ParseResult, Option<Hl7Message>) {
    let entry = &list.entries()[index];
    let focus = Focus {
        index,
        line: entry.line,
        last_line: entry.last_line,
        col: entry.col,
        segment_lines: list.segment_lines(index),
    };
    let bytes = list.message_bytes(index);
    let file_size = list.text().len() as u64;
    let lexer = Hl7Lexer::new().with_truncation_threshold(100);
    match lexer.parse(bytes.to_vec()) {
        Ok(msg) => {
            let mut result = hl7_result(&msg, file_size);
            result.focus = Some(focus);
            (result, Some(msg))
        }
        Err(reason) => {
            let text = String::from_utf8_lossy(bytes);
            let kind = super::fileio::unparsed_kind(&text, false, &reason);
            let mut result = super::fileio::unparsed(&text, reason, kind);
            result.file_size_bytes = file_size;
            result.focus = Some(focus);
            (result, None)
        }
    }
}

/// Parse an HL7 message from raw text content. A text of several messages
/// is still parsed as one (each MSH after the first is a segment of it),
/// and comes with the list of its messages.
///
/// On a blocking-task thread: a command that is not async runs on the
/// main thread, and a large paste held the window for as long as it took
/// to parse. Responses can therefore arrive out of order; the frontend
/// keeps only the one for the text the tab still holds.
///
/// `focus_line` is the editor's caret (0-based line): for a text read one
/// message at a time (see [`mode_for`]) the result describes the message
/// there, and the list comes in the same answer as the message.
#[tauri::command]
pub async fn parse_message(
    content: String,
    _source: Option<String>,
    charset: Option<String>,
    focus_line: Option<u32>,
    store: State<'_, MessageStore>,
    tel: State<'_, crate::licensing::telemetry::UsageCounters>,
) -> Result<ParseResult, BridgeLabError> {
    tel.bump_mem("messages_parsed");
    let parsed = tauri::async_runtime::spawn_blocking(move || parse_hl7(content.into_bytes(), charset.as_deref(), focus_line))
        .await
        .map_err(|e| BridgeLabError::ParseError(format!("Parse failed: {}", e)))??;
    Ok(parsed.store(&store))
}

/// How many times each segment type occurs in a parsed HL7 v2 message, for
/// the segment grid's picker. Every edition.
#[tauri::command]
pub fn get_segment_counts(
    message_id: String,
    store: State<'_, MessageStore>,
) -> Result<Vec<crate::parser::hl7::grid::SegmentCount>, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id.clone()))?;
    Ok(crate::parser::hl7::grid::segment_counts(&msg))
}

/// Every occurrence of `segment_type` as a table. Every edition.
#[tauri::command]
pub fn get_segment_grid(
    message_id: String,
    segment_type: String,
    store: State<'_, MessageStore>,
) -> Result<crate::parser::hl7::grid::SegmentGrid, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id.clone()))?;
    Ok(crate::parser::hl7::grid::segment_grid(&msg, &segment_type))
}

/// The message read field by field, with code meanings, for the
/// interpretation panel. Every edition.
#[tauri::command]
pub fn interpret_message(
    message_id: String,
    store: State<'_, MessageStore>,
) -> Result<crate::parser::hl7::interpret::Reading, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id.clone()))?;
    Ok(crate::parser::hl7::interpret::interpret(&msg))
}

/// Get child tree nodes for a given parent node.
#[tauri::command]
pub fn get_tree_children(
    message_id: String,
    node_id: String,
    store: State<'_, MessageStore>,
) -> Result<Vec<TreeNode>, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id.clone()))?;
    tree_children(&msg, &node_id)
}

/// Children of tree node `node_id` ("seg{N}" → its fields, "seg{N}.f{P}" →
/// its repetitions when it repeats, else its components, "seg{N}.f{P}.r{R}"
/// → that repetition's components), described against the catalogue
/// MSH-12 selects.
fn tree_children(
    msg: &crate::parser::hl7::message::Hl7Message,
    node_id: &str,
) -> Result<Vec<TreeNode>, BridgeLabError> {
    let parts: Vec<&str> = node_id.split('.').collect();

    // "segN.fM.cK" or "segN.fM.rR.cK" -> subcomponents of component K (of
    // repetition R). Components advertise children when they have
    // subcomponents; without this route expanding one showed nothing.
    if matches!(parts.len(), 3 | 4) {
        if let Some(comp) = parts.last().and_then(|p| p.strip_prefix('c')).and_then(|c| c.parse::<usize>().ok()) {
            let seg_idx: usize = parts[0]
                .trim_start_matches("seg")
                .parse()
                .map_err(|_| BridgeLabError::ParseError("Invalid segment index".to_string()))?;
            let field_pos: usize = parts[1]
                .trim_start_matches('f')
                .parse()
                .map_err(|_| BridgeLabError::ParseError("Invalid field position".to_string()))?;
            let rep = if parts.len() == 4 {
                parts[2]
                    .strip_prefix('r')
                    .and_then(|r| r.parse::<usize>().ok())
                    .filter(|&r| r >= 1)
                    .ok_or_else(|| BridgeLabError::ParseError("Invalid repetition".to_string()))?
                    - 1
            } else {
                0
            };
            let depth = parts.len() as u32 + 1;
            return Ok(subcomponent_nodes(msg, seg_idx, field_pos, rep, comp.saturating_sub(1), node_id, depth));
        }
    }

    match parts.len() {
        // "seg.N" -> return fields of segment N
        1 if parts[0].starts_with("seg") => {
            let seg_idx: usize = parts[0]
                .trim_start_matches("seg")
                .parse()
                .map_err(|_| BridgeLabError::ParseError("Invalid segment index".to_string()))?;
            let segment = msg
                .segments
                .get(seg_idx)
                .ok_or_else(|| BridgeLabError::ParseError("Segment not found".to_string()))?;

            let schema = schema::for_declared(&msg.version);
            let nodes: Vec<TreeNode> = segment
                .fields
                .iter()
                .map(|field| {
                    let value = field.span.as_str(&msg.raw);
                    let preview = if field.is_truncated {
                        let preview: String = value.chars().take(50).collect();
                        format!("{}{{...}}", preview)
                    } else {
                        value.to_string()
                    };
                    let (code, code_desc) = coded(
                        schema.table_for_field(&segment.segment_type, field.position),
                        value,
                        &msg.delimiters,
                    );

                    // A repeating field opens onto its repetitions, each
                    // with its components; a single one onto its components.
                    let reps = field.repetitions.len();
                    let child_count = if reps > 1 {
                        reps
                    } else {
                        field.repetitions.first().map(|r| r.components.len()).filter(|&n| n > 1).unwrap_or(0)
                    };

                    TreeNode {
                        id: format!("seg{}.f{}", seg_idx, field.position),
                        label: format!(
                            "{}-{}",
                            segment.segment_type, field.position
                        ),
                        value_preview: preview,
                        node_type: TreeNodeType::Field,
                        depth: 2,
                        has_children: child_count > 0,
                        is_truncated: field.is_truncated,
                        child_count,
                        code,
                        code_desc,
                    }
                })
                .collect();

            Ok(nodes)
        }
        // "seg.N.fM" -> return components of field M in segment N
        1 if parts[0].contains(".f") => {
            // This shouldn't match the split pattern, handle in len 2
            Err(BridgeLabError::ParseError("Invalid node ID format".to_string()))
        }
        2 => {
            let seg_idx: usize = parts[0]
                .trim_start_matches("seg")
                .parse()
                .map_err(|_| BridgeLabError::ParseError("Invalid segment index".to_string()))?;
            let field_pos: usize = parts[1]
                .trim_start_matches('f')
                .parse()
                .map_err(|_| BridgeLabError::ParseError("Invalid field position".to_string()))?;

            let segment = msg
                .segments
                .get(seg_idx)
                .ok_or_else(|| BridgeLabError::ParseError("Segment not found".to_string()))?;
            let field = segment
                .fields
                .iter()
                .find(|f| f.position == field_pos)
                .ok_or_else(|| BridgeLabError::ParseError("Field not found".to_string()))?;

            let schema = schema::for_declared(&msg.version);
            if field.repetitions.len() > 1 {
                let nodes = field
                    .repetitions
                    .iter()
                    .enumerate()
                    .map(|(r, rep)| {
                        let value = rep.span.as_str(&msg.raw);
                        let (code, code_desc) = coded(
                            schema.table_for_field(&segment.segment_type, field_pos),
                            value,
                            &msg.delimiters,
                        );
                        let comps = rep.components.len();
                        // A long repetition is cut for the row and says so,
                        // like a truncated field: the full value is the
                        // field's (Field Inspector / Show full value).
                        let cut = value.chars().count() > 200;
                        let value_preview = if cut {
                            format!("{}{{...}}", value.chars().take(200).collect::<String>())
                        } else {
                            value.to_string()
                        };
                        TreeNode {
                            id: format!("seg{}.f{}.r{}", seg_idx, field_pos, r + 1),
                            label: format!("{}-{}({})", segment.segment_type, field_pos, r + 1),
                            value_preview,
                            node_type: TreeNodeType::Repetition,
                            depth: 3,
                            has_children: comps > 1,
                            is_truncated: cut,
                            child_count: if comps > 1 { comps } else { 0 },
                            code,
                            code_desc,
                        }
                    })
                    .collect();
                return Ok(nodes);
            }
            Ok(component_nodes(msg, seg_idx, field_pos, 0, &format!("seg{}.f{}", seg_idx, field_pos), 3))
        }
        // "seg.N.fM.rR" -> components of repetition R (1-based)
        3 => {
            let seg_idx: usize = parts[0]
                .trim_start_matches("seg")
                .parse()
                .map_err(|_| BridgeLabError::ParseError("Invalid segment index".to_string()))?;
            let field_pos: usize = parts[1]
                .trim_start_matches('f')
                .parse()
                .map_err(|_| BridgeLabError::ParseError("Invalid field position".to_string()))?;
            let rep: usize = parts[2]
                .strip_prefix('r')
                .and_then(|r| r.parse().ok())
                .filter(|&r: &usize| r >= 1)
                .ok_or_else(|| BridgeLabError::ParseError("Invalid repetition".to_string()))?;
            Ok(component_nodes(msg, seg_idx, field_pos, rep - 1, node_id, 4))
        }
        _ => Ok(Vec::new()),
    }
}

/// The components of repetition `rep` (0-based) of a field, as tree nodes
/// under `parent_id`. Empty when the field or repetition does not exist.
fn component_nodes(
    msg: &crate::parser::hl7::message::Hl7Message,
    seg_idx: usize,
    field_pos: usize,
    rep: usize,
    parent_id: &str,
    depth: u32,
) -> Vec<TreeNode> {
    let Some(segment) = msg.segments.get(seg_idx) else { return Vec::new() };
    let Some(field) = segment.fields.iter().find(|f| f.position == field_pos) else { return Vec::new() };
    let Some(repetition) = field.repetitions.get(rep) else { return Vec::new() };
    let schema = schema::for_declared(&msg.version);
    // Repetitions after the first are labelled with their number, like
    // their parent row: PID-3(2).1.
    let base = if field.repetitions.len() > 1 {
        format!("{}-{}({})", segment.segment_type, field_pos, rep + 1)
    } else {
        format!("{}-{}", segment.segment_type, field_pos)
    };
    repetition
        .components
        .iter()
        .enumerate()
        .map(|(i, comp)| {
            let value = comp.span.as_str(&msg.raw).to_string();
            let has_subs = !comp.subcomponents.is_empty();
            let (code, code_desc) = coded(
                schema.table_for_component(&segment.segment_type, field_pos, i + 1),
                &value,
                &msg.delimiters,
            );
            TreeNode {
                id: format!("{}.c{}", parent_id, i + 1),
                label: format!("{}.{}", base, i + 1),
                value_preview: value,
                node_type: TreeNodeType::Component,
                depth,
                has_children: has_subs,
                is_truncated: false,
                child_count: comp.subcomponents.len(),
                code,
                code_desc,
            }
        })
        .collect()
}

/// The subcomponents of component `comp` (0-based) of repetition `rep`
/// (0-based), as tree nodes under `parent_id`.
fn subcomponent_nodes(
    msg: &crate::parser::hl7::message::Hl7Message,
    seg_idx: usize,
    field_pos: usize,
    rep: usize,
    comp: usize,
    parent_id: &str,
    depth: u32,
) -> Vec<TreeNode> {
    let Some(segment) = msg.segments.get(seg_idx) else { return Vec::new() };
    let Some(field) = segment.fields.iter().find(|f| f.position == field_pos) else { return Vec::new() };
    let Some(repetition) = field.repetitions.get(rep) else { return Vec::new() };
    let Some(component) = repetition.components.get(comp) else { return Vec::new() };
    let base = if field.repetitions.len() > 1 {
        format!("{}-{}({}).{}", segment.segment_type, field_pos, rep + 1, comp + 1)
    } else {
        format!("{}-{}.{}", segment.segment_type, field_pos, comp + 1)
    };
    component
        .subcomponents
        .iter()
        .enumerate()
        .map(|(i, sub)| TreeNode {
            id: format!("{}.s{}", parent_id, i + 1),
            label: format!("{}.{}", base, i + 1),
            value_preview: sub.span.as_str(&msg.raw).to_string(),
            node_type: TreeNodeType::Subcomponent,
            depth,
            has_children: false,
            is_truncated: false,
            child_count: 0,
            code: None,
            code_desc: None,
        })
        .collect()
}

/// A single match returned by `search_message`. `node_id` follows the same
/// scheme as the tree ("seg{N}" / "seg{N}.f{P}") so the frontend can reuse
/// the existing expand-and-scroll navigation.
#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub node_id: String,
    pub segment_idx: usize,
    pub field_position: Option<usize>,
    pub label: String,
    pub snippet: String,
    /// "segment" | "name" | "value" — what part of the node matched.
    pub match_kind: String,
}

/// Maximum hits returned; beyond this the query is too broad to be useful
/// and the UI would choke rendering thousands of rows.
const MAX_SEARCH_HITS: usize = 200;
/// Per-field scan cap. Truncated fields can hold multi-MB base64 blobs;
/// matches that deep in a blob aren't navigable anyway.
const MAX_FIELD_SCAN_CHARS: usize = 10_000;

/// Case-insensitive search across segment types, schema field names and
/// field values. Searches the *parsed* message in the store, so it finds
/// fields the tree hasn't lazily loaded yet.
#[tauri::command]
pub fn search_message(
    message_id: String,
    query: String,
    store: State<'_, MessageStore>,
) -> Result<Vec<SearchHit>, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;
    Ok(search_in_message(&msg, &query))
}

fn search_in_message(
    msg: &crate::parser::hl7::message::Hl7Message,
    query: &str,
) -> Vec<SearchHit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }

    let mut hits: Vec<SearchHit> = Vec::new();

    'segments: for (seg_idx, segment) in msg.segments.iter().enumerate() {
        if segment.segment_type.to_lowercase().contains(&q) {
            let preview: String = segment.span.as_str(&msg.raw).chars().take(60).collect();
            hits.push(SearchHit {
                node_id: format!("seg{}", seg_idx),
                segment_idx: seg_idx,
                field_position: None,
                label: format!("{} ({})", segment.segment_type, seg_idx),
                snippet: preview,
                match_kind: "segment".into(),
            });
            if hits.len() >= MAX_SEARCH_HITS {
                break 'segments;
            }
        }

        for field in &segment.fields {
            let value = field.span.as_str(&msg.raw);
            let scan: String = value.chars().take(MAX_FIELD_SCAN_CHARS).collect::<String>().to_lowercase();
            let value_match = scan.contains(&q);

            let field_name = crate::parser::hl7::tables::get_field_info(
                &segment.segment_type,
                field.position,
                &msg.version,
            )
            .map(|i| i.name)
            .unwrap_or_default();
            let name_match = !field_name.is_empty() && field_name.to_lowercase().contains(&q);

            if value_match || name_match {
                let label = if field_name.is_empty() {
                    format!("{}-{}", segment.segment_type, field.position)
                } else {
                    format!("{}-{} {}", segment.segment_type, field.position, field_name)
                };
                hits.push(SearchHit {
                    node_id: format!("seg{}.f{}", seg_idx, field.position),
                    segment_idx: seg_idx,
                    field_position: Some(field.position),
                    label,
                    snippet: value.chars().take(60).collect(),
                    match_kind: if value_match { "value".into() } else { "name".into() },
                });
                if hits.len() >= MAX_SEARCH_HITS {
                    break 'segments;
                }
            }
        }
    }

    hits
}

/// The length in characters of a field (field 0: the whole segment), for
/// the Field Inspector to show next to a value the tree shows cut, without
/// sending the value itself.
#[tauri::command]
pub fn get_field_length(
    message_id: String,
    segment_idx: usize,
    field_idx: usize,
    store: State<'_, MessageStore>,
) -> Result<usize, BridgeLabError> {
    store
        .get_field_length(&message_id, segment_idx, field_idx)
        .ok_or(BridgeLabError::MessageNotFound(message_id))
}

/// Get full content of a specific field (for expanding truncated fields);
/// field 0 is the whole segment.
#[tauri::command]
pub fn get_field_content(
    message_id: String,
    segment_idx: usize,
    field_idx: usize,
    store: State<'_, MessageStore>,
) -> Result<FieldContent, BridgeLabError> {
    let content = store
        .get_field_content(&message_id, segment_idx, field_idx)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;

    let byte_length = content.len() as u64;
    Ok(FieldContent {
        full_text: content,
        byte_length,
    })
}

/// Build top-level tree nodes (segments) for the frontend.
fn build_segment_tree_nodes(
    msg: &crate::parser::hl7::message::Hl7Message,
) -> Vec<TreeNode> {
    msg.segments
        .iter()
        .enumerate()
        .map(|(i, seg)| {
            let preview = seg.span.as_str(&msg.raw);
            let preview_short: String = preview.chars().take(80).collect();

            TreeNode {
                id: format!("seg{}", i),
                label: format!("{} ({})", seg.segment_type, i),
                value_preview: preview_short,
                node_type: TreeNodeType::Segment,
                depth: 1,
                has_children: !seg.fields.is_empty(),
                is_truncated: false,
                child_count: seg.fields.len(),
                code: None,
                code_desc: None,
            }
        })
        .collect()
}

/// Expand a truncated field inline: returns the full message text with that field expanded.
#[tauri::command]
pub fn expand_field_inline(
    message_id: String,
    segment_idx: usize,
    field_idx: usize,
    store: State<'_, MessageStore>,
) -> Result<String, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;

    let sep = msg.delimiters.field as char;
    let mut result_segments: Vec<String> = Vec::new();

    for (si, seg) in msg.segments.iter().enumerate() {
        let _seg_text = seg.span.as_str(&msg.raw);
        if si == segment_idx {
            // Rebuild this segment with the target field expanded
            let mut fields: Vec<String> = Vec::new();
            let is_msh = seg.segment_type == "MSH";

            // For MSH, fields[0] = "MSH", and MSH-1 is the field separator
            if is_msh {
                fields.push(seg.segment_type.clone());
            }

            for field in &seg.fields {
                let content = field.span.as_str(&msg.raw);
                if is_msh && field.position <= 2 {
                    // MSH-1 and MSH-2 are handled specially
                    fields.push(content.to_string());
                    continue;
                }

                if field.position == field_idx {
                    // This is the field to expand - use full content
                    fields.push(content.to_string());
                } else if field.is_truncated {
                    // Keep other truncated fields truncated
                    let preview: String = content.chars().take(50).collect();
                    fields.push(format!("{}{{...{} bytes}}", preview, field.span.len()));
                } else {
                    fields.push(content.to_string());
                }
            }

            if is_msh {
                // MSH: first item is "MSH", MSH-1 is separator, then join rest with separator
                let mut line = String::new();
                for (i, f) in fields.iter().enumerate() {
                    if i == 0 {
                        line.push_str(f); // "MSH"
                    } else if i == 1 {
                        line.push_str(f); // field separator "|"
                    } else if i == 2 {
                        line.push_str(f); // encoding chars "^~\&"
                        line.push(sep);
                    } else {
                        if i > 3 { line.push(sep); }
                        line.push_str(f);
                    }
                }
                result_segments.push(line);
            } else {
                result_segments.push(format!("{}{}{}", seg.segment_type, sep, fields.join(&sep.to_string())));
            }
        } else {
            // Not the target segment - use truncated version
            let mut fields_out = Vec::new();
            for field in &seg.fields {
                let content = field.span.as_str(&msg.raw);
                if seg.segment_type == "MSH" && field.position <= 2 {
                    fields_out.push(content.to_string());
                    continue;
                }
                if field.is_truncated {
                    let preview: String = content.chars().take(50).collect();
                    fields_out.push(format!("{}{{...{} bytes}}", preview, field.span.len()));
                } else {
                    fields_out.push(content.to_string());
                }
            }
            if seg.segment_type == "MSH" {
                let mut line = seg.segment_type.clone();
                for (i, f) in fields_out.iter().enumerate() {
                    if i == 0 { line.push_str(f); }
                    else if i == 1 { line.push_str(f); line.push(sep); }
                    else { if i > 2 { line.push(sep); } line.push_str(f); }
                }
                result_segments.push(line);
            } else {
                result_segments.push(format!("{}{}{}", seg.segment_type, sep, fields_out.join(&sep.to_string())));
            }
        }
    }

    Ok(result_segments.join("\r"))
}

/// Expand ALL truncated fields: returns the full original message text.
#[tauri::command]
pub fn expand_all_fields(
    message_id: String,
    store: State<'_, MessageStore>,
) -> Result<String, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;

    Ok(truncation::build_full_text(&msg))
}

/// Re-truncate a message: returns text with all fields truncated again.
#[tauri::command]
pub fn collapse_all_fields(
    message_id: String,
    store: State<'_, MessageStore>,
) -> Result<String, BridgeLabError> {
    let msg = store
        .get(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;

    Ok(truncation::build_truncated_text(&msg, 50))
}

/// Parse a FHIR resource from raw text content.
#[tauri::command]
pub fn parse_fhir_message(
    content: String,
    store: State<'_, MessageStore>,
    tel: State<'_, crate::licensing::telemetry::UsageCounters>,
) -> Result<ParseResult, BridgeLabError> {
    tel.bump_mem("fhir_parsed");
    let (result, resource) = parse_fhir(content)?;
    store.insert_fhir(result.message_id.clone(), resource);
    Ok(result)
}

/// The work of parse_fhir_message without the store: the result, and the
/// resource to store under its ID.
pub(crate) fn parse_fhir(content: String) -> Result<(ParseResult, fhir::FhirResource), BridgeLabError> {
    let file_size = content.len() as u64;
    // BOM-prefixed files (common from Windows editors) must parse like any
    // other: serde_json/quick-xml reject a leading U+FEFF.
    let content = match content.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => content,
    };

    let format_type = fhir::detect_fhir(&content)
        .ok_or_else(|| BridgeLabError::ParseError("Content is not a valid FHIR resource".into()))?;

    let resource = match format_type {
        fhir::FhirFormat::Json => fhir::parse_fhir_json(&content)
            .map_err(|e| BridgeLabError::ParseError(e))?,
        fhir::FhirFormat::Xml => fhir::parse_fhir_xml(&content)
            .map_err(|e| BridgeLabError::ParseError(e))?,
    };

    let message_id = uuid::Uuid::new_v4().to_string();
    let resource_type = resource.resource_type.clone();
    let fhir_version = resource.fhir_version.clone();
    let tree_roots = fhir::build_fhir_tree_nodes(&resource);
    let tree_count = tree_roots.len();

    let format_str = match format_type {
        fhir::FhirFormat::Json => "FHIR JSON",
        fhir::FhirFormat::Xml => "FHIR XML",
    };

    let result = ParseResult {
        message_id,
        message_type: resource_type,
        format: format_str.to_string(),
        version: fhir_version,
        // Not sent back: the caller has the text, and a FHIR resource is
        // not folded here. A copy of a large Bundle crossed the IPC bridge
        // on every background parse.
        truncated_text: String::new(),
        tree_roots,
        truncation_count: 0,
        file_size_bytes: file_size,
        segment_count: tree_count,
        source_charset: None,
        full_text: None,
        parse_error: None,
        parse_error_kind: None,
        charset_warning: None,
        list: None,
        focus: None,
    };
    Ok((result, resource))
}

/// Get child tree nodes for a FHIR resource.
#[tauri::command]
pub fn get_fhir_tree_children(
    message_id: String,
    node_id: String,
    store: State<'_, MessageStore>,
) -> Result<Vec<TreeNode>, BridgeLabError> {
    let resource = store
        .get_fhir(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;

    Ok(fhir::get_fhir_children(&resource, &node_id))
}

/// Analyze a FHIR Bundle (Pro feature).
#[tauri::command]
pub fn analyze_fhir_bundle(
    message_id: String,
    store: State<'_, MessageStore>,
) -> Result<fhir::bundle::BundleAnalysis, BridgeLabError> {
    feature_gate::require("bundle_visualizer")
        .map_err(|e| BridgeLabError::ParseError(e))?;
    let resource = store
        .get_fhir(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id.clone()))?;

    let json = resource.json_value.as_ref().ok_or_else(|| BridgeLabError::ParseError("FHIR resource is not JSON".into()))?;

    fhir::bundle::analyze_bundle(&json)
        .map_err(|e| BridgeLabError::ParseError(e))
}

/// Evaluate a FHIRPath expression (Pro feature). Runs off the window's
/// thread: a long evaluation must not freeze the app.
#[tauri::command]
pub async fn evaluate_fhirpath(
    message_id: String,
    expression: String,
    store: State<'_, MessageStore>,
    tel: State<'_, crate::licensing::telemetry::UsageCounters>,
) -> Result<fhir::fhirpath::ShownResult, BridgeLabError> {
    tel.bump_mem("fhirpath_evals");
    feature_gate::require("fhirpath")
        .map_err(|e| BridgeLabError::ParseError(e))?;
    let resource = store
        .get_fhir(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;

    if resource.json_value.is_none() {
        return Err(BridgeLabError::ParseError("FHIR resource is not JSON".into()));
    }

    // The shared resource moves into the worker: no copy of the JSON.
    tauri::async_runtime::spawn_blocking(move || {
        let json = resource.json_value.as_ref().expect("checked above");
        // With each value as text: the page reads numbers as doubles.
        fhir::fhirpath::ShownResult::from(fhir::fhirpath::evaluate(&expression, json))
    })
    .await
    .map_err(|e| BridgeLabError::ParseError(format!("FHIRPath evaluation failed: {}", e)))
}

/// Get a specific entry content from a FHIR Bundle (for inspector panel).
#[tauri::command]
pub fn get_fhir_bundle_entry(
    message_id: String,
    entry_index: usize,
    store: State<'_, MessageStore>,
) -> Result<String, BridgeLabError> {
    let resource = store
        .get_fhir(&message_id)
        .ok_or_else(|| BridgeLabError::MessageNotFound(message_id))?;

    let json = resource.json_value.as_ref().ok_or_else(|| BridgeLabError::ParseError("FHIR resource is not JSON".into()))?;

    let entries = json.get("entry")
        .and_then(|v| v.as_array())
        .ok_or_else(|| BridgeLabError::ParseError("Bundle has no entry array".into()))?;

    let entry = entries.get(entry_index)
        .ok_or_else(|| BridgeLabError::ParseError(format!("Entry index {} out of range", entry_index)))?;

    serde_json::to_string_pretty(entry)
        .map_err(|e| BridgeLabError::ParseError(format!("Serialize failed: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::hl7::lexer::Hl7Lexer;

    fn sample_msg() -> crate::parser::hl7::message::Hl7Message {
        let raw = "MSH|^~\\&|SENDAPP|SENDFAC|RECVAPP|RECVFAC|20260101120000||ADT^A01|MSG001|P|2.5\rPID|1||12345^^^HOSP^MR||ROSSI^MARIO||19800101|M|||VIA ROMA 1^^MILANO^^20100^IT\rPV1|1|I|WARD^101^A".to_string();
        Hl7Lexer::new().parse(raw.into_bytes()).unwrap()
    }

    #[test]
    fn test_search_by_value() {
        let msg = sample_msg();
        let hits = search_in_message(&msg, "rossi");
        assert!(!hits.is_empty());
        let hit = hits.iter().find(|h| h.node_id == "seg1.f5").expect("PID-5 hit");
        assert_eq!(hit.match_kind, "value");
        assert!(hit.snippet.contains("ROSSI"));
        assert_eq!(hit.segment_idx, 1);
        assert_eq!(hit.field_position, Some(5));
    }

    #[test]
    fn test_search_by_segment_type() {
        let msg = sample_msg();
        let hits = search_in_message(&msg, "PV1");
        assert!(hits.iter().any(|h| h.node_id == "seg2" && h.match_kind == "segment"));
    }

    #[test]
    fn test_search_by_schema_field_name() {
        let msg = sample_msg();
        // "Patient Name" is the schema name for PID-5; the literal string
        // does not appear in the message body.
        let hits = search_in_message(&msg, "patient name");
        assert!(hits.iter().any(|h| h.node_id == "seg1.f5" && h.match_kind == "name"));
    }

    #[test]
    fn test_search_empty_query_returns_nothing() {
        let msg = sample_msg();
        assert!(search_in_message(&msg, "   ").is_empty());
    }

    #[test]
    fn test_search_case_insensitive() {
        let msg = sample_msg();
        let lower = search_in_message(&msg, "milano");
        let upper = search_in_message(&msg, "MILANO");
        assert_eq!(lower.len(), upper.len());
        assert!(!lower.is_empty());
    }

    #[test]
    fn test_search_caps_results() {
        // A query matching every field of every segment must not exceed the cap.
        let mut raw = String::from("MSH|^~\\&|A|A|A|A|20260101||ADT^A01|M1|P|2.5");
        for _ in 0..300 {
            raw.push_str("\rNTE|1||AAAA");
        }
        let msg = Hl7Lexer::new().parse(raw.into_bytes()).unwrap();
        let hits = search_in_message(&msg, "a");
        assert!(hits.len() <= MAX_SEARCH_HITS);
    }

    fn desc_of(nodes: &[TreeNode], id: &str) -> Option<String> {
        nodes.iter().find(|n| n.id == id).expect(id).code_desc.clone()
    }

    /// Coded values come with what they mean, from the value table the
    /// catalogue assigns to the field or component.
    #[test]
    fn tree_nodes_describe_coded_values() {
        let msg = sample_msg();
        let msh = tree_children(&msg, "seg0").unwrap();
        // MSH-9 is a composite (MSG): described by its first component's table 0076.
        assert_eq!(desc_of(&msh, "seg0.f9").as_deref(), Some("ADT message"));
        assert_eq!(desc_of(&msh, "seg0.f11").as_deref(), Some("Production"));
        assert_eq!(desc_of(&msh, "seg0.f10"), None, "a control id is free text");

        let pid = tree_children(&msg, "seg1").unwrap();
        assert_eq!(desc_of(&pid, "seg1.f8").as_deref(), Some("Male"));
        assert_eq!(desc_of(&pid, "seg1.f5"), None);

        let pv1 = tree_children(&msg, "seg2").unwrap();
        assert_eq!(desc_of(&pv1, "seg2.f2").as_deref(), Some("Inpatient"));

        // Components: MSH-9.1 → 0076, MSH-9.2 → 0003 (event type).
        let msh9 = tree_children(&msg, "seg0.f9").unwrap();
        assert_eq!(desc_of(&msh9, "seg0.f9.c1").as_deref(), Some("ADT message"));
        assert_eq!(
            desc_of(&msh9, "seg0.f9.c2").as_deref(),
            Some("ADT/ACK - Admit/visit notification")
        );
        // PID-3 (CX): the id itself is free text, the identifier type (CX.5) is coded.
        let pid3 = tree_children(&msg, "seg1.f3").unwrap();
        assert_eq!(desc_of(&pid3, "seg1.f3.c1"), None);
        assert_eq!(desc_of(&pid3, "seg1.f3.c5").as_deref(), Some("Medical record number"));
    }

    /// A value outside the table gets no description; a repeating coded
    /// field is described by its first value; the lookup honours MSH-12.
    #[test]
    fn code_descriptions_follow_value_and_version() {
        let raw = "MSH|^~\\&|A|B|C|D|20260101||ORU^R01|M1|P|2.3\rPID|1||1||X^Y||19800101|Q\rOBX|1|NM|1||5|||H~A|||F"
            .to_string();
        let msg = Hl7Lexer::new().parse(raw.into_bytes()).unwrap();
        let pid = tree_children(&msg, "seg1").unwrap();
        assert_eq!(desc_of(&pid, "seg1.f8"), None, "Q is not an administrative sex");
        let obx = tree_children(&msg, "seg2").unwrap();
        assert_eq!(desc_of(&obx, "seg2.f8").as_deref(), Some("Above high normal"), "first repetition");
        assert_eq!(desc_of(&obx, "seg2.f11").as_deref(), Some("Final results; Can only be changed with a corrected result."));
        // v2.3 has the table too; the catalogue is version-specific, the tables are not.
        assert_eq!(desc_of(&obx, "seg2.f2").as_deref(), Some("Numeric"));
    }

    /// Codex review: the code is split on the message's own delimiters, and
    /// handed to the frontend so the Field Inspector need not guess them.
    #[test]
    fn codes_follow_the_message_delimiters() {
        // '#' as component separator, '!' as repetition separator.
        let raw = "MSH|#!\\&|A|B|C|D|20260101||ADT#A01|M1|P|2.5\rPID|1||1||X#Y||19800101|Q\rOBX|1|NM|1||5|||H!A|||F"
            .to_string();
        let msg = Hl7Lexer::new().parse(raw.into_bytes()).unwrap();
        let code_of = |nodes: &[TreeNode], id: &str| nodes.iter().find(|n| n.id == id).expect(id).code.clone();

        let msh = tree_children(&msg, "seg0").unwrap();
        assert_eq!(code_of(&msh, "seg0.f9").as_deref(), Some("ADT"));
        assert_eq!(desc_of(&msh, "seg0.f9").as_deref(), Some("ADT message"));
        assert_eq!(code_of(&msh, "seg0.f10"), None, "free text carries no code");
        let pid = tree_children(&msg, "seg1").unwrap();
        // Coded but unknown: the code is there for the inspector to warn on, no meaning.
        assert_eq!(code_of(&pid, "seg1.f8").as_deref(), Some("Q"));
        assert_eq!(desc_of(&pid, "seg1.f8"), None);
        assert_eq!(code_of(&pid, "seg1.f2"), None, "empty coded field carries no code");
        let obx = tree_children(&msg, "seg2").unwrap();
        assert_eq!(code_of(&obx, "seg2.f8").as_deref(), Some("H"));
        assert_eq!(desc_of(&obx, "seg2.f8").as_deref(), Some("Above high normal"));
        let msh9 = tree_children(&msg, "seg0.f9").unwrap();
        assert_eq!(code_of(&msh9, "seg0.f9.c2").as_deref(), Some("A01"));
    }

    /// Every repetition is reachable: PID-3 with two identifiers opens onto
    /// PID-3(1) and PID-3(2), each with its own components.
    #[test]
    fn repeating_fields_list_every_repetition() {
        let raw = "MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1||111^^^H^MR~222^^^H^SS||Doe^John".to_string();
        let msg = Hl7Lexer::new().parse(raw.into_bytes()).unwrap();
        let pid = tree_children(&msg, "seg1").unwrap();
        let f3 = pid.iter().find(|n| n.id == "seg1.f3").unwrap();
        assert_eq!(f3.child_count, 2);
        let reps = tree_children(&msg, "seg1.f3").unwrap();
        assert_eq!(reps.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["seg1.f3.r1", "seg1.f3.r2"]);
        assert_eq!(reps[1].label, "PID-3(2)");
        assert_eq!(reps[1].value_preview, "222^^^H^SS");
        let comps = tree_children(&msg, "seg1.f3.r2").unwrap();
        assert_eq!(comps[0].id, "seg1.f3.r2.c1");
        assert_eq!(comps[0].label, "PID-3(2).1");
        assert_eq!(comps[0].value_preview, "222");
        assert_eq!(comps[4].code_desc.as_deref(), Some("Social Security number"));
        // A field that does not repeat opens straight onto its components.
        let f5 = tree_children(&msg, "seg1.f5").unwrap();
        assert_eq!(f5[1].id, "seg1.f5.c2");
        assert_eq!(f5[1].label, "PID-5.2");
        assert!(tree_children(&msg, "seg1.f3.r3").unwrap().is_empty());
    }

    #[test]
    fn subcomponents_are_reachable_and_long_repetitions_marked_cut() {
        let long = "X".repeat(250);
        let raw = format!("MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPID|1||111^^^H&1.2.3&ISO^MR~{}^^^H&9&ISO^PI\rPV1|1|I|W&x^101\r", long);
        let msg = Hl7Lexer::new().parse(raw.into_bytes()).unwrap();
        // Repeating field: PID-3(1).4 has subcomponents.
        let reps = tree_children(&msg, "seg1.f3").unwrap();
        assert!(!reps[0].is_truncated);
        assert!(reps[1].is_truncated && reps[1].value_preview.ends_with("{...}"));
        let comps = tree_children(&msg, "seg1.f3.r1").unwrap();
        assert!(comps[3].has_children);
        let subs = tree_children(&msg, &comps[3].id).unwrap();
        assert_eq!(subs.iter().map(|n| n.value_preview.as_str()).collect::<Vec<_>>(), ["H", "1.2.3", "ISO"]);
        assert_eq!(subs[1].label, "PID-3(1).4.2");
        // Single field: PV1-3.1 has subcomponents.
        let pv1 = tree_children(&msg, "seg2.f3").unwrap();
        let subs = tree_children(&msg, &pv1[0].id).unwrap();
        assert_eq!(subs.iter().map(|n| n.value_preview.as_str()).collect::<Vec<_>>(), ["W", "x"]);
        assert_eq!(subs[0].label, "PV1-3.1.1");
    }
}

/// Drop parsed messages the frontend no longer shows: the previous parse of
/// a tab that was parsed again, or a closed tab's. Without this every parse
/// (each auto-parse while typing, too) kept a full copy of the message for
/// the rest of the session.
#[tauri::command]
pub fn release_messages(ids: Vec<String>, store: State<'_, MessageStore>) {
    store.release(&ids);
}


/// A text of several messages read one message at a time (the list's
/// `current` mode): which texts are, which message the result describes,
/// and where its segments are in the editor.
#[cfg(test)]
mod current_message_tests {
    use super::*;
    use crate::commands::message_list::ListMode;
    use crate::parser::hl7::message_list::build;
    use crate::parser::hl7::message_list::samples::{sample, Style};

    const LOG: &str = "2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:\n\
MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|9001|P|2.5\n\
PID|1||12345^^^OSP^MR||ROSSI^MARIO||19800101|M\n\
2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA\n\
2026-03-02 10:15:04,010 INFO  [ADT_IN] Received: MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ORU^R01|9002|P|2.5\n\
PID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F\n\
\n\
OBX|1|NM|718-7^Hemoglobin^LN||13.2|g/dL\n\
2026-03-02 10:15:09,000 INFO  [ADT_IN] done\n";

    fn parse(text: &str, focus_line: Option<u32>) -> ParsedHl7 {
        parse_hl7(text.as_bytes().to_vec(), None, focus_line).unwrap()
    }

    fn mode(parsed: &ParsedHl7) -> Option<ListMode> {
        parsed.list.as_ref().map(|(_, mode)| *mode)
    }

    /// A log that starts with a line of its own is refused by the parser
    /// as a whole: it is read one message at a time, the first one when no
    /// line is given, and the result describes that message alone.
    #[test]
    fn a_log_is_read_one_message_at_a_time() {
        let parsed = parse(LOG, None);
        assert_eq!(mode(&parsed), Some(ListMode::Current));
        let r = &parsed.result;
        assert!(r.parse_error.is_none());
        assert_eq!((r.message_type.as_str(), r.version.as_str(), r.segment_count), ("ADT^A01", "2.5", 2));
        assert_eq!(r.tree_roots.len(), 2);
        assert_eq!(r.file_size_bytes, LOG.len() as u64, "the size of the whole text");
        let focus = r.focus.as_ref().unwrap();
        assert_eq!((focus.index, focus.line, focus.last_line, focus.col), (0, 1, 2, 0));
        assert_eq!(focus.segment_lines, [0, 1]);

        let store = MessageStore::new();
        let result = parsed.store(&store);
        let info = result.list.as_ref().unwrap();
        assert_eq!((info.count, info.mode), (2, ListMode::Current));
        assert_eq!(store.get(&result.message_id).unwrap().segments.len(), 2);
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["list"]["mode"], "current");
        assert_eq!(json["focus"]["segment_lines"], serde_json::json!([0, 1]));
        assert_eq!(json["focus"]["last_line"], 2);
    }

    /// The caret's line picks the message: the one it is in; on a line
    /// between two, the next (the line is its log line, or text before
    /// it); past the last message, the last.
    #[test]
    fn the_caret_line_picks_the_message() {
        let index = |line| parse(LOG, Some(line)).result.focus.unwrap().index;
        assert_eq!(index(0), 0, "the log line before the first message");
        assert_eq!(index(2), 0);
        assert_eq!(index(3), 1, "text between messages: the next one");
        assert_eq!(index(4), 1);
        assert_eq!(index(6), 1, "a blank line inside the second message");
        assert_eq!(index(8), 1, "text after the last message: the last");
        assert_eq!(index(500), 1);
        let second = parse(LOG, Some(5)).result;
        let focus = second.focus.unwrap();
        // After the log prefix on its line; segments skip the blank line.
        assert_eq!((focus.line, focus.last_line), (4, 7));
        assert_eq!(focus.col as usize, "2026-03-02 10:15:04,010 INFO  [ADT_IN] Received: ".len());
        assert_eq!(focus.segment_lines, [0, 1, 3]);
        assert_eq!((second.message_type.as_str(), second.segment_count), ("ORU^R01", 3));
    }

    /// Below the threshold a text that starts with a header is parsed as a
    /// whole, as before the list: every MSH after the first is a segment.
    /// One message after a stray line is not listed and still refused.
    #[test]
    fn a_text_that_starts_with_a_header_is_read_whole() {
        let text = "MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1\rMSH|^~\\&|A|B|C|D|1||ADT^A08|2|P|2.5\rPID|2\r";
        let parsed = parse(text, Some(2));
        assert_eq!(mode(&parsed), Some(ListMode::Whole));
        assert!(parsed.result.focus.is_none());
        assert_eq!(parsed.result.segment_count, 4);
        for lead in ["\u{FEFF}", "\r\n \r\n", "\u{0B}", "  "] {
            assert_eq!(mode(&parse(&format!("{lead}{text}"), None)), Some(ListMode::Whole), "{lead:?}");
        }
        // An FHS/BHS batch file starts with a header too.
        let batch = format!("FHS|^~\\&|LAB\rBHS|^~\\&|LAB\r{text}BTS|2\rFTS|1\r");
        assert_eq!(mode(&parse(&batch, None)), Some(ListMode::Whole));
        // A lower-case header is no header: a log, read one at a time.
        assert_eq!(mode(&parse(&format!("msh|x\r{text}"), None)), Some(ListMode::Current));
        // One message: no list, the whole parse refuses the stray line.
        assert!(parse_hl7(b"stray\nMSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\nPID|1\n".to_vec(), None, None).is_err());
        // A single message is never read as one of several, whatever its size.
        let one = parse("MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1\r", Some(1));
        assert!(one.list.is_none() && one.result.focus.is_none());
    }

    /// Above 16 MB a text of several messages is read one message at a
    /// time even when it starts with a header: parsed whole it takes GB.
    #[test]
    fn a_text_over_the_threshold_is_read_one_message_at_a_time() {
        let filler = "A".repeat(1 << 20);
        let text: String = (1..=17).map(|i| format!("MSH|^~\\&|A|B|C|D|1||ORU^R01|{i}|P|2.5\rOBX|1|ED|||{filler}\r")).collect();
        assert!(text.len() as u64 > crate::commands::fileio::OPEN_CONFIRM_BYTES);
        assert_eq!(mode_for(&text.as_bytes()[..(16 << 20)]), ListMode::Whole, "16 MB and less: whole");
        let parsed = parse(&text, Some(5));
        assert_eq!(mode(&parsed), Some(ListMode::Current));
        let focus = parsed.result.focus.as_ref().unwrap();
        assert_eq!((focus.index, focus.line, focus.last_line), (2, 4, 5));
        assert_eq!(parsed.result.segment_count, 2);
        assert_eq!(parsed.result.file_size_bytes, text.len() as u64);
    }

    /// Navigating a text read one message at a time rests on this: segment
    /// K of the current message parsed alone is on line
    /// `line + segment_lines[K]` of the whole text (the first one from
    /// `col`), in every shape engines write.
    #[test]
    fn the_current_message_maps_onto_the_lines_of_the_text() {
        for style in Style::ALL {
            let s = sample(style, 30, 5);
            let lines: Vec<&str> = s.text.split("\r\n").flat_map(|l| l.split(['\r', '\n'])).collect();
            let list = build(s.text.as_bytes());
            for index in 0..list.len() {
                let (result, message) = parse_current(&list, index);
                let msg = message.unwrap_or_else(|| panic!("{style:?} {index}: {:?}", result.parse_error));
                let focus = result.focus.unwrap();
                assert_eq!(focus.index, index);
                assert_eq!(focus.segment_lines.len(), msg.segments.len(), "{style:?} {index}");
                assert_eq!(focus.line + focus.segment_lines.last().unwrap(), focus.last_line, "{style:?} {index}");
                for (k, seg) in msg.segments.iter().enumerate() {
                    let line = lines[(focus.line + focus.segment_lines[k]) as usize];
                    let from: usize = if k == 0 {
                        // The column counts UTF-16 units, as the editor does.
                        let mut units = 0;
                        line.char_indices().find(|(_, c)| {
                            let past = units >= focus.col as usize;
                            units += c.len_utf16();
                            past
                        }).map_or(line.len(), |(at, _)| at)
                    } else {
                        line.len() - line.trim_start_matches(['\u{0B}', '\u{1C}']).len()
                    };
                    assert!(line[from..].starts_with(&seg.segment_type), "{style:?} {index} segment {k}: {line:?}");
                }
            }
        }
    }

    /// A message whose header cannot be read is still the current message:
    /// the result says why, with where it is, and no message.
    #[test]
    fn an_unreadable_current_message_says_why() {
        let text = format!("{LOG}MSH|^~\rPID|3\r");
        let parsed = parse(&text, Some(9));
        assert_eq!(mode(&parsed), Some(ListMode::Current));
        let r = &parsed.result;
        assert_eq!(r.focus.as_ref().map(|f| f.index), Some(2));
        assert!(r.parse_error.is_some() && parsed.message.is_none());
        assert_eq!(r.parse_error_kind.as_deref(), Some("short_header"));
        assert_eq!((r.message_id.as_str(), r.segment_count), ("", 0));
        let store = MessageStore::new();
        let result = parsed.store(&store);
        assert_eq!(result.list.map(|l| l.count), Some(3), "the list still comes");
    }

    /// Resident memory of this process, from /proc (Linux), in KiB.
    fn proc_status(field: &str) -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        status.lines().find(|l| l.starts_with(field)).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0)
    }

    /// Times, answer sizes and memory for about 64 MB / 50,000 messages read
    /// one message at a time, as parse_message and open_file read them,
    /// beside the whole-text parse such a text got before. Run alone, in
    /// release: `cargo test --release --lib current_message_benchmark --
    /// --ignored --nocapture`
    #[test]
    #[ignore]
    fn current_message_benchmark() {
        let mib = |b: u64| b as f64 / 1024.0;
        for style in [Style::Cr, Style::Mirth] {
            let text = sample(style, 50_000, 64).text.into_bytes();
            let len = text.len();
            let _ = std::fs::write("/proc/self/clear_refs", "5");
            let before = proc_status("VmRSS:");
            let start = std::time::Instant::now();
            let parsed = parse_hl7(text.clone(), Some("UTF-8"), None).unwrap();
            let open_ms = start.elapsed().as_secs_f64() * 1000.0;
            let peak = proc_status("VmHWM:").saturating_sub(before);
            let json = serde_json::to_string(&parsed.result).unwrap().len();
            let (list, mode) = parsed.list.as_ref().unwrap();
            assert_eq!((*mode, list.len()), (ListMode::Current, 50_000));
            let start = std::time::Instant::now();
            let (middle, _) = parse_current(list, 25_000);
            let message_ms = start.elapsed().as_secs_f64() * 1000.0;
            let middle_json = serde_json::to_string(&middle).unwrap().len();
            let line = list.entries()[40_000].line;
            let start = std::time::Instant::now();
            let at_caret = parse_hl7(text.clone(), Some("UTF-8"), Some(line)).unwrap();
            let caret_ms = start.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(at_caret.result.focus.as_ref().map(|f| f.index), Some(40_000));
            drop((parsed, at_caret));
            println!(
                "{style:?}: {:.1} MiB | one at a time: open {open_ms:.0} ms, answer {:.1} KiB, peak +{:.0} MiB | another message {message_ms:.1} ms, answer {:.1} KiB | parse at a caret line {caret_ms:.0} ms",
                len as f64 / 1_048_576.0,
                json as f64 / 1024.0,
                mib(peak),
                middle_json as f64 / 1024.0,
            );
            if style == Style::Cr {
                let _ = std::fs::write("/proc/self/clear_refs", "5");
                let before = proc_status("VmRSS:");
                let start = std::time::Instant::now();
                let msg = Hl7Lexer::new().with_truncation_threshold(100).parse(text).unwrap();
                let result = hl7_result(&msg, len as u64);
                let whole_ms = start.elapsed().as_secs_f64() * 1000.0;
                let whole_json = serde_json::to_string(&result).unwrap().len();
                let peak = proc_status("VmHWM:").saturating_sub(before);
                println!(
                    "    the whole text as one message (before): {whole_ms:.0} ms, {} segments, answer {:.1} MiB, peak +{:.0} MiB",
                    msg.segments.len(),
                    whole_json as f64 / 1_048_576.0,
                    mib(peak),
                );
            }
        }
    }

    /// An engine log read one message at a time lists its messages and the
    /// log text between and after them, each in its place: a time stamp
    /// line after the last message is a text row of its own, as one
    /// between two messages is.
    #[test]
    fn a_log_read_one_message_at_a_time_lists_the_text_after_its_last_message() {
        use crate::parser::hl7::message_list::{Column, Query};
        let log = "2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:\n\
MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|9001|P|2.5\n\
PID|1||12345^^^OSP^MR||ROSSI^MARIO||19800101|M\n\
2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA\n\
2026-03-02 10:15:04,010 INFO  [ADT_IN] Received: MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|9002|P|2.5\n\
PID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F\n\
2026-03-02 10:15:05,000 INFO  [ADT_IN] ACK sent AA\n";
        let parsed = parse(log, None);
        assert_eq!(mode(&parsed), Some(ListMode::Current));
        let store = MessageStore::new();
        let result = parsed.store(&store);
        let info = result.list.unwrap();
        assert_eq!((info.count, info.text_rows, info.has_log), (2, 2, true));
        let list = store.get_list(&info.id).unwrap();
        let page = list.page(&Query::default(), &[Column::Number, Column::ControlId], 0, 10).unwrap();
        let json = serde_json::to_value(&page).unwrap();
        let rows: Vec<String> = json["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| format!("{} {}", r["kind"].as_str().unwrap(), r["line"]))
            .collect();
        assert_eq!(rows, ["message 1", "text 3", "message 4", "text 6"]);
    }

    /// list_parse_message's work: any message of a stored list, parsed alone.
    #[test]
    fn any_message_of_the_list_parses_alone() {
        let list = build(LOG.as_bytes());
        let (second, msg) = parse_current(&list, 1);
        assert_eq!(second.message_type, "ORU^R01");
        assert_eq!(msg.unwrap().raw, list.message_bytes(1));
        assert_eq!(second.file_size_bytes, LOG.len() as u64);
        assert!(second.list.is_none(), "the list stays as it is");
    }
}
