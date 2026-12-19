//! The message list of a text that holds many messages: the panel's rows,
//! a page at a time, where each message is in the editor, a message's own
//! text, a message parsed alone, and the messages or rows shown written to
//! a file. The list itself is made by parse_message and open_file, from the
//! text they already hold (see [`list_for`]); every command here reads a
//! list the store keeps, off the main thread.

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::message_store::MessageStore;
use crate::parser::hl7::charset::encode_output;
use crate::parser::hl7::message_list::{build_decoded, several_messages, Column, Condition, CsvLabels, MessageList, Page, Query};
use crate::utils::atomic_write::write_atomic;
use crate::utils::error::BridgeLabError;
use crate::utils::same_file::is_same_file;

/// What a parse tells the frontend of a text's list: the rows themselves
/// come page by page (`list_query`).
#[derive(Debug, Clone, Serialize)]
pub struct ListInfo {
    /// The list's ID in the store, released like a message's.
    pub id: String,
    /// Messages (envelopes and text between messages not counted).
    pub count: usize,
    pub envelopes: usize,
    pub text_rows: usize,
    /// Whether messages came with a log line or prefix: the log column
    /// shows only then.
    pub has_log: bool,
    /// How the rest of the app reads the text.
    pub mode: ListMode,
}

/// How the rest of the app (tree, panels, validation, tools) reads a text
/// of several messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The whole text parsed as one message, as without a list.
    Whole,
    /// One message at a time, the one at the editor's caret or chosen in
    /// the list (see `parser::mode_for`).
    Current,
}

/// The list of `text` when it holds two messages or more; `None` for one
/// message (found by a quick count, without building anything) or none.
/// `decoded_as` is the charset a file was decoded with, when known.
pub(crate) fn list_for(text: &[u8], decoded_as: Option<&str>) -> Option<MessageList> {
    several_messages(text).then(|| build_decoded(text, decoded_as))
}

/// Puts `list` in the store under a new ID; `mode` is how the text is read.
pub(crate) fn store_list(store: &MessageStore, list: MessageList, mode: ListMode) -> ListInfo {
    let info = ListInfo {
        id: uuid::Uuid::new_v4().to_string(),
        count: list.len(),
        envelopes: list.envelopes(),
        text_rows: list.text_rows(),
        has_log: list.has_log(),
        mode,
    };
    store.insert_list(info.id.clone(), list);
    info
}

fn list_of(store: &MessageStore, list_id: &str) -> Result<Arc<MessageList>, BridgeLabError> {
    store.get_list(list_id).ok_or_else(|| BridgeLabError::MessageNotFound(list_id.to_string()))
}

/// Runs `work` on a blocking-task thread: a filter over tens of thousands
/// of messages must hold neither the window nor an async worker.
async fn off_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, BridgeLabError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| BridgeLabError::ParseError(format!("Message list failed: {}", e)))
}

/// What a request answered after a newer one on the same list says: the
/// frontend drops it.
fn superseded(e: impl std::fmt::Display) -> BridgeLabError {
    BridgeLabError::ParseError(format!("superseded: {}", e))
}

/// Rows `offset..offset + limit` of the view `query` selects (free text,
/// field conditions, an order), with the cells of `columns`. A request for
/// another query on the same list that comes in while this one still scans
/// stops it.
#[tauri::command]
pub async fn list_query(
    list_id: String,
    query: Query,
    columns: Vec<Column>,
    offset: usize,
    limit: usize,
    store: State<'_, MessageStore>,
) -> Result<Page, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    off_thread(move || list.page(&query, &columns, offset, limit)).await?.map_err(superseded)
}

/// The row of message `index` (from 0) in the view `query` selects; null
/// when the view leaves it out.
#[tauri::command]
pub async fn list_locate(
    list_id: String,
    query: Query,
    index: usize,
    store: State<'_, MessageStore>,
) -> Result<Option<usize>, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    off_thread(move || list.locate(&query, index)).await?.map_err(superseded)
}

/// The condition "Filter by this value" adds for message `index`'s cell in
/// `column`: the column's field equal to the message's value. Null for a
/// column that is no field (number, line, segments, flags, log line) or a
/// message whose header cannot be read.
#[tauri::command]
pub async fn list_cell_condition(
    list_id: String,
    index: usize,
    column: Column,
    store: State<'_, MessageStore>,
) -> Result<Option<Condition>, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    off_thread(move || list.cell_condition(index, &column)).await
}

