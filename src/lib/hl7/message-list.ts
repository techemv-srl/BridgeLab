/**
 * The message list's arithmetic, without the window: which message a line
 * of the editor is in, which pages of rows a scroll needs, where the
 * keyboard moves, what a list row shows. The panel and its store use it.
 */
import type { ListColumn, ListCondition, ListOp, ListQuery, ListSort, SummaryColumn } from '#lib/ipc/message-list.ts';
import type { ListInfo, MessageFocus } from '#lib/types/hl7.ts';
import { formatHl7Date } from '#lib/hl7/interpretation.ts';
import { ASK_ABOVE_BYTES } from '#lib/large-content.ts';

/** Rows asked of the backend at a time (as the validation panel draws
 *  its issues). */
export const LIST_PAGE = 200;

/** After this pause in moving through the rows with the keyboard, the
 *  editor follows the row. */
export const FOLLOW_MS = 150;

/** After this pause in typing, the search runs. */
export const SEARCH_MS = 250;

// --- Columns ------------------------------------------------------------------

/** The summary columns the panel shows unless told otherwise, left to right. */
export const DEFAULT_COLUMNS: readonly SummaryColumn[] = ['number', 'line', 'date', 'type', 'control', 'sender', 'patientId', 'patient', 'log', 'problems'];

/** Every summary column, in the order the Columns menu offers them: the
 *  default ones, then receiver, version and segment count. */
export const SUMMARY_COLUMNS: readonly SummaryColumn[] = [...DEFAULT_COLUMNS, 'receiver', 'version', 'segments'];

/** Where a summary column goes back to when shown again: beside the
 *  columns it belongs with (receiver after sender, version and segment
 *  count after the patient). */
export const SUMMARY_PLACE: readonly SummaryColumn[] = [
	'number', 'line', 'date', 'type', 'control', 'sender', 'receiver', 'patientId', 'patient', 'version', 'segments', 'log', 'problems',
];

/** Width of each summary column, in pixels, until the user drags it. */
export const COLUMN_WIDTH: Readonly<Record<SummaryColumn, number>> = {
	number: 52,
	line: 52,
	date: 150,
	type: 92,
	control: 116,
	sender: 150,
	patientId: 104,
	patient: 170,
	log: 220,
	problems: 28,
	receiver: 150,
	version: 64,
	segments: 76,
};

/** Width of a field column until the user drags it. */
export const FIELD_COLUMN_WIDTH = 140;
/** A column is never dragged narrower or wider than this. */
export const MIN_COLUMN_WIDTH = 28;
export const MAX_COLUMN_WIDTH = 800;

/** A column of the panel, as remembered: which one, and the width the
 *  user gave it, if any. */
export interface LayoutColumn {
	id: ListColumn;
	width?: number;
}

/** The columns the panel shows, in order, with their widths: remembered
 *  across files and restarts (the `message_list_columns` preference). */
export type ColumnLayout = LayoutColumn[];

export function isSummaryColumn(id: string): id is SummaryColumn {
	return (SUMMARY_COLUMNS as readonly string[]).includes(id);
}

export function defaultLayout(): ColumnLayout {
	return DEFAULT_COLUMNS.map((id) => ({ id }));
}

/** A width the panel can use. */
export function clampWidth(width: number): number {
	return Math.round(Math.min(MAX_COLUMN_WIDTH, Math.max(MIN_COLUMN_WIDTH, width)));
}

/**
 * The layout a saved preference describes; the default one for none, or
 * for one that cannot be read. Unknown columns, field paths that are none,
 * columns named twice and widths out of bounds are dropped, and `#` is
 * always there, first unless moved.
 */
