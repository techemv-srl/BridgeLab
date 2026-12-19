import { describe, it, expect } from 'vitest';
import type { SegmentCount } from '#lib/ipc/parser.ts';
import { GridSegmentChoice } from './grid-segment';

const counts = (...types: string[]): SegmentCount[] => {
	const out: SegmentCount[] = [];
	for (const t of types) {
		const c = out.find((x) => x.segment_type === t);
		if (c) c.count++;
		else out.push({ segment_type: t, count: 1 });
	}
	return out;
};
const ADT = counts('MSH', 'EVN', 'PID', 'PV1');
const ORU = counts('MSH', 'PID', 'OBR', 'OBX', 'OBX', 'OBX');

describe('GridSegmentChoice', () => {
	it('opens on the segment the tree asked for', () => {
		// The grid is mounted by the request: no counts yet.
		const choice = new GridSegmentChoice();
		expect(choice.request('OBX', 'm1')).toBeNull();
		expect(choice.loaded('m1', ORU, null)).toBe('OBX');
	});

	it('shows a requested segment at once when the counts of the open message are in', () => {
		const choice = new GridSegmentChoice();
		expect(choice.loaded('m1', ORU, null)).toBe('OBX');
		expect(choice.request('PID', 'm1')).toBe('PID');
		expect(choice.request('OBR', 'm1')).toBe('OBR');
	});

	it('a request made while the grid still has the counts of another message is shown once the new ones are in', () => {
		// The grid shows PID of an ADT, goes behind the Interpretation, the
		// tab of an ORU is opened, and the tree asks for its OBX: checked
		// against the ADT's counts it was dropped, and the grid came back on
		// PID.
		const choice = new GridSegmentChoice();
		choice.loaded('adt', ADT, null);
		const shown = 'PID';
		expect(choice.request('OBX', 'oru')).toBeNull();
		expect(choice.loaded('oru', ORU, shown)).toBe('OBX');
	});

	it('the same after an edit that adds the segment', () => {
		const choice = new GridSegmentChoice();
		choice.loaded('before', counts('MSH', 'PID', 'OBR'), 'PID');
		expect(choice.request('OBX', 'after')).toBeNull();
		expect(choice.loaded('after', counts('MSH', 'PID', 'OBR', 'OBX'), 'PID')).toBe('OBX');
	});

	it('a request waits once: the message after keeps the segment picked since', () => {
		const choice = new GridSegmentChoice();
		choice.loaded('a', ADT, null);
		choice.request('OBX', 'b');
		expect(choice.loaded('b', ORU, 'PID')).toBe('OBX');
		// The user picks PID in the list; the next edit keeps it.
		expect(choice.loaded('c', ORU, 'PID')).toBe('PID');
	});

	it('the latest request wins over one still waiting', () => {
		const choice = new GridSegmentChoice();
		choice.loaded('a', ADT, null);
		choice.request('OBX', 'b');
		choice.request('OBR', 'b');
		expect(choice.loaded('b', ORU, 'PID')).toBe('OBR');
	});

	it('a request for a segment the open message lacks changes nothing, and is not kept for a later one', () => {
		const choice = new GridSegmentChoice();
		choice.loaded('a', ADT, 'PID');
		expect(choice.request('OBX', 'a')).toBeNull();
		expect(choice.loaded('b', ORU, 'PID')).toBe('PID');
	});

	it('keeps the segment shown when the new message has it, or falls back to the most frequent one', () => {
		const choice = new GridSegmentChoice();
		expect(choice.loaded('a', ORU, 'PID')).toBe('PID');
		expect(choice.loaded('b', ADT, 'OBX')).toBe('EVN');
		expect(choice.loaded('c', [], 'OBX')).toBeNull();
	});
});
