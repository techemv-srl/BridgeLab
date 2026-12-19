import { invoke } from '@tauri-apps/api/core';
import type { ListInfo, ParseResult } from '#lib/types/hl7.ts';
import { trackMessage } from '#lib/stores/message-gc.ts';

/** A column of the list the backend names: the summary columns. */
export type SummaryColumn =
	| 'number'
	| 'line'
	| 'date'
	| 'type'
	| 'control'
	| 'sender'
	| 'patientId'
	| 'patient'
	| 'log'
	| 'problems'
	| 'receiver'
	| 'version'
	| 'segments';

/** A column of the list: a summary column, or a field path the user added
 *  (`OBR-4.2`, upper case as normalisePath writes it). */
export type ListColumn = SummaryColumn | (string & {});

/** How a condition compares a field with its value. */
export type ListOp =
	| 'eq' | 'ne' | 'contains' | 'notContains' | 'startsWith' | 'in'
	| 'empty' | 'notEmpty' | 'gt' | 'ge' | 'lt' | 'le';

/** One condition, as the backend reads it: `PID-8 = F`. */
export interface ListCondition {
	/** A field path: `PID-8`, `PID-3(2).1`, `PID-5.1.1`. */
	path: string;
	op: ListOp;
	value: string;
	/** Capitals count (the Aa button). */
	case_sensitive: boolean;
}

/** An order for the rows; file order when null. */
export interface ListSort {
	column: ListColumn;
	descending: boolean;
}

/** A cell: the value as it reads (escapes resolved), cut when long. */
export interface ListCell {
	value: string;
	/** Further values a field-path column found ("+N"). */
	more: number;
	/** The value was longer and has been cut. */
	cut: boolean;
}

/** Bits of a message row's `flags`. */
export const LIST_FLAGS = {
	/** The MSH declares delimiters the parser refuses. */
	badHeader: 1,
	/** MSH-18 names another charset than the text was read in. */
	otherCharset: 2,
	/** The log text is on the MSH line, before the header. */
	logPrefix: 4,
} as const;

export interface ListMessageRow {
	kind: 'message';
	/** The list the row was read from (set by the panel's store). */
	list?: string;
	/** The columns its cells are of, in order (set by the panel's store):
	 *  a row read before the columns changed still shows its own. */
	columns?: ListColumn[];
	/** Index among the list's messages, from 0: the number shown is one more. */
	index: number;
	/** 0-based lines of its MSH and its last segment. */
	line: number;
	last_line: number;
	/** Column (from 0) and length of the MSH segment on its line, in the
	 *  editor's units. */
	col: number;
	width: number;
	/** The MSH's segment in the whole-text parse: the tree node `seg{N}`. */
	seg_ordinal: number;
	flags: number;
	/** One per column asked for. */
	cells: ListCell[];
	/** PID-5(1) as written, when the patient column was asked for. */
	name?: string;
	/** What MSH-18 declares, for a message flagged for it. */
	charset?: string;
	/** Why the header cannot be read. */
	bad_header?: string;
}

export interface ListEnvelopeRow {
	kind: 'envelope';
	/** The list the row was read from (set by the panel's store). */
	list?: string;
	other: number;
	envelope: 'fhs' | 'bhs' | 'bts' | 'fts';
	line: number;
	/** FHS-7 / BHS-7 */
	date: string;
	/** BHS-11 */
	batch_id: string;
	/** BTS-1 / FTS-1: the message count the trailer declares. */
	count: string;
}

export interface ListTextRow {
	kind: 'text';
	/** The list the row was read from (set by the panel's store). */
	list?: string;
	other: number;
	line: number;
	last_line: number;
	/** Lines that are not blank. */
	lines: number;
	preview: ListCell;
}

export type ListRow = ListMessageRow | ListEnvelopeRow | ListTextRow;

export interface ListPage {
	/** Rows in the whole view. */
	total: number;
	/** How many of them are messages. */
	messages: number;
	offset: number;
	rows: ListRow[];
	/** One per column asked for: the catalogue's name of a field column
	 *  ("Universal Service Identifier › Text"), empty for the others. */
	names?: string[];
}

/** What the list shows: the messages holding the free text (in the
 *  message or its log line, case ignored) and meeting all the conditions
 *  (any of them, with `any`), in the order asked. */
export interface ListQuery {
	text: string;
	conditions: ListCondition[];
	any: boolean;
	sort: ListSort | null;
}