export function readLayout(saved: string | null | undefined): ColumnLayout {
	if (!saved) return defaultLayout();
	let raw: unknown;
	try {
		raw = JSON.parse(saved);
	} catch {
		return defaultLayout();
	}
	if (!Array.isArray(raw)) return defaultLayout();
	const out: ColumnLayout = [];
	for (const item of raw) {
		const rawId = typeof item === 'string' ? item : (item as { id?: unknown })?.id;
		if (typeof rawId !== 'string') continue;
		const id = isSummaryColumn(rawId) ? rawId : normalisePath(rawId);
		if (!id || out.some((c) => c.id === id)) continue;
		const width = (item as { width?: unknown })?.width;
		out.push(typeof width === 'number' && Number.isFinite(width) ? { id, width: clampWidth(width) } : { id });
	}
	if (!out.some((c) => c.id === 'number')) out.unshift({ id: 'number' });
	return out;
}

/** The preference's value for `layout`. */
export function writeLayout(layout: ColumnLayout): string {
	return JSON.stringify(layout.map((c) => (c.width === undefined ? { id: c.id } : { id: c.id, width: c.width })));
}

/** The columns `layout` shows for a text: the log line only when the text
 *  has one. */
export function shownColumns(layout: ColumnLayout, hasLog: boolean): ListColumn[] {
	return layout.map((c) => c.id).filter((id) => id !== 'log' || hasLog);
}

/** The columns the panel shows by default, left to right: the log line
 *  only when the text has one. */
export function defaultColumns(hasLog: boolean): ListColumn[] {
	return shownColumns(defaultLayout(), hasLog);
}

/** A column's width in `layout`: the one the user gave it, or its own. */
export function columnWidth(layout: ColumnLayout, id: ListColumn): number {
	const width = layout.find((c) => c.id === id)?.width;
	if (width !== undefined) return width;
	return isSummaryColumn(id) ? COLUMN_WIDTH[id] : FIELD_COLUMN_WIDTH;
}

/** Whether a cell of `column` holds a field "Filter by this value" can
 *  filter on (not the number, line, segment count, flags or log line). */
export function filterableColumn(column: ListColumn): boolean {
	return !['number', 'line', 'segments', 'problems', 'log'].includes(column);
}

/**
 * The order after a click on a column's header: by that column, ascending,
 * then descending at the next click. A click on `#` goes back to the
 * order of the file (null), or from it to the reverse.
 */
export function nextSort(sort: ListSort | null, column: ListColumn): ListSort | null {
	if (column === 'number') return sort === null ? { column, descending: true } : null;
	if (sort?.column === column) return { column, descending: !sort.descending };
	return { column, descending: false };
}

// --- Filters ------------------------------------------------------------------

/** The operators, in the order the condition's menu offers them. */
export const OPS: readonly ListOp[] = ['eq', 'ne', 'contains', 'notContains', 'startsWith', 'in', 'empty', 'notEmpty', 'gt', 'ge', 'lt', 'le'];

/** Each operator as the text form writes it. */
const SYMBOL: Readonly<Record<ListOp, string>> = {
	eq: '=', empty: '=', ne: '!=', notEmpty: '!=', contains: '~', notContains: '!~', startsWith: '^=', in: 'in',
	gt: '>', ge: '>=', lt: '<', le: '<=',
};

/** How the text form says that capitals count: between the field and the
 *  operator (`PID-5.1 [Aa] = ROSSI`), as the backend reads it. */
export const CASE_FLAG = '[Aa]';

/** Whether `op` compares with a value (all but "is empty", "is not empty"). */
export function opTakesValue(op: ListOp): boolean {
	return op !== 'empty' && op !== 'notEmpty';
}

/** Fields offered while typing a condition's or a column's field, besides
 *  the columns the user added. */
export const FIELD_SUGGESTIONS: readonly string[] = [
	'MSH-3', 'MSH-4', 'MSH-5', 'MSH-6', 'MSH-7', 'MSH-9', 'MSH-9.1', 'MSH-9.2', 'MSH-10', 'MSH-12',
	'EVN-1', 'PID-3', 'PID-3.1', 'PID-5', 'PID-5.1', 'PID-7', 'PID-8', 'PID-18',
	'PV1-2', 'PV1-3', 'PV1-19', 'ORC-2', 'ORC-3', 'OBR-4', 'OBR-7', 'OBX-2', 'OBX-3', 'OBX-5', 'OBX-8', 'OBX-11',
];

