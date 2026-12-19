import { describe, it, expect } from 'vitest';
import { hashText, messageToConvert, ownFieldRange, readsOtherwise, refusalText, sourceState, sourceTarget, supportedList } from './flow';
import { frameFieldRange, frameLineOfSegment, frameSeparators, splitLines, wholeTextFrame } from '#lib/hl7/segment-lines.ts';
import en from '#lib/i18n/en.json';

const tr = (key: string, params?: Record<string, string | number>) => {
	let text = (en as Record<string, string>)[key] ?? key;
	for (const [k, v] of Object.entries(params ?? {})) text = text.replaceAll(`{${k}}`, String(v));
	return text;
};

const list = (count: number, mode: 'whole' | 'current') => ({ id: 'L1', count, envelopes: 0, text_rows: 0, has_log: false, mode });
const focus = (index: number) => ({ index, line: 40, last_line: 44, col: 0, segment_lines: [0, 1, 2, 3, 4] });

describe('messageToConvert', () => {
	// Three messages on lines 0-3, 5-8 and 10-12; lines 4 and 9 are blank.
	const map = { starts: [0, 5, 10], ends: [3, 8, 12] };

	it('takes the message the caret is in, in a text read whole', () => {
		const result = { list: list(3, 'whole') };
		expect(messageToConvert(result, 1, map)).toEqual({ index: 0, shown: 0, count: 3, oneAtATime: false });
		expect(messageToConvert(result, 7, map)).toEqual({ index: 1, shown: 1, count: 3, oneAtATime: false });
		expect(messageToConvert(result, 13, map)).toEqual({ index: 2, shown: 2, count: 3, oneAtATime: false });
	});

	it('converts nothing when the caret is between two messages or the lines are not known', () => {
		const result = { list: list(3, 'whole') };
		expect(messageToConvert(result, 5, map)).toBeNull(); // line 4, blank
		expect(messageToConvert(result, 10, map)).toBeNull(); // line 9, blank
		expect(messageToConvert(result, 7, null)).toBeNull();
	});

	it('before the first message or after the last, takes the one on that side', () => {
		const result = { list: list(2, 'whole') };
		// A batch file just opened: the caret on its FHS line, the messages
		// on lines 2-5 and 6-9.
		const batch = { starts: [2, 6], ends: [5, 9] };
		expect(messageToConvert(result, 1, batch)).toEqual({ index: 0, shown: 0, count: 2, oneAtATime: false });
		// After a paste that ends with a line break: the empty last line.
		const pasted = { starts: [0, 2], ends: [1, 3] };
		expect(messageToConvert(result, 5, pasted)).toEqual({ index: 1, shown: 1, count: 2, oneAtATime: false });
		// After the trailer of a batch.
		expect(messageToConvert(result, 12, batch)?.index).toBe(1);
	});

	it('read one message at a time: the current message, parsed alone', () => {
		// Whatever the caret line: the tool's parse is of the message the
		// caret's was made (settled), alone in the store.
		const result = { list: list(120, 'current'), focus: focus(41) };
		expect(messageToConvert(result, 1, null)).toEqual({ index: 0, shown: 41, count: 120, oneAtATime: true });
	});

	it('a text of one message is that message', () => {
		expect(messageToConvert({}, 9, null)).toEqual({ index: 0, shown: 0, count: 1, oneAtATime: false });
	});
});

