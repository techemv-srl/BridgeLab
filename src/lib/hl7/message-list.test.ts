import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import {
	LARGE_TEXT_PARSE_DELAY_MS, appliedCondition, autoParseDelay, columnWidth, conditionProblem, conditionText, dateCell, decodedAs,
	defaultColumns, defaultLayout, filterText, filterableColumn, focusLine, hidesOtherRows, isFiltered, keyTarget, messageAtLine,
	messageRange, messageTabParams, nextSort, normalisePath, pagesFor, queryKey, rangeComparesText, readLayout, readsOneAtATime,
	shownColumns, stepTarget, writeLayout,
} from './message-list';
import type { ListCondition, ListQuery } from '#lib/ipc/message-list.ts';
import type { ListInfo, MessageFocus } from '#lib/types/hl7.ts';

describe('messageAtLine', () => {
	// Messages on lines 1-2, 4-6 and 7 (0-based); line 0 and 3 are log text.
	const starts = [1, 4, 7];
	const ends = [2, 6, 7];

	it('finds the message whose lines include the line', () => {
		expect([1, 2, 4, 5, 6, 7].map((l) => messageAtLine(starts, ends, l))).toEqual([0, 0, 1, 1, 1, 2]);
	});

	it('is null between messages, before the first and past the last', () => {
		expect([0, 3, 8, 100, -1].map((l) => messageAtLine(starts, ends, l))).toEqual([null, null, null, null, null]);
		expect(messageAtLine([], [], 0)).toBeNull();
	});

	it('takes thousands of messages without a linear scan', () => {
		const n = 50_000;
		const s = Array.from({ length: n }, (_, i) => i * 10);
		const e = s.map((x) => x + 7);
		expect(messageAtLine(s, e, 123_456)).toBe(12_345);
		expect(messageAtLine(s, e, 123_458)).toBeNull();
		expect(messageAtLine(s, e, 499_997)).toBe(n - 1);
	});
});

describe('pagesFor', () => {
	it('names the pages a range of rows falls in', () => {
		expect(pagesFor(0, 50, 200, 1000)).toEqual([0]);
		expect(pagesFor(180, 260, 200, 1000)).toEqual([0, 1]);
		expect(pagesFor(400, 400, 200, 1000)).toEqual([]);
	});

	it('stops at the last row', () => {
		expect(pagesFor(150, 900, 200, 230)).toEqual([0, 1]);
		expect(pagesFor(0, 10, 200, 0)).toEqual([]);
	});
});

describe('keyTarget', () => {
	it('moves by one, by a page and to either end', () => {
		expect(keyTarget('ArrowDown', 3, 100, 10)).toBe(4);
		expect(keyTarget('ArrowUp', 3, 100, 10)).toBe(2);
		expect(keyTarget('PageDown', 3, 100, 10)).toBe(12);
		expect(keyTarget('PageUp', 30, 100, 10)).toBe(21);
		expect(keyTarget('Home', 30, 100, 10)).toBe(0);
		expect(keyTarget('End', 30, 100, 10)).toBe(99);
	});

	it('stays within the list, and starts from the first row', () => {
		expect(keyTarget('ArrowDown', 99, 100, 10)).toBe(99);
		expect(keyTarget('ArrowUp', 0, 100, 10)).toBe(0);
		expect(keyTarget('PageDown', 95, 100, 10)).toBe(99);
		expect(keyTarget('ArrowDown', null, 100, 10)).toBe(0);
		expect(keyTarget('ArrowUp', null, 100, 10)).toBe(0);
		expect(keyTarget('ArrowDown', null, 0, 10)).toBeNull();
		expect(keyTarget('Enter', 3, 100, 10)).toBeNull();
	});
});