/**
 * A field path written the way the backend writes it (`pid-3(2).1` →
 * `PID-3(2).1`); null when `text` is not one. The rule is the backend's:
 * `SEG-field[(repetition)][.component[.subcomponent]]`, a segment of a
 * letter and two letters or digits, every number from 1.
 */
export function normalisePath(text: string): string | null {
	const m = /^([A-Za-z][A-Za-z0-9]{2})-(\d+)(?:\((\d+)\))?(?:\.(\d+)(?:\.(\d+))?)?$/.exec(text.trim());
	if (!m) return null;
	const [field, repetition, component, subcomponent] = [m[2], m[3], m[4], m[5]].map((n) => (n === undefined ? undefined : Number(n)));
	if ([field, repetition, component, subcomponent].some((n) => n !== undefined && (n < 1 || n > 0xffffffff))) return null;
	let out = `${m[1].toUpperCase()}-${field}`;
	if (repetition !== undefined) out += `(${repetition})`;
	if (component !== undefined) out += `.${component}`;
	if (subcomponent !== undefined) out += `.${subcomponent}`;
	return out;
}

/**
 * A condition's canonical text form, as the backend writes it (and reads
 * it back): `PID-8 = F`, `MSH-9 ^= ORU`, `PID-19 = ""`. An empty value, or
 * one with blanks at either end or starting with a quote, is quoted, a
 * quote inside doubled; capitals that count put `[Aa]` after the field.
 */
export function conditionText(c: ListCondition): string {
	const value = opTakesValue(c.op) ? c.value : '';
	const head = `${c.path}${c.case_sensitive ? ` ${CASE_FLAG}` : ''} ${SYMBOL[c.op]}`;
	const quoted = value === '' || value.startsWith('"') || value.trim() !== value;
	return quoted ? `${head} "${value.replaceAll('"', '""')}"` : `${head} ${value}`;
}

/** The text form of a filter: its conditions joined by "and" (all of them
 *  must hold) or "or" (any of them). The backend writes the same under a
 *  CSV export of the list (Query::filter_text): both are checked against
 *  the cases in src-tauri/tests/fixtures/message-list-filter-text.json. */
export function filterText(conditions: readonly ListCondition[], any: boolean): string {
	return conditions.map(conditionText).join(any ? ' or ' : ' and ');
}

/** A condition being written in the panel: its field and value as typed. */
export interface DraftCondition extends ListCondition {
	/** Tells the rows of the form apart. */
	id: number;
}

/**
 * What keeps a condition being written from filtering: `incomplete` (no
 * field or no value yet: it waits, quietly), `path` (the field is not a
 * field path), `values` ("is one of" with no value between the commas).
 * Null for a condition that filters.
 */
export function conditionProblem(c: ListCondition): 'incomplete' | 'path' | 'values' | null {
	if (!c.path.trim()) return 'incomplete';
	if (!normalisePath(c.path)) return 'path';
	if (!opTakesValue(c.op)) return null;
	if (!c.value.trim()) return 'incomplete';
	if (c.op === 'in' && !c.value.split(',').some((v) => v.trim())) return 'values';
	return null;
}

/** A number as HL7 writes one (NM): a sign, digits, a decimal point. */
function isNumber(s: string): boolean {
	return /^[+-]?(\d+\.?\d*|\.\d+)$/.test(s.trim());
}

/** A date or time as the backend reads a value searched: HL7 digits (a
 *  fraction, a zone), or the ISO forms people type. */