/// The first and last line (0-based) of every message, in file order, and
/// the column of its MSH on the first: the frontend finds the message under
/// the editor's caret with them, and goes to the next or previous one.
#[derive(Debug, Serialize)]
pub struct LineMap {
    pub starts: Vec<u32>,
    pub ends: Vec<u32>,
    pub cols: Vec<u32>,
}

#[tauri::command]
pub async fn list_line_map(list_id: String, store: State<'_, MessageStore>) -> Result<LineMap, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    off_thread(move || {
        let (starts, ends) = list.line_map();
        LineMap { starts, ends, cols: list.columns() }
    })
    .await
}

/// Message `index` (from 0) parsed alone, for a text read one message at a
/// time: the current message changes (the caret moved to another, a row
/// was chosen) without sending the text again. The result says where the
/// message is (`focus`); the list stays as it is. A message whose header
/// cannot be read comes back with `parse_error` and no message.
#[tauri::command]
pub async fn list_parse_message(
    list_id: String,
    index: usize,
    store: State<'_, MessageStore>,
) -> Result<super::parser::ParseResult, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    if index >= list.len() {
        return Err(BridgeLabError::MessageNotFound(format!("message {} of {}", index + 1, list.len())));
    }
    let (result, message) = off_thread(move || super::parser::parse_current(&list, index)).await?;
    if let Some(message) = message {
        store.insert(result.message_id.clone(), message);
    }
    Ok(result)
}

/// Message `index` (from 0) as it is in the text the list was made from:
/// from its MSH to its last segment, without log text or MLLP bytes.
#[tauri::command]
pub async fn list_message_text(
    list_id: String,
    index: usize,
    store: State<'_, MessageStore>,
) -> Result<String, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    off_thread(move || {
        if index >= list.len() {
            return Err(BridgeLabError::MessageNotFound(format!("message {} of {}", index + 1, list.len())));
        }
        // The list's text is the decoded text, UTF-8: a message is cut at
        // line ends, never inside a character.
        Ok(String::from_utf8_lossy(list.message_bytes(index)).into_owned())
    })
    .await?
}

/// What a save of the messages shown, or an export of the rows, wrote.
#[derive(Debug, Serialize)]
pub struct ListWritten {
    pub path: String,
    /// Messages saved, or rows exported. No file is written for a save of
    /// no message.
    pub rows: usize,
    pub bytes: u64,
}

/// Writes `bytes` to `path` whole or not at all: a failed write leaves the
/// file that was there as it was.
fn write_file(path: &str, bytes: &[u8]) -> Result<(), BridgeLabError> {
    write_atomic(path, bytes).map_err(|e| BridgeLabError::FileError(format!("Failed to write {}: {}", path, e)))
}

/// Refuses `path` when it is `tab_file`, the file the tab shows, under any
/// name: the same path spelled another way, a symbolic link to it or from
/// it, a hard link to it (see [`is_same_file`]). The messages shown saved
/// there would drop the others from it, the rows exported there would
/// replace its messages with CSV, while the tab still shows it whole and
/// unchanged. The writes resolve symbolic links and write through hard
/// links, so comparing the paths alone is not enough.
fn refuse_tab_file(path: &str, tab_file: Option<&str>) -> Result<(), BridgeLabError> {
    match tab_file {
        Some(own) if is_same_file(Path::new(path), Path::new(own)) => Err(BridgeLabError::OverSourceFile(path.to_string())),
        _ => Ok(()),
    }
}

/// The messages `query` shows, in its order, written to `path` (see
/// `MessageList::messages_shown`) in `charset`, an `encode_output` label
/// (UTF-8 when empty). Nothing is written when it shows no message, or
/// when `path` is the tab's own file `tab_file` (see [`refuse_tab_file`]).
pub(crate) fn save_messages(
    list: &MessageList,
    query: &Query,
    path: &str,
    charset: &str,
    tab_file: Option<&str>,
) -> Result<ListWritten, BridgeLabError> {
    refuse_tab_file(path, tab_file)?;
    let (text, rows) = list.messages_shown(query);
    if rows == 0 {
        return Ok(ListWritten { path: path.to_string(), rows, bytes: 0 });
    }
    let charset = charset.trim();
    let bytes = if charset.is_empty() || charset.eq_ignore_ascii_case("UTF-8") {
        // Tens of MB need no second copy.
        text.into_bytes()
    } else {
        encode_output(&text, charset)
    };
    write_file(path, &bytes)?;
    Ok(ListWritten { path: path.to_string(), rows, bytes: bytes.len() as u64 })
}

