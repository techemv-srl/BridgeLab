import { describe, expect, it } from 'vitest';
import {
	DEFAULT_SEPARATORS as SEPS,
	expectedSegmentsKey,
	fieldAtColumn,
	fieldRange,
	focusFrame,
	frameFieldAt,
	frameFieldRange,
	frameInsertionLine,
	frameLineOfSegment,
	frameSegmentOfLine,
	frameSeparators,
	insertionLine,
	lineAt,
	lineOfSegment,
	placeAbsentSegments,
	segmentLineIndexes,
	segmentOfLine,
	segmentSkeleton,
	separatorsOf,
	splitLines,
	wholeTextFrame,
} from './segment-lines';

const MSH = 'MSH|^~\\&|SEND|FAC|RECV|FAC|20240101120000||ADT^A01|MSG1|P|2.5';

describe('segment lines', () => {
	it('skips blank lines between and before segments', () => {
		const lines = splitLines(`\r\n${MSH}\n\nEVN|A01\n  \nPID|1||1\n`);
		expect(segmentLineIndexes(lines)).toEqual([1, 3, 5]);
		expect(lineOfSegment(lines, 2)).toBe(5);
		expect(lineOfSegment(lines, 3)).toBeNull();
		expect(segmentOfLine(lines, 3)).toBe(1);
		expect(segmentOfLine(lines, 4)).toBeNull();
	});

	it('treats a BOM or MLLP start byte as part of the first line lead', () => {
		const lines = splitLines(`﻿\r\v${MSH}\rPID|1\r\x1c\r`);
		expect(segmentLineIndexes(lines)).toEqual([1, 2]);
		expect(separatorsOf(lines).field).toBe('|');
	});

	it('reads custom separators from MSH or a batch header', () => {
		expect(separatorsOf(splitLines('MSH#@!\\$#A')).component).toBe('@');
		expect(separatorsOf(splitLines('FHS#@!\\$#A\rMSH#@!\\$#A')).field).toBe('#');
		expect(separatorsOf(splitLines('PID|1'))).toEqual(SEPS);
	});
});

describe('fieldAtColumn', () => {
	it('counts MSH fields from the separator itself', () => {
		expect(fieldAtColumn(MSH, 2, SEPS)?.field).toBe(0);
		expect(fieldAtColumn(MSH, 4, SEPS)?.field).toBe(1);
		expect(fieldAtColumn(MSH, 6, SEPS)?.field).toBe(2);
		expect(fieldAtColumn(MSH, 11, SEPS)?.field).toBe(3); // in SEND
		const col = MSH.indexOf('ADT') + 1;
		expect(fieldAtColumn(MSH, col + 1, SEPS)).toEqual({ field: 9, repetition: null, component: 1 });
		expect(fieldAtColumn(MSH, col + 5, SEPS)).toEqual({ field: 9, repetition: null, component: 2 });
	});

	it('finds field, repetition and component in other segments', () => {
		const pid = 'PID|1||111^^^H^MR~222^^^H^SS||Doe^John';
		expect(fieldAtColumn(pid, 3, SEPS)?.field).toBe(0);
		expect(fieldAtColumn(pid, 6, SEPS)).toEqual({ field: 1, repetition: null, component: null });
		expect(fieldAtColumn(pid, pid.indexOf('222') + 2, SEPS)).toEqual({ field: 3, repetition: 2, component: 1 });
		expect(fieldAtColumn(pid, pid.indexOf('SS') + 1, SEPS)).toEqual({ field: 3, repetition: 2, component: 5 });
		expect(fieldAtColumn(pid, pid.indexOf('John') + 1, SEPS)).toEqual({ field: 5, repetition: null, component: 2 });
	});

	it('honours the message separators', () => {
		const seps = { ...SEPS, field: '#', component: '@' };
		expect(fieldAtColumn('PID#1##X@Y', 10, seps)).toEqual({ field: 3, repetition: null, component: 2 });
		expect(fieldAtColumn('MSH#@~\\&#SEND', 11, seps)?.field).toBe(3);
	});

	it('skips the lead of the first segment', () => {
		expect(fieldAtColumn(`  ${MSH}`, 13, SEPS, true)?.field).toBe(3);
	});
});