function isDate(s: string): boolean {
	const t = s.trim();
	return /^\d+(\.\d*)?([+-]\d{4})?$/.test(t)
		|| /^\d{4}-\d{2}(-\d{2}([T ]\d{2}(:\d{2}(:\d{2}(\.\d+)?)?)?)?)?(Z|[+-]\d{2}(:?\d{2})?)?$/.test(t);
}

/** Whether a range operator (`>`, `<`…) with `value` compares text: it is
 *  neither a number nor a date, so dates and numbers never fall in it. */
export function rangeComparesText(op: ListOp, value: string): boolean {
	return ['gt', 'ge', 'lt', 'le'].includes(op) && value.trim() !== '' && !isNumber(value) && !isDate(value);
}

/** The condition a draft filters with, as the backend reads it; null while
 *  it cannot filter (see conditionProblem). */
export function appliedCondition(c: ListCondition): ListCondition | null {
	if (conditionProblem(c) !== null) return null;
	const path = normalisePath(c.path)!;
	return opTakesValue(c.op)
		? { path, op: c.op, value: c.value, case_sensitive: c.case_sensitive }
		: { path, op: c.op, value: '', case_sensitive: false };
}

/** Whether two conditions filter alike. */
export function sameCondition(a: ListCondition, b: ListCondition): boolean {
	return conditionText(a) === conditionText(b);
}

/** A key that is equal for two queries exactly when they select the same
 *  rows in the same order. */
export function queryKey(q: ListQuery): string {
	return JSON.stringify([q.text, q.conditions.map(conditionText), q.any, q.sort?.column ?? null, q.sort?.descending ?? false]);
}

/** Whether a query leaves messages out (search or conditions): the panel
 *  counts "N of M" then. */
export function isFiltered(q: ListQuery): boolean {
	return q.text !== '' || q.conditions.length > 0;
}

/** Whether a query shows only messages: filtered, or in another order
 *  than the file's. Envelopes and text rows are hidden then. */
export function hidesOtherRows(q: ListQuery): boolean {
	return isFiltered(q) || (q.sort !== null && !(q.sort.column === 'number' && !q.sort.descending));
}

/**
 * The message whose lines include `line` (0-based), given the first and
 * last line of every message in file order; null on a line between
 * messages (log text, an envelope) or past the last one.
 */
export function messageAtLine(starts: ArrayLike<number>, ends: ArrayLike<number>, line: number): number | null {
	// The last message that starts on or before the line.
	let lo = 0;
	let hi = starts.length;
	while (lo < hi) {
		const mid = (lo + hi) >>> 1;
		if (starts[mid] <= line) lo = mid + 1;
		else hi = mid;
	}
	const i = lo - 1;
	return i >= 0 && ends[i] >= line ? i : null;
}

/** The pages (of `size` rows) holding rows `start..end` of `total`. */
export function pagesFor(start: number, end: number, size: number, total: number): number[] {
	const last = Math.min(end, total) - 1;
	if (last < start || start < 0) return [];
	const out: number[] = [];
	for (let p = Math.floor(start / size); p <= Math.floor(last / size); p++) out.push(p);
	return out;
}

/**
 * The row a key moves the selection to, in a list of `total` rows of
 * which `page` fit in view; null for a key that does not move it. With no
 * row selected yet, every key starts from the first.
 */
export function keyTarget(key: string, current: number | null, total: number, page: number): number | null {
	if (total === 0) return null;
	const at = current ?? -1;
	const step = Math.max(1, page - 1);
	switch (key) {
		case 'ArrowDown': return Math.min(total - 1, at + 1);
		case 'ArrowUp': return current === null ? 0 : Math.max(0, at - 1);
		case 'Home': return 0;
		case 'End': return total - 1;
		case 'PageDown': return Math.min(total - 1, Math.max(0, at) + step);
		case 'PageUp': return Math.max(0, at - step);
		default: return null;
	}
}