/// Save the messages `query` shows (the panel's filter and order) to a new
/// file at `path`, read from the list's text: each from its MSH to its last
/// segment, without log text or batch envelopes, ended by the text's line
/// ending. In the charset the tab would be saved in: the one its text
/// declares in MSH-18, else `charset` (its file's), else that of `source`,
/// the tab's own file, for a tab that does not know its file's (restored
/// with edits); else UTF-8. `tab_file` is the tab's own file, which is
/// never written over (`BridgeLabError::OverSourceFile`).
#[tauri::command]
pub async fn list_save_messages(
    list_id: String,
    query: Query,
    path: String,
    charset: Option<String>,
    source: Option<String>,
    tab_file: Option<String>,
    store: State<'_, MessageStore>,
) -> Result<ListWritten, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    off_thread(move || {
        let label = super::fileio::charset_for_save_blocking(list.text(), charset.as_deref(), source.as_deref());
        save_messages(&list, &query, &path, &label, tab_file.as_deref())
    })
    .await?
}

/// The rows `query` selects, with `columns`, written to `path` as CSV (see
/// `MessageList::csv`); nothing when `path` is the tab's own file
/// `tab_file` (see [`refuse_tab_file`]).
pub(crate) fn export_csv(
    list: &MessageList,
    query: &Query,
    columns: &[Column],
    labels: &CsvLabels,
    path: &str,
    tab_file: Option<&str>,
) -> Result<ListWritten, BridgeLabError> {
    refuse_tab_file(path, tab_file)?;
    let (csv, rows) = list.csv(query, columns, labels);
    write_file(path, csv.as_bytes())?;
    Ok(ListWritten { path: path.to_string(), rows, bytes: csv.len() as u64 })
}

/// Export the rows `query` selects (the panel's filter and order), with
/// `columns` in their order, as CSV at `path` (see `MessageList::csv`).
/// `labels` are the headers and words in the user's language. `tab_file`
/// is the tab's own file, which is never written over.
#[tauri::command]
pub async fn list_export_csv(
    list_id: String,
    query: Query,
    columns: Vec<Column>,
    labels: CsvLabels,
    path: String,
    tab_file: Option<String>,
    store: State<'_, MessageStore>,
) -> Result<ListWritten, BridgeLabError> {
    let list = list_of(&store, &list_id)?;
    off_thread(move || export_csv(&list, &query, &columns, &labels, &path, tab_file.as_deref())).await?
}