/** Rows `offset..offset + limit` of the view `query` selects. */
export async function listQuery(listId: string, query: ListQuery, columns: ListColumn[], offset: number, limit: number): Promise<ListPage> {
	return invoke('list_query', { listId, query, columns, offset, limit });
}

/** The row of message `index` (from 0) in the view `query` selects; null
 *  when the view leaves it out. */
export async function listLocate(listId: string, query: ListQuery, index: number): Promise<number | null> {
	return invoke('list_locate', { listId, query, index });
}

/** The condition "Filter by this value" adds for message `index`'s cell in
 *  `column`; null for a column that is no field. */
export async function listCellCondition(listId: string, index: number, column: ListColumn): Promise<ListCondition | null> {
	return invoke('list_cell_condition', { listId, index, column });
}

/** Where each message is in the editor, in file order. */
export interface LineMap {
	/** 0-based lines of its MSH and of its last segment. */
	starts: number[];
	ends: number[];
	/** Column (from 0) of the M of its MSH on its first line. */
	cols: number[];
}

/** The first and last line (0-based) of every message, in file order. */
export async function listLineMap(listId: string): Promise<LineMap> {
	return invoke('list_line_map', { listId });
}

/** Message `index` (from 0) parsed alone, for a text read one message at a
 *  time: the result describes it, with where it is (`focus`), and carries
 *  no list (the list stays as it is). A message whose header cannot be
 *  read comes with `parse_error` and no message. */
export async function listParseMessage(listId: string, index: number): Promise<ParseResult> {
	const result = await invoke<ParseResult>('list_parse_message', { listId, index });
	trackMessage(result.message_id);
	return result;
}

/** Message `index` (from 0) as written: from its MSH to its last segment. */
export async function listMessageText(listId: string, index: number): Promise<string> {
	return invoke('list_message_text', { listId, index });
}

/** What a save of the messages shown, or an export of the rows, wrote. */
export interface ListWritten {
	path: string;
	/** Messages saved, or rows exported. A save of no message writes no file. */
	rows: number;
	bytes: number;
}

/** The words of the CSV in the user's language. */
export interface CsvLabels {
	/** One per column, in order: its header as the panel names it (a field
	 *  column's is its path and catalogue name, written by the backend). */
	titles: string[];
	/** The ⚠ column of a message whose header cannot be read; `{reason}`. */
	bad_header: string;
	/** The ⚠ column of a message that declares another charset; `{charset}`. */
	other_charset: string;
	/** The rows under the table that say what the list was filtered by. */
	filter: string;
	search: string;
}

/**
 * Save the messages `query` shows, in its order, to a new file at `path`:
 * each as written, without log text or batch envelopes, read from the
 * list's own text. In the charset the tab would be saved in: `charset`, the
 * one its file was read in (its MSH-18 first); `source`, the tab's file,
 * for a tab that does not know it. `tabFile`, the tab's own file, is never
 * written over, under whatever name `path` gives it (see isOverTabFile).
 */
export async function listSaveMessages(
	listId: string, query: ListQuery, path: string, charset: string | null, source: string | null, tabFile: string | null,
): Promise<ListWritten> {
	return invoke('list_save_messages', { listId, query, path, charset, source, tabFile });
}

/** Export the rows `query` selects, with `columns` in their order, as CSV
 *  at `path`, with the filter under them; never over `tabFile`, the tab's
 *  own file (see isOverTabFile). */
export async function listExportCsv(
	listId: string, query: ListQuery, columns: ListColumn[], labels: CsvLabels, path: string, tabFile: string | null,
): Promise<ListWritten> {
	return invoke('list_export_csv', { listId, query, columns, labels, path, tabFile });
}

/** How the backend's refusal to write over the tab's own file starts. */
const OVER_TAB_FILE = 'Not written over the file the text was read from: ';

/**
 * True when a save of the messages shown, or an export of the rows, was
 * refused because the file chosen is the tab's own: by another spelling of
 * its path, a symbolic link to it or from it, or a hard link to it. The
 * backend compares the files themselves, which a comparison of the paths
 * here cannot do.
 */
export function isOverTabFile(e: unknown): boolean {
	return String(e).includes(OVER_TAB_FILE);
}

/** The list of a text the whole-text parse refused; null for fewer than
 *  two messages. */
export async function listBuild(content: string, charset: string | null): Promise<ListInfo | null> {
	const info = await invoke<ListInfo | null>('list_build', { content, charset });
	trackMessage(info?.id);
	return info;
}

/** The backend dropped a request because a newer one for the same list
 *  came in: its answer is not wanted. */
export function isSuperseded(e: unknown): boolean {
	return String(e).includes('superseded');
}