/**
 * The charset to give the backend with a tab's text, for the list to
 * compare each message's MSH-18 with: the one its file was decoded with
 * (`null` on the tab: UTF-8). A tab that did not come from reading a file
 * (pasted, generated, restored with its edits) has none: the backend then
 * takes the one the first header declares.
 */
export function decodedAs(tab: { charset?: string | null } | null | undefined): string | null {
	if (!tab || tab.charset === undefined) return null;
	return tab.charset ?? 'UTF-8';
}

/** A date cell: MSH-7 the readable way; anything that is not a date as
 *  written. */
export function dateCell(raw: string): string {
	return raw ? formatHl7Date(raw) : '';
}

/** "file.hl7 · #12 ORU^R01": the name of the tab a message opens in. */
export function messageTabParams(tabLabel: string, index: number, type: string): { name: string; number: number; type: string } {
	return { name: tabLabel, number: index + 1, type: type.trim() };
}

// --- A text read one message at a time --------------------------------------

/** Whether the rest of the app reads a tab's text one message at a time
 *  (its list's mode is `current`): the tree, the panels, validation and
 *  the tools follow the message at the caret, not the whole text. */
export function readsOneAtATime(tab: { messageList?: ListInfo | null } | null | undefined): boolean {
	return tab?.messageList?.mode === 'current';
}

/**
 * The line (0-based) a parse of a text read one message at a time is asked
 * to describe the message of: the caret's, when it is in a message (or
 * that is not known); on a line between messages the current message's,
 * which stays current there, as it does when the caret moves (see the
 * store's `cursorAt`).
 */
export function focusLine(caret: number, focus: MessageFocus | null | undefined, caretInMessage: boolean | null): number {
	return caretInMessage === false && focus ? focus.line : caret;
}

/**
 * The message View → Next/Previous message goes to, from the caret on line
 * `caret` (0-based): the one after (`1`) or before (`-1`) the caret's own.
 * From a line between messages: the one after or before `current`, the
 * current message of a text read one message at a time (which stays
 * current there: the one the status bar names); otherwise the first that
 * starts after the line or the last that ends before it. Null past either
 * end.
 */
export function stepTarget(step: 1 | -1, caret: number, starts: ArrayLike<number>, ends: ArrayLike<number>, current: number | null = null): number | null {
	const n = starts.length;
	const at = messageAtLine(starts, ends, caret) ?? current;
	let target: number;
	if (at !== null) {
		target = at + step;
	} else {
		// Messages that start on or before the caret: all end before it.
		let lo = 0;
		let hi = n;
		while (lo < hi) {
			const mid = (lo + hi) >>> 1;
			if (starts[mid] <= caret) lo = mid + 1;
			else hi = mid;
		}
		target = step > 0 ? lo : lo - 1;
	}
	return target >= 0 && target < n ? target : null;
}

/** The editor lines (from 1) of the current message, for its mark in the
 *  margin. */
export function messageRange(focus: MessageFocus | null | undefined): { start: number; end: number } | null {
	return focus ? { start: focus.line + 1, end: focus.last_line + 1 } : null;
}

/** The automatic parse of a text over 16 MB waits at least this long after
 *  the last key: each parse sends the whole text to the backend again. */
export const LARGE_TEXT_PARSE_DELAY_MS = 2000;

/**
 * How long after the last key the automatic parse of a tab's text runs,
 * given the delay set in Settings → Parser. Asked at every key, so the
 * size is not counted: `length` is the text's length (UTF-16 units, never
 * more than its UTF-8 bytes) and `parsedBytes` the size of the text as last
 * parsed (ParseResult.file_size_bytes), which counts its bytes.
 */
export function autoParseDelay(length: number, parsedBytes: number | undefined, delay: number): number {
	if (Math.max(length, parsedBytes ?? 0) <= ASK_ABOVE_BYTES) return delay;
	return Math.max(delay, LARGE_TEXT_PARSE_DELAY_MS);
}