describe('fieldRange', () => {
	it('selects MSH-1, MSH-2 and later MSH fields', () => {
		expect(fieldRange(MSH, { field: 1, repetition: null, component: null }, SEPS)).toEqual({ column: 4, length: 1 });
		expect(fieldRange(MSH, { field: 2, repetition: null, component: null }, SEPS)).toEqual({ column: 5, length: 4 });
		expect(fieldRange(MSH, { field: 3, repetition: null, component: null }, SEPS)).toEqual({ column: 10, length: 4 });
		const r = fieldRange(MSH, { field: 9, repetition: null, component: 2 }, SEPS);
		expect(MSH.substr(r.column - 1, r.length)).toBe('A01');
	});

	it('narrows to a repetition and a component', () => {
		const pid = 'PID|1||111^^^H^MR~222^^^H^SS||Doe^John';
		const r = fieldRange(pid, { field: 3, repetition: 2, component: 5 }, SEPS);
		expect(pid.substr(r.column - 1, r.length)).toBe('SS');
		const f = fieldRange(pid, { field: 5, repetition: null, component: null }, SEPS);
		expect(pid.substr(f.column - 1, f.length)).toBe('Doe^John');
		expect(fieldRange(pid, { field: 0, repetition: null, component: null }, SEPS)).toEqual({ column: 1, length: pid.length });
	});
});

describe('inserting a segment', () => {
	it('builds the skeleton with the message separators', () => {
		expect(segmentSkeleton('NK1', 2, { ...SEPS, field: '#' })).toBe('NK1##');
		expect(segmentSkeleton('PV1', 0, SEPS)).toBe('PV1|');
	});

	it('goes after its predecessor, skipping blank lines', () => {
		const lines = splitLines(`${MSH}\n\nPID|1\nPV1|1\n`);
		expect(insertionLine(lines, 1, 'NK1')).toBe(3);
		expect(insertionLine(lines, null, 'EVN')).toBe(1);
		expect(insertionLine(lines, null, 'MSH')).toBe(0);
		expect(insertionLine(lines, 2, 'ROL')).toBe(4); // not after the final empty line
	});

	it('places absent segments by the structure, not by the last instance of a repeated code', () => {
		const adt = ['MSH', 'EVN', 'PID', 'PD1', 'ROL', 'NK1', 'PV1', 'PV2', 'ROL', 'DB1'].map((code) => ({ code }));
		const placed = placeAbsentSegments(['MSH', 'EVN', 'PID', 'PV1', 'ROL'], adt);
		expect(placed.find((p) => p.code === 'NK1')?.before).toBe(3); // before PV1
		expect(placed.find((p) => p.code === 'DB1')?.before).toBe(5); // the end

		const oru = ['MSH', 'SFT', 'PID', 'PD1', 'NTE', 'NK1', 'PV1', 'PV2', 'ORC', 'OBR', 'NTE', 'TQ1', 'OBX', 'NTE'].map((code) => ({ code }));
		const p2 = placeAbsentSegments(['MSH', 'PID', 'OBR', 'OBX', 'NTE'], oru);
		expect(p2.find((p) => p.code === 'PV1')?.before).toBe(2); // before OBR
		expect(p2.find((p) => p.code === 'ORC')?.before).toBe(2);
		expect(p2.find((p) => p.code === 'TQ1')?.before).toBe(3); // between OBR and OBX
		expect(p2.find((p) => p.code === 'SFT')?.before).toBe(1);
		expect(p2.filter((p) => p.code === 'NTE')).toEqual([]);
	});
});

describe('expectedSegmentsKey', () => {
	const msh = (enc: string, rest = 'LAB|HOSP') => `MSH|${enc}|${rest}`;

	it('changes with the declared delimiters, which MSH-9 is split with', () => {
		const std = expectedSegmentsKey('ADT@A01', '2.5', msh('^~\\&'));
		const at = expectedSegmentsKey('ADT@A01', '2.5', msh('@~\\&'));
		expect(at).not.toBe(std);
		expect(expectedSegmentsKey('ADT@A01', '2.5', 'MSH#@~\\&#LAB')).not.toBe(at);
	});

	it('stays the same through ordinary edits, so they do not ask again', () => {
		expect(expectedSegmentsKey('ADT^A01', '2.5', msh('^~\\&', 'LAB|HOSP|EHR'))).toBe(
			expectedSegmentsKey('ADT^A01', '2.5', msh('^~\\&', 'LAB2|CLINIC')),
		);
		expect(expectedSegmentsKey('ADT^A01', '2.5', msh('^~\\&'))).not.toBe(expectedSegmentsKey('ADT^A04', '2.5', msh('^~\\&')));
	});

	it('is empty when there is nothing to look up', () => {
		expect(expectedSegmentsKey('', '2.5', msh('^~\\&'))).toBe('');
		expect(expectedSegmentsKey('ADT^A01', '', msh('^~\\&'))).toBe('');
		expect(expectedSegmentsKey('ADT^A01', '2.5', undefined)).toBe('ADT^A01|2.5|');
	});
});