describe('defaultColumns', () => {
	it('shows the log column only for a text that has log lines', () => {
		expect(defaultColumns(true)).toEqual(['number', 'line', 'date', 'type', 'control', 'sender', 'patientId', 'patient', 'log', 'problems']);
		expect(defaultColumns(false)).not.toContain('log');
		expect(defaultColumns(false)).toHaveLength(9);
	});
});

describe('decodedAs', () => {
	it('names the charset a file tab was decoded with; UTF-8 for none; nothing for other tabs', () => {
		expect(decodedAs({ charset: 'windows-1252' })).toBe('windows-1252');
		expect(decodedAs({ charset: null })).toBe('UTF-8');
		expect(decodedAs({})).toBeNull();
		expect(decodedAs({ charset: undefined })).toBeNull();
		expect(decodedAs(undefined)).toBeNull();
	});
});

describe('row text', () => {
	it('reads MSH-7 the readable way and leaves anything else as written', () => {
		expect(dateCell('20260302101501')).toBe('2026-03-02 10:15:01');
		expect(dateCell('20260302')).toBe('2026-03-02');
		expect(dateCell('yesterday')).toBe('yesterday');
		expect(dateCell('')).toBe('');
	});

	it('names the tab of a message opened alone by its number, from 1', () => {
		expect(messageTabParams('log.hl7', 1, 'ORU^R01 ')).toEqual({ name: 'log.hl7', number: 2, type: 'ORU^R01' });
	});
});

describe('a text read one message at a time', () => {
	const list = (mode: 'whole' | 'current'): ListInfo => ({ id: 'L', count: 3, envelopes: 0, text_rows: 0, has_log: true, mode });
	const focus: MessageFocus = { index: 1, line: 4, last_line: 6, col: 12, segment_lines: [0, 1, 2] };

	it('is told by the mode of the tab\'s list', () => {
		expect(readsOneAtATime({ messageList: list('current') })).toBe(true);
		expect(readsOneAtATime({ messageList: list('whole') })).toBe(false);
		expect(readsOneAtATime({ messageList: null })).toBe(false);
		expect(readsOneAtATime(undefined)).toBe(false);
	});

	it('is parsed at the caret, or at the current message when the caret is between messages', () => {
		expect(focusLine(9, focus, true)).toBe(9);
		// Between messages the current message stays current, as when the
		// caret moves there.
		expect(focusLine(8, focus, false)).toBe(4);
		// Not known (another tab's caret, no line map yet): the caret.
		expect(focusLine(8, focus, null)).toBe(8);
		expect(focusLine(8, null, false)).toBe(8);
	});

	it('marks the lines of the current message, from 1', () => {
		expect(messageRange(focus)).toEqual({ start: 5, end: 7 });
		expect(messageRange(null)).toBeNull();
	});
});

describe('stepTarget', () => {
	// Messages on lines 1-2, 4-6 and 7 (0-based); line 0 and 3 are log text.
	const starts = [1, 4, 7];
	const ends = [2, 6, 7];

	it('goes to the message after or before the caret\'s', () => {
		expect(stepTarget(1, 1, starts, ends)).toBe(1);
		expect(stepTarget(1, 5, starts, ends)).toBe(2);
		expect(stepTarget(-1, 5, starts, ends)).toBe(0);
		expect(stepTarget(-1, 7, starts, ends)).toBe(1);
	});

	it('from text between messages, to the next one or the one before', () => {
		expect(stepTarget(1, 3, starts, ends)).toBe(1);
		expect(stepTarget(-1, 3, starts, ends)).toBe(0);
		expect(stepTarget(1, 0, starts, ends)).toBe(0);
		expect(stepTarget(-1, 20, starts, ends)).toBe(2);
	});

	it('from text between messages, read one at a time, from the current message', () => {
		// The caret on the log line before the first message, the first one
		// current: next is the second, not the first again.
		expect(stepTarget(1, 0, starts, ends, 0)).toBe(1);
		expect(stepTarget(-1, 0, starts, ends, 0)).toBeNull();
		expect(stepTarget(1, 3, starts, ends, 0)).toBe(1);
		expect(stepTarget(-1, 20, starts, ends, 1)).toBe(0);
		// In a message, the caret's message counts.
		expect(stepTarget(1, 4, starts, ends, 0)).toBe(2);
	});

	it('stops at either end', () => {
		expect(stepTarget(-1, 1, starts, ends)).toBeNull();
		expect(stepTarget(-1, 0, starts, ends)).toBeNull();
		expect(stepTarget(1, 7, starts, ends)).toBeNull();
		expect(stepTarget(1, 20, starts, ends)).toBeNull();
		expect(stepTarget(1, 0, [], [])).toBeNull();
	});
});