describe('source of a conversion', () => {
	it('hashes texts apart, stably, with their length', () => {
		expect(hashText('MSH|^~\\&|A')).toBe(hashText('MSH|^~\\&|A'));
		expect(hashText('MSH|^~\\&|A')).not.toBe(hashText('MSH|^~\\&|B'));
		expect(hashText('abc').startsWith('3:')).toBe(true);
	});

	it('can be shown only while its tab holds the text it was converted from', () => {
		const text = 'MSH|^~\\&|LAB\rPID|1\r';
		const meta = { sourceTabId: 'tab-1', sourceHash: hashText(text) };
		expect(sourceState(meta, [{ id: 'tab-1', content: text }])).toBe('ok');
		expect(sourceState(meta, [{ id: 'tab-1', content: `${text}PV1|1\r` }])).toBe('changed');
		// Keys typed and not handed over yet are a change too.
		expect(sourceState(meta, [{ id: 'tab-1', content: text, textPending: true }])).toBe('changed');
		expect(sourceState(meta, [{ id: 'tab-2', content: text }])).toBe('closed');
		expect(sourceState(meta, [])).toBe('closed');
	});

	it('keeps the hash with its tab, each tab its own', () => {
		const a = 'MSH|^~\\&|A\rPID|1\r';
		const b = 'MSH|^~\\&|B\rPID|2\r';
		const tabs = [{ id: 'tab-a', content: a }, { id: 'tab-b', content: b }];
		const metaA = { sourceTabId: 'tab-a', sourceHash: hashText(a) };
		const metaB = { sourceTabId: 'tab-b', sourceHash: hashText(b) };
		for (let i = 0; i < 3; i++) {
			expect(sourceState(metaA, tabs)).toBe('ok');
			expect(sourceState(metaB, tabs)).toBe('ok');
		}
		// The tab's text replaced: hashed again.
		tabs[0].content = b;
		expect(sourceState(metaA, tabs)).toBe('changed');
		tabs[0].content = a;
		expect(sourceState(metaA, tabs)).toBe('ok');
	});

	it('points at the segment as the source tab reads it', () => {
		const loc = { segment_index: 2, segment: 'PID', field: 18, repetition: 1, component: 0, subcomponent: 0 };
		// Read whole: the message's segments follow its MSH's number.
		expect(sourceTarget({ oneAtATime: false, segmentBase: 7 }, loc)).toEqual({
			segmentIdx: 9,
			target: { field: 18, repetition: 1, component: null },
		});
		// Read one message at a time: the tree's segments are the message's.
		expect(sourceTarget({ oneAtATime: true, segmentBase: 7 }, { ...loc, component: 2 }).segmentIdx).toBe(2);
		expect(sourceTarget({ oneAtATime: true, segmentBase: 0 }, { ...loc, component: 2 }).target).toEqual({ field: 18, repetition: 1, component: 2 });
		// A whole segment.
		expect(sourceTarget({ oneAtATime: false, segmentBase: 0 }, { ...loc, field: 0, repetition: 0 }).target).toEqual({ field: 0, repetition: null, component: null });
	});
});

