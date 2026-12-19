/** Tree node types matching Rust backend */
export type TreeNodeType = 'message' | 'segment' | 'field' | 'repetition' | 'component' | 'subcomponent';

/** Tree node from the backend */
export interface TreeNode {
	id: string;
	label: string;
	value_preview: string;
	node_type: TreeNodeType;
	depth: number;
	has_children: boolean;
	is_truncated: boolean;
	child_count: number;
	/** The code a coded element is matched against its HL7 table by — first
	 *  component, first repetition, split on the message's own delimiters
	 *  ("ADT" for MSH-9 = "ADT^A01"). Present whenever the element has a
	 *  table, listed in it or not. HL7 v2 only. */
	code?: string;
	/** Meaning of that code from its HL7 table ("Male" for PID-8 = M), when listed. */
	code_desc?: string;
	/** A row of the standard structure that is absent from the message
	 *  (Show Schema Fields): its value is the data type, not a value. */
	placeholder?: boolean;
}

/** Result from parse_message IPC command */
export interface ParseResult {
	message_id: string;
	message_type: string;
	format: string;
	version: string;
	truncated_text: string;
	/** The whole decoded file, set by open_file: what the tab holds and saves. */
	full_text?: string;
	tree_roots: TreeNode[];
	truncation_count: number;
	file_size_bytes: number;
	segment_count: number;
	/** Charset a non-UTF-8 file was decoded with; absent for UTF-8. */
	source_charset?: string;
	/** open_file: the file is not a message BridgeLab can parse, and why.
	 *  It opens as text; everything else in the result is empty. */
	parse_error?: string;
	/** With parse_error: the kind of problem (`missing_m`, `invalid_json`…),
	 *  which the dialog explains in the user's language with a hint. */
	parse_error_kind?: string;
	/** open_file: the file was not decoded as its MSH-18 says. `unsupported`:
	 *  BridgeLab cannot decode the declared charset (text and fields may be
	 *  wrong); `not_utf8`: UTF-8 declared, other bytes found. */
	charset_warning?: { kind: 'unsupported' | 'not_utf8'; declared: string };
	/** The text holds two messages or more: the list of them, kept in the
	 *  backend under its own id (see #lib/ipc/message-list). */
	list?: ListInfo;
	/** The text is read one message at a time (the list's mode is
	 *  `current`): the message the rest of the result describes. */
	focus?: MessageFocus;
}

/** The message of a text of several that a result describes, when the
 *  text is read one message at a time, and where it is in the editor. */
export interface MessageFocus {
	/** The message, from 0, in file order. */
	index: number;
	/** 0-based lines of its MSH and of its last segment. */
	line: number;
	last_line: number;
	/** Column (from 0, in the editor's units) of the M of its MSH on that
	 *  line: past a log prefix or an MLLP start byte. */
	col: number;
	/** The line of each segment, counted from `line` (blank lines are no
	 *  segment). */
	segment_lines: number[];
}

/** What a parse says of the list of messages in a text. */
export interface ListInfo {
	/** The list's id in the backend; released like a message id. */
	id: string;
	/** Messages; batch envelopes and text between messages not counted. */
	count: number;
	envelopes: number;
	text_rows: number;
	/** Some message came with a log line or prefix: the log column shows. */
	has_log: boolean;
	/** How the rest of the app (tree, panels, validation, tools) reads the
	 *  text. `whole`: as one message, as without a list. `current`: one
	 *  message at a time, the one at the caret or chosen in the list (a
	 *  text over 16 MB, or a log that does not start with a header). */
	mode: 'whole' | 'current';
}

/** Result from get_field_content IPC command */
export interface FieldContent {
	full_text: string;
	byte_length: number;
}

/** Result from save_file IPC command */
export interface SaveResult {
	path: string;
	bytes_written: number;
}