describe('autoParseDelay', () => {
	const MB16 = 16 * 1024 * 1024;

	it('keeps the delay of Settings for a text up to 16 MB', () => {
		expect(autoParseDelay(12, 12, 500)).toBe(500);
		expect(autoParseDelay(MB16, undefined, 500)).toBe(500);
	});

	it('waits longer for a larger text, which each parse sends again', () => {
		expect(autoParseDelay(MB16 + 1, undefined, 500)).toBe(LARGE_TEXT_PARSE_DELAY_MS);
		// Fewer UTF-16 units than 16 MB, but more bytes when last parsed
		// (accented letters are two bytes each).
		expect(autoParseDelay(9 * 1024 * 1024, 18 * 1024 * 1024, 500)).toBe(LARGE_TEXT_PARSE_DELAY_MS);
		// A longer delay chosen in Settings stays.
		expect(autoParseDelay(MB16 + 1, undefined, 5000)).toBe(5000);
	});
});

// --- Filters and columns ---------------------------------------------------

const c = (path: string, op: ListCondition['op'], value = '', case_sensitive = false): ListCondition => ({ path, op, value, case_sensitive });

describe('normalisePath', () => {
	// The same cases as the backend's paths_read_and_print_the_tree_notation.
	it('writes a field path as the backend does', () => {
		for (const [text, printed] of [
			['PID-8', 'PID-8'], ['PID-3(2).1', 'PID-3(2).1'], ['msh-9.1', 'MSH-9.1'], [' OBX-3.1 ', 'OBX-3.1'],
			['PID-5.1.1', 'PID-5.1.1'], ['ZX1-12(3)', 'ZX1-12(3)'], ['PID-08', 'PID-8'],
		]) {
			expect(normalisePath(text), text).toBe(printed);
		}
	});

	it('refuses what the backend refuses', () => {
		for (const bad of ['', 'PID', 'PID-', 'PID-0', 'PID-3(0)', 'PID-3.', 'PID-3..1', 'PID-3(2', '1ID-3', 'PI-3', 'PIDX-3', 'PID-3.1.1.1', 'PID-x', 'PID 3', 'PÏD-3', 'PID-99999999999']) {
			expect(normalisePath(bad), bad).toBeNull();
		}
	});
});