describe('a message the text read whole reads otherwise', () => {
	/** The text selected by a range in the editor's lines. */
	const selected = (lines: string[], r: { line: number; column: number; length: number } | null) =>
		r ? lines[r.line].slice(r.column - 1, r.column - 1 + r.length) : null;
	/** What the tree's reading of the text read whole selects. */
	const wholeReading = (lines: string[], segmentBase: number, loc: Parameters<typeof sourceTarget>[1]) => {
		const frame = wholeTextFrame(lines);
		const { segmentIdx, target } = sourceTarget({ oneAtATime: false, segmentBase }, loc);
		const line = frameLineOfSegment(frame, segmentIdx)!;
		const r = frameFieldRange(frame, segmentIdx, lines[line], target, frameSeparators(frame, lines[0]));
		return selected(lines, { line, ...r });
	};
	const at = (segment_index: number, segment: string, field: number, repetition = 1, component = 0) =>
		({ segment_index, segment, field, repetition, component, subcomponent: 0 });

	it('only the segments the tree reads otherwise', () => {
		const msh = at(0, 'MSH', 9);
		const obx = at(3, 'OBX', 5);
		const whole = { oneAtATime: false, prefixed: false, ownDelimiters: false };
		expect([readsOtherwise(whole, msh), readsOtherwise(whole, obx)]).toEqual([false, false]);
		// A log prefix: its MSH line only.
		expect([readsOtherwise({ ...whole, prefixed: true }, msh), readsOtherwise({ ...whole, prefixed: true }, obx)]).toEqual([true, false]);
		// Delimiters of its own: every line of it.
		expect([readsOtherwise({ ...whole, ownDelimiters: true }, msh), readsOtherwise({ ...whole, ownDelimiters: true }, obx)]).toEqual([true, true]);
		// Read one message at a time, the tree is the message's own.
		expect(readsOtherwise({ oneAtATime: true, prefixed: true, ownDelimiters: true }, msh)).toBe(false);
	});

	it('a log prefix on its MSH line: the field after the prefix, as the message numbers it', () => {
		const prefix = '2024-01-01 12:00:00 IN ';
		const text = `MSH|^~\\&|A|F|R|F|20240101||ADT^A01|1|P|2.5.1\rPID|1\r${prefix}MSH|^~\\&|B|F|R|F|20240102||ORU^R01|2|P|2.5.1\rPID|1||77^^^H^MR||Rossi^Mario\r`;
		const lines = splitLines(text);
		const meta = { segmentBase: 2, messageCol: prefix.length };
		const frame = wholeTextFrame(lines);
		const line = (i: number) => lines[i];
		// The tree's reading takes the line for a segment of another type.
		expect(wholeReading(lines, 2, at(0, 'MSH', 9))).toBe('2');
		expect(selected(lines, ownFieldRange(meta, at(0, 'MSH', 9), frame, line))).toBe('ORU^R01');
		expect(selected(lines, ownFieldRange(meta, at(0, 'MSH', 1, 0), frame, line))).toBe('|');
		expect(selected(lines, ownFieldRange(meta, at(0, 'MSH', 12), frame, line))).toBe('2.5.1');
		expect(selected(lines, ownFieldRange(meta, at(1, 'PID', 5, 1, 2), frame, line))).toBe('Mario');
		// The message's MSH line as a whole: from its M.
		expect(ownFieldRange(meta, at(0, 'MSH', 0, 0), frame, line)).toMatchObject({ line: 2, column: prefix.length + 1 });
	});

	it('delimiters of its own: its fields split as it declares them', () => {
		const text = 'MSH|^~\\&|A|F|R|F|20240101||ADT^A01|1|P|2.5.1\rPID|1\r\rMSH#@~\\&#B#F#R#F#20240102##ORU@R01#2#P#2.5.1\rPID#1##77@@@H@MR##Rossi@Mario\r';
		const lines = splitLines(text);
		const meta = { segmentBase: 2, messageCol: 0 };
		const frame = wholeTextFrame(lines);
		const line = (i: number) => lines[i];
		expect(wholeReading(lines, 2, at(1, 'PID', 5, 1, 2))).not.toBe('Mario');
		expect(selected(lines, ownFieldRange(meta, at(1, 'PID', 5, 1, 2), frame, line))).toBe('Mario');
		expect(selected(lines, ownFieldRange(meta, at(0, 'MSH', 9, 1, 2), frame, line))).toBe('R01');
		expect(ownFieldRange(meta, at(1, 'PID', 5), frame, line)?.line).toBe(4);
		// A segment past the text's end.
		expect(ownFieldRange(meta, at(5, 'OBX', 5), frame, line)).toBeNull();
	});

	it('reads a message read as alone the same as the tree does', () => {
		const text = 'MSH|^~\\&|A|F|R|F|20240101||ADT^A01|1|P|2.5.1\rPID|1\r\x0BMSH|^~\\&|B|F|R|F|20240102||ORU^R01|2|P|2.5.1\rPID|1||77^^^H^MR||Rossi^Mario\r\x1C\r';
		const lines = splitLines(text);
		const meta = { segmentBase: 2, messageCol: 1 };
		const frame = wholeTextFrame(lines);
		for (const loc of [at(0, 'MSH', 9), at(0, 'MSH', 2), at(1, 'PID', 3, 1, 4), at(1, 'PID', 5, 1, 1)]) {
			expect(selected(lines, ownFieldRange(meta, loc, frame, (i) => lines[i]))).toBe(wholeReading(lines, 2, loc));
		}
	});
});

describe('refusals', () => {
	it('an unsupported message lists the supported ones', () => {
		const supported = [
			{ structure: 'ADT_A01', events: ['ADT^A01', 'ADT^A03', 'ADT^A04'] },
			{ structure: 'ORU_R01', events: ['ORU^R01'] },
		];
		const said = refusalText({ code: 'unsupported', params: { type: 'DFT^P03', structure: 'DFT_P03' }, supported, message: 'no map' }, tr);
		expect(said.message).toContain('DFT^P03');
		expect(said.details).toBe('ADT_A01: ADT^A01, ADT^A03, ADT^A04\nORU_R01: ORU^R01');
		expect(supportedList(undefined)).toBe('');
	});

	it('a charset the app cannot decode is named', () => {
		const said = refusalText({ code: 'charset', params: { charset: 'ISO IR87' }, message: '' }, tr);
		expect(said.message).toContain('ISO IR87');
		expect(said.details).toBeUndefined();
	});

	it('anything else says the conversion failed, with the converter\'s words', () => {
		const said = refusalText({ code: 'failed', params: {}, message: 'The conversion failed: panic' }, tr);
		expect(said).toEqual({ message: tr('conv.failed'), details: 'The conversion failed: panic' });
	});
});