/// The list of a text that the whole-text parse does not take (a log that
/// starts with a line of its own): what parse_message would have given it.
/// Null for a text of fewer than two messages.
#[tauri::command]
pub async fn list_build(
    content: String,
    charset: Option<String>,
    store: State<'_, MessageStore>,
) -> Result<Option<ListInfo>, BridgeLabError> {
    let list = off_thread(move || list_for(content.as_bytes(), charset.as_deref())).await?;
    // Only texts that start with a header get here (parse_message reads
    // the others one message at a time, and never refuses them).
    Ok(list.map(|l| store_list(&store, l, ListMode::Whole)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "MSH|^~\\&|A|B|C|D|20260302||ADT^A01|1|P|2.5\rPID|1\rMSH|^~\\&|A|B|C|D|20260302||ADT^A08|2|P|2.5\rPID|2\r";

    #[test]
    fn a_list_only_for_two_messages_or_more() {
        assert!(list_for(TWO.as_bytes(), None).is_some());
        assert!(list_for(&TWO.as_bytes()[..TWO.find("\rMSH").unwrap()], None).is_none());
        assert!(list_for(b"", None).is_none());
        let store = MessageStore::new();
        let info = store_list(&store, list_for(TWO.as_bytes(), Some("UTF-8")).unwrap(), ListMode::Whole);
        assert_eq!((info.count, info.envelopes, info.text_rows, info.has_log, info.mode), (2, 0, 0, false, ListMode::Whole));
        assert_eq!(serde_json::to_value(&info).unwrap()["mode"], "whole");
        assert_eq!(store.get_list(&info.id).map(|l| l.len()), Some(2));
    }

    /// The rows the panel draws: the list answers in JSON the frontend
    /// reads, a tagged row per message, envelope or text.
    #[test]
    fn pages_serialise_as_the_panel_reads_them() {
        let text = format!("FHS|^~\\&|LAB\rlog line\r{TWO}BTS|2\r");
        let list = list_for(text.as_bytes(), None).unwrap();
        let page = list.page(&Query::default(), &[Column::Number, Column::Type], 0, 10).unwrap();
        let json = serde_json::to_value(&page).unwrap();
        assert_eq!(json["total"], 4);
        assert_eq!(json["messages"], 2);
        let rows = json["rows"].as_array().unwrap();
        assert_eq!(rows[0]["kind"], "envelope");
        assert_eq!(rows[0]["envelope"], "fhs");
        assert_eq!(rows[1]["kind"], "message");
        assert_eq!(rows[1]["index"], 0);
        assert_eq!(rows[1]["cells"][1]["value"], "ADT^A01");
        assert_eq!(rows[3]["envelope"], "bts");
        assert_eq!(rows[3]["count"], "2");
        assert_eq!(json["names"], serde_json::json!(["", ""]));
    }

    /// A folder of its own for a test's files, emptied first.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bl-list-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The messages shown are saved in the charset the tab would be saved
    /// in, and read back as they were: a Latin-1 file stays Latin-1, one
    /// that declares 8859/1 is written in it, a UTF-16 one in UTF-16.
    #[test]
    fn saved_messages_are_written_in_the_tabs_charset_and_read_back() {
        use crate::commands::fileio::charset_for_save_blocking as save_charset;
        use crate::parser::hl7::charset::decode_input;
        let dir = scratch("charset");
        let path = dir.join("out.hl7");
        let out = path.to_str().unwrap();
        let text = "MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\rPID|1||1||MÜLLER^JÜRGEN\rMSH|^~\\&|A|B|C|D|1||ADT^A08|2|P|2.5\rPID|1||2||GARCÍA^JOSÉ\r";
        let list = list_for(text.as_bytes(), Some("windows-1252")).unwrap();
        let q: Query = serde_json::from_value(serde_json::json!({ "conditions": [{ "path": "PID-3", "op": "eq", "value": "2" }] })).unwrap();
        // The tab's file was Latin-1, as Save As would write it.
        let label = save_charset(list.text(), Some("windows-1252"), None);
        let written = save_messages(&list, &q, out, &label, None).unwrap();
        assert_eq!((written.rows, written.bytes), (1, std::fs::metadata(&path).unwrap().len()));
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.windows(6).any(|w| w == b"GARC\xCDA"), "Latin-1 bytes");
        let decoded = decode_input(&bytes);
        assert_eq!(decoded.text, "MSH|^~\\&|A|B|C|D|1||ADT^A08|2|P|2.5\rPID|1||2||GARCÍA^JOSÉ\r");
        assert_eq!(decoded.charset.as_deref(), Some("windows-1252"));

        // UTF-8 (the tab's file was UTF-8: no charset), and UTF-16 with its
        // byte-order mark.
        for (charset, utf16) in [(None, false), (Some("UTF-16LE"), true)] {
            let label = save_charset(list.text(), charset, None);
            save_messages(&list, &Query::default(), out, &label, None).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(bytes.starts_with(b"\xFF\xFE"), utf16, "{charset:?}");
            assert_eq!(decode_input(&bytes).text, text, "{charset:?}");
        }

        // A text that declares its charset in MSH-18 is written in it, as
        // Save writes it.
        let declared = text.replace("|2.5\r", "|2.5|||||ITA|8859/1\r");
        let list = list_for(declared.as_bytes(), None).unwrap();
        assert_eq!(save_charset(list.text(), None, None), "ISO-8859-1");
        // A tab that does not know its file's charset (restored with its
        // edits) takes it from its own file.
        let source = dir.join("source.hl7");
        std::fs::write(&source, b"MSH|^~\\&|A\rPID|1||1||M\xfcller\r").unwrap();
        let list = list_for(text.as_bytes(), None).unwrap();
        assert_eq!(save_charset(list.text(), None, source.to_str()), "windows-1252");

        // Nothing shown, nothing written: the file there stays.
        std::fs::write(&path, b"kept").unwrap();
        let none: Query = serde_json::from_value(serde_json::json!({ "text": "nowhere" })).unwrap();
        assert_eq!(save_messages(&list, &none, out, "", None).unwrap().rows, 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"kept");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `to` as a path relative to the current folder, through `..`.
    #[cfg(unix)]
    fn relative(to: &std::path::Path) -> String {
        let ups = std::env::current_dir().unwrap().components().count() - 1;
        let rest = to.strip_prefix("/").unwrap_or(to);
        format!("{}{}", "../".repeat(ups), rest.display())
    }

    /// The tab's own file is never written over, under whatever name it is
    /// chosen: the writes resolve symbolic links and write through hard
    /// links, so the messages a filter hides would be gone from it (or the
    /// file replaced by CSV) while the tab still shows it whole. Another
    /// file, even of the same name, is written.
    #[cfg(unix)]
    #[test]
    fn the_tabs_own_file_is_not_written_over_under_any_name() {
        use std::os::unix::fs::symlink;
        let dir = scratch("own-file");
        let source = dir.join("source.hl7");
        std::fs::write(&source, TWO).unwrap();
        let src = source.to_str().unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();
        // A link to the tab's file, and the real file of a tab opened
        // through a link.
        let link = dir.join("link.hl7");
        symlink(&source, &link).unwrap();
        let real = dir.join("real.hl7");
        std::fs::write(&real, TWO).unwrap();
        let opened_as = dir.join("opened-as.hl7");
        symlink(&real, &opened_as).unwrap();
        let hard = dir.join("hard.hl7");
        std::fs::hard_link(&source, &hard).unwrap();
        let list = list_for(TWO.as_bytes(), None).unwrap();
        let a08: Query = serde_json::from_value(serde_json::json!({ "text": "A08" })).unwrap();
        let columns = [Column::Number, Column::Type];
        let labels = CsvLabels::default();
        let dotted = dir.join("sub").join("..").join("source.hl7");
        let refused = [
            (link.to_str().unwrap().to_string(), src),
            (real.to_str().unwrap().to_string(), opened_as.to_str().unwrap()),
            (hard.to_str().unwrap().to_string(), src),
            (dotted.to_str().unwrap().to_string(), src),
            (relative(&source), src),
            (src.to_string(), src),
        ];
        for (path, tab_file) in &refused {
            let err = save_messages(&list, &a08, path, "", Some(tab_file)).unwrap_err();
            assert!(matches!(err, BridgeLabError::OverSourceFile(_)), "{path}: {err}");
            let err = export_csv(&list, &a08, &columns, &labels, path, Some(tab_file)).unwrap_err();
            assert!(matches!(err, BridgeLabError::OverSourceFile(_)), "{path}: {err}");
        }
        assert_eq!(std::fs::read_to_string(&source).unwrap(), TWO, "the tab's file keeps every message");
        assert_eq!(std::fs::read_to_string(&real).unwrap(), TWO);
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());

        // The frontend tells the refusal by its text (isOverTabFile).
        let err = save_messages(&list, &a08, link.to_str().unwrap(), "", Some(src)).unwrap_err();
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json, format!("Not written over the file the text was read from: {}", link.display()));

        // A file of the same name in another folder is another file, and
        // so is a new one; without a file of its own, any file is written.
        let elsewhere = dir.join("sub").join("source.hl7");
        std::fs::write(&elsewhere, "old").unwrap();
        let written = save_messages(&list, &a08, elsewhere.to_str().unwrap(), "", Some(src)).unwrap();
        assert_eq!(written.rows, 1);
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "MSH|^~\\&|A|B|C|D|20260302||ADT^A08|2|P|2.5\rPID|2\r");
        let csv = dir.join("sub").join("list.csv");
        assert_eq!(export_csv(&list, &a08, &columns, &labels, csv.to_str().unwrap(), Some(src)).unwrap().rows, 1);
        assert!(std::fs::read_to_string(&csv).unwrap().contains("ADT^A08"));
        let none = save_messages(&list, &a08, link.to_str().unwrap(), "", None).unwrap();
        assert_eq!(none.rows, 1);
        assert_eq!(std::fs::read_to_string(&source).unwrap(), "MSH|^~\\&|A|B|C|D|20260302||ADT^A08|2|P|2.5\rPID|2\r");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The tab's file is gone (deleted since it was opened): a new file of
    /// its name, spelled another way, is still the tab's file.
    #[test]
    fn the_tabs_file_gone_is_still_its_name() {
        let dir = scratch("own-gone");
        std::fs::create_dir(dir.join("sub")).unwrap();
        let source = dir.join("gone.hl7");
        let list = list_for(TWO.as_bytes(), None).unwrap();
        let dotted = dir.join("sub").join("..").join("gone.hl7");
        let err = save_messages(&list, &Query::default(), dotted.to_str().unwrap(), "", source.to_str()).unwrap_err();
        assert!(matches!(err, BridgeLabError::OverSourceFile(_)), "{err}");
        assert!(!source.exists());
        let other = dir.join("sub").join("gone.hl7");
        assert_eq!(save_messages(&list, &Query::default(), other.to_str().unwrap(), "", source.to_str()).unwrap().rows, 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A log read one message at a time (it does not start with a header)
    /// saves and exports from its list like any other: the messages alone,
    /// the rows with their log lines.
    #[test]
    fn a_log_read_one_message_at_a_time_saves_and_exports_its_messages() {
        use super::super::parser::parse_hl7;
        let log = "2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:\n\
MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|9001|P|2.5\n\
PID|1||12345^^^OSP^MR||ROSSI^MARIO||19800101|M\n\
2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA\n\
2026-03-02 10:15:04,010 INFO  [ADT_IN] Received: MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|9002|P|2.5\n\
PID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F\n";
        let store = MessageStore::new();
        let result = parse_hl7(log.as_bytes().to_vec(), Some("UTF-8"), Some(0)).unwrap().store(&store);
        let info = result.list.expect("a list");
        assert_eq!(info.mode, ListMode::Current);
        let list = store.get_list(&info.id).unwrap();
        let dir = scratch("current");
        let out = dir.join("messages.hl7");
        let written = save_messages(&list, &Query::default(), out.to_str().unwrap(), "", None).unwrap();
        assert_eq!(written.rows, 2);
        assert_eq!(
            std::fs::read_to_string(&out).unwrap(),
            "MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|9001|P|2.5\nPID|1||12345^^^OSP^MR||ROSSI^MARIO||19800101|M\n\
MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|9002|P|2.5\nPID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F\n"
        );
        let (csv, rows) = list.csv(&Query::default(), &[Column::Number, Column::ControlId, Column::Log], &CsvLabels::default());
        assert_eq!(rows, 3, "two messages and the text row between them");
        assert_eq!(
            csv,
            "\u{FEFF}\"#\",\"Control ID\",\"Log line\"\n\
\"1\",\"9001\",\"2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:\"\n\
\"2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA\",\"\",\"\"\n\
\"2\",\"9002\",\"2026-03-02 10:15:04,010 INFO  [ADT_IN] Received:\"\n"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The panel sends a query as JSON (conditions, All or Any, an order by
    /// a column or a field) and reads back a cell's condition the same way.
    #[test]
    fn queries_and_conditions_cross_as_the_panel_writes_them() {
        let list = list_for(TWO.as_bytes(), None).unwrap();
        let query: Query = serde_json::from_value(serde_json::json!({
            "text": "",
            "conditions": [
                { "path": "msh-9.2", "op": "eq", "value": "a08", "case_sensitive": false },
                { "path": "PID-1", "op": "in", "value": "1, 2", "case_sensitive": true }
            ],
            "any": false,
            "sort": { "column": "MSH-10", "descending": true }
        }))
        .unwrap();
        let page = list.page(&query, &[Column::ControlId, "PID-1".parse().unwrap()], 0, 10).unwrap();
        assert_eq!(page.total, 1);
        let json = serde_json::to_value(&page).unwrap();
        assert_eq!(json["rows"][0]["cells"][0]["value"], "2");
        assert_eq!(json["names"][1], "Set ID - PID");
        let condition = list.cell_condition(1, &Column::Type).unwrap();
        assert_eq!(
            serde_json::to_value(&condition).unwrap(),
            serde_json::json!({ "path": "MSH-9", "op": "startsWith", "value": "ADT^A08", "case_sensitive": false })
        );
        assert_eq!(serde_json::to_value(list.cell_condition(1, &Column::Line)).unwrap(), serde_json::Value::Null);
    }
}