describe('conditionText', () => {
	// The backend's conditions_have_a_text_form_that_reads_back and
	// the_text_form_says_when_case_counts write the same.
	it('writes the text form the backend reads back', () => {
		expect(conditionText(c('PID-8', 'eq', 'F'))).toBe('PID-8 = F');
		expect(conditionText(c('MSH-9', 'startsWith', 'ORU'))).toBe('MSH-9 ^= ORU');
		expect(conditionText(c('OBX-3', 'contains', '718-7'))).toBe('OBX-3 ~ 718-7');
		expect(conditionText(c('OBX-3', 'notContains', '718-7'))).toBe('OBX-3 !~ 718-7');
		expect(conditionText(c('PID-8', 'ne', 'F'))).toBe('PID-8 != F');
		expect(conditionText(c('MSH-9.1', 'in', 'ADT,ORU'))).toBe('MSH-9.1 in ADT,ORU');
		expect(conditionText(c('PID-19', 'empty', 'ignored'))).toBe('PID-19 = ""');
		expect(conditionText(c('PID-19', 'notEmpty'))).toBe('PID-19 != ""');
		expect(conditionText(c('MSH-7', 'le', '20260302'))).toBe('MSH-7 <= 20260302');
		expect(conditionText(c('OBX-5', 'gt', '5'))).toBe('OBX-5 > 5');
		expect(conditionText(c('PID-5', 'eq', 'ROSSI MARIO'))).toBe('PID-5 = ROSSI MARIO');
		expect(conditionText(c('NTE-3', 'eq', ' padded '))).toBe('NTE-3 = " padded "');
		expect(conditionText(c('NTE-3', 'eq', '"quoted"'))).toBe('NTE-3 = """quoted"""');
		expect(conditionText(c('PID-5.1', 'eq', 'ROSSI', true))).toBe('PID-5.1 [Aa] = ROSSI');
		expect(conditionText(c('PID-5.1', 'contains', ' ro ', true))).toBe('PID-5.1 [Aa] ~ " ro "');
		expect(conditionText(c('PID-5.1', 'eq', '[Aa] ROSSI'))).toBe('PID-5.1 = [Aa] ROSSI');
	});

	it('joins a filter with and, or with or for any condition', () => {
		const both = [c('PID-8', 'eq', 'F'), c('MSH-9', 'startsWith', 'ORU')];
		expect(filterText(both, false)).toBe('PID-8 = F and MSH-9 ^= ORU');
		expect(filterText(both, true)).toBe('PID-8 = F or MSH-9 ^= ORU');
		expect(filterText([], false)).toBe('');
	});

	it("writes a filter as the backend does: the backend's test reads the same cases", () => {
		// The CSV export's footer is written by the backend (Query::filter_text),
		// the filter under the conditions and Copy filter by this function.
		const cases: { conditions: ListCondition[]; any: boolean; text: string }[] = JSON.parse(
			readFileSync(new URL('../../../src-tauri/tests/fixtures/message-list-filter-text.json', import.meta.url), 'utf8'),
		);
		expect(cases.length).toBeGreaterThanOrEqual(10);
		for (const { conditions, any, text } of cases) expect(filterText(conditions, any)).toBe(text);
	});
});

describe('a condition being written', () => {
	it('waits for a field and a value, and says what is wrong with them', () => {
		expect(conditionProblem(c('', 'eq', 'F'))).toBe('incomplete');
		expect(conditionProblem(c('PID-8', 'eq', ' '))).toBe('incomplete');
		expect(conditionProblem(c('PID', 'eq', 'F'))).toBe('path');
		expect(conditionProblem(c('PID-8', 'in', ' , ,'))).toBe('values');
		expect(conditionProblem(c('PID-8', 'empty'))).toBeNull();
		expect(conditionProblem(c('pid-8', 'eq', 'F'))).toBeNull();
	});

	it('filters with the field as the backend writes it, and no value or capitals for "is empty"', () => {
		expect(appliedCondition(c(' pid-8 ', 'eq', ' F', true))).toEqual(c('PID-8', 'eq', ' F', true));
		expect(appliedCondition(c('PID-8', 'notEmpty', 'x', true))).toEqual(c('PID-8', 'notEmpty'));
		expect(appliedCondition(c('PID-8', 'eq'))).toBeNull();
		expect(appliedCondition(c('PID', 'eq', 'F'))).toBeNull();
	});

	it('says when a range compares text: neither a number nor a date', () => {
		for (const v of ['20260302', '2026-03-02', '2026-03-02T10:15', '20260302101501.5+0100', '13.5', '-.5', '2026-03-02 10:15:01Z']) {
			expect(rangeComparesText('gt', v), v).toBe(false);
		}
		for (const v of ['March', '02/03/2026', 'M3']) expect(rangeComparesText('le', v), v).toBe(true);
		expect(rangeComparesText('eq', 'March')).toBe(false);
		expect(rangeComparesText('lt', '')).toBe(false);
	});

	it('tells queries apart by what they select and in what order', () => {
		const q = (more: Partial<ListQuery> = {}): ListQuery => ({ text: '', conditions: [], any: false, sort: null, ...more });
		expect(queryKey(q({ conditions: [c('PID-8', 'eq', 'F')] }))).toBe(queryKey(q({ conditions: [c('PID-8', 'eq', 'F')] })));
		expect(queryKey(q({ conditions: [c('PID-8', 'eq', 'F')] }))).not.toBe(queryKey(q({ conditions: [c('PID-8', 'eq', 'F', true)] })));
		expect(queryKey(q({ sort: { column: 'date', descending: false } }))).not.toBe(queryKey(q({ sort: { column: 'date', descending: true } })));
		expect(isFiltered(q())).toBe(false);
		expect(isFiltered(q({ text: 'x' }))).toBe(true);
		expect(hidesOtherRows(q({ sort: { column: 'number', descending: false } }))).toBe(false);
		expect(hidesOtherRows(q({ sort: { column: 'number', descending: true } }))).toBe(true);
		expect(hidesOtherRows(q({ conditions: [c('PID-8', 'eq', 'F')] }))).toBe(true);
	});
});