describe('the frame of a message', () => {
	// An engine log: the second message starts after a prefix on its line,
	// declares '#' as its component separator, and has a blank line inside.
	const PREFIX = '2026-03-02 10:15:04,010 INFO  Received: ';
	const LOG = [
		'2026-03-02 10:15:01,224 INFO  Received:',
		MSH,
		'PID|1||123^^^H^MR||ROSSI^MARIO',
		`${PREFIX}MSH|#~\\&|A|B|C|D|20260302||ORU#R01|9002|P|2.5`,
		'PID|1||456#7#8#H#MR||BIANCHI#ANNA',
		'',
		'OBX|1|NM|718-7#Hemoglobin#LN||13.2',
		'done',
	].join('\n');
	const lines = splitLines(LOG);
	// What the backend says of the second message (ParseResult.focus).
	const second = focusFrame({ line: 3, last_line: 6, col: PREFIX.length, segment_lines: [0, 1, 3] });

	it('maps the segments of the whole text as the line helpers do', () => {
		const text = `\r\n${MSH}\n\nEVN|A01\n  \nPID|1||1\n`;
		const whole = wholeTextFrame(splitLines(text));
		for (let seg = 0; seg < 4; seg++) expect(frameLineOfSegment(whole, seg)).toBe(lineOfSegment(splitLines(text), seg));
		for (let line = 0; line < 7; line++) expect(frameSegmentOfLine(whole, line)).toBe(segmentOfLine(splitLines(text), line));
		const first = frameLineOfSegment(whole, 0)!;
		expect(frameSeparators(whole, splitLines(text)[first])).toEqual(separatorsOf(splitLines(text)));
	});

	it('places a message of several on its lines, past blank lines', () => {
		expect([0, 1, 2, 3].map((seg) => frameLineOfSegment(second, seg))).toEqual([3, 4, 6, null]);
		expect([2, 3, 4, 5, 6, 7].map((line) => frameSegmentOfLine(second, line))).toEqual([null, 0, 1, null, 2, null]);
	});

	it('reads its separators past the log prefix', () => {
		expect(frameSeparators(second, lines[3]).component).toBe('#');
	});

	it('selects a field of its MSH after the log prefix, and of its other segments as usual', () => {
		const seps = frameSeparators(second, lines[3]);
		// MSH-9.1 of the second message: ORU.
		const msh9 = frameFieldRange(second, 0, lines[3], { field: 9, repetition: null, component: 1 }, seps);
		expect(lines[3].substr(msh9.column - 1, msh9.length)).toBe('ORU');
		// The whole MSH segment, not the prefix.
		const msh = frameFieldRange(second, 0, lines[3], { field: 0, repetition: null, component: null }, seps);
		expect(msh.column).toBe(PREFIX.length + 1);
		expect(lines[3].slice(msh.column - 1, msh.column - 1 + msh.length)).toBe(lines[3].slice(PREFIX.length));
		const pid5 = frameFieldRange(second, 1, lines[4], { field: 5, repetition: null, component: 2 }, seps);
		expect(lines[4].substr(pid5.column - 1, pid5.length)).toBe('ANNA');
	});

	it('finds the field under the caret on its MSH line, counting from the header', () => {
		const seps = frameSeparators(second, lines[3]);
		const at = lines[3].indexOf('9002') + 2; // 1-based column inside MSH-10
		expect(frameFieldAt(second, 0, lines[3], at, seps)).toEqual({ field: 10, repetition: null, component: null });
		expect(frameFieldAt(second, 0, lines[3], PREFIX.length + 1, seps)?.field).toBe(0);
		// The same line read whole would count the prefix's words as the segment type.
		expect(fieldAtColumn(lines[3], at, seps, true)?.field).not.toBe(10);
	});

	it('puts a new segment among its own segments, never into the next message', () => {
		expect(frameInsertionLine(second, 1, 'NTE', lines.length, false)).toBe(5);
		expect(frameInsertionLine(second, null, 'EVN', lines.length, false)).toBe(4);
		// Past its last segment: after the message, before the text that follows.
		expect(frameInsertionLine(second, 9, 'ZZZ', lines.length, false)).toBe(7);
		// The whole text: past the end, as before.
		expect(frameInsertionLine(wholeTextFrame(lines), 99, 'ZZZ', lines.length, false)).toBe(lines.length);
	});
});

describe('lineAt', () => {
	it('finds a line as the editor numbers them, without splitting the text', () => {
		const text = '\uFEFFMSH|a\r\nPID|1\rOBX|1\n\nNTE|1';
		expect([0, 1, 2, 3, 4].map((n) => lineAt(text, n))).toEqual(['MSH|a', 'PID|1', 'OBX|1', '', 'NTE|1']);
		expect(lineAt(text, 9)).toBe('');
		const lines = splitLines(text);
		for (let n = 1; n < lines.length; n++) expect(lineAt(text, n)).toBe(lines[n]);
	});
});