describe('columns', () => {
	it('reads the remembered layout, and falls back to the default for anything else', () => {
		expect(readLayout(null)).toEqual(defaultLayout());
		expect(readLayout('nonsense')).toEqual(defaultLayout());
		expect(readLayout('{"id":"date"}')).toEqual(defaultLayout());
		expect(readLayout(JSON.stringify([{ id: 'date', width: 9000 }, 'obr-4.2', { id: 'nope' }, { id: 'OBR-4.2' }, { id: 'line', width: 'x' }]))).toEqual([
			{ id: 'number' }, { id: 'date', width: 800 }, { id: 'OBR-4.2' }, { id: 'line' },
		]);
		const layout = [{ id: 'date' }, { id: 'number', width: 40 }, { id: 'PID-8', width: 120 }];
		expect(readLayout(writeLayout(layout))).toEqual(layout);
	});

	it('shows the log line only for a text that has one', () => {
		expect(shownColumns(defaultLayout(), false)).not.toContain('log');
		expect(shownColumns(defaultLayout(), true)).toContain('log');
		expect(defaultColumns(true)).toEqual(shownColumns(defaultLayout(), true));
	});

	it('gives each column its width', () => {
		expect(columnWidth([{ id: 'date', width: 99 }], 'date')).toBe(99);
		expect(columnWidth([], 'date')).toBe(150);
		expect(columnWidth([], 'OBR-4')).toBe(140);
	});

	it('sorts at a click, the other way at the next; # goes back to the order of the file', () => {
		expect(nextSort(null, 'date')).toEqual({ column: 'date', descending: false });
		expect(nextSort({ column: 'date', descending: false }, 'date')).toEqual({ column: 'date', descending: true });
		expect(nextSort({ column: 'date', descending: true }, 'date')).toEqual({ column: 'date', descending: false });
		expect(nextSort({ column: 'date', descending: true }, 'OBX-5')).toEqual({ column: 'OBX-5', descending: false });
		expect(nextSort({ column: 'date', descending: true }, 'number')).toBeNull();
		expect(nextSort(null, 'number')).toEqual({ column: 'number', descending: true });
		expect(nextSort({ column: 'number', descending: true }, 'number')).toBeNull();
	});

	it('filters by the value of a field, not of a number, line or flag', () => {
		expect(['date', 'type', 'control', 'sender', 'patientId', 'patient', 'receiver', 'version', 'OBX-5'].every(filterableColumn)).toBe(true);
		expect(['number', 'line', 'segments', 'problems', 'log'].some(filterableColumn)).toBe(false);
	});
});
