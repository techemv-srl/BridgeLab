import { describe, it, expect, beforeEach } from 'vitest';
import { TextHandoff, handoffDelay, HANDOFF_EVERY_CHANGE_MAX, type HandoffClock } from './handoff';

/** A clock whose timers run only when the test moves time on. */
class FakeClock implements HandoffClock {
	time = 0;
	private timers = new Map<number, { at: number; fn: () => void }>();
	private next = 1;
	setTimeout(fn: () => void, ms: number) {
		const id = this.next++;
		this.timers.set(id, { at: this.time + ms, fn });
		return id;
	}
	clearTimeout(id: unknown) {
		this.timers.delete(id as number);
	}
	now() {
		return this.time;
	}
	/** Move time on by `ms`, running each timer due meanwhile at its time. */
	advance(ms: number) {
		const end = this.time + ms;
		for (;;) {
			const due = [...this.timers].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
			if (!due) break;
			this.timers.delete(due[0]);
			this.time = due[1].at;
			due[1].fn();
		}
		this.time = end;
	}
	get pending() {
		return this.timers.size;
	}
}

const SMALL = 1000;
const LARGE = HANDOFF_EVERY_CHANGE_MAX + 1;
const MiB = 1024 * 1024;
const HUGE = 64 * MiB;

let clock: FakeClock;
let emitted: Array<{ value: string; key: string; waited: number }>;
let handoff: TextHandoff<string>;

beforeEach(() => {
	clock = new FakeClock();
	emitted = [];
	handoff = new TextHandoff<string>((value, key, waited) => emitted.push({ value, key, waited }), clock);
});

describe('handoffDelay', () => {
	it('hands a small text over at once, a large one after a pause that grows with it, up to a second', () => {
		expect(handoffDelay(0)).toBe(0);
		expect(handoffDelay(HANDOFF_EVERY_CHANGE_MAX)).toBe(0);
		expect(handoffDelay(LARGE)).toBe(300);
		expect(handoffDelay(8 * MiB)).toBe(512);
		expect(handoffDelay(16 * MiB)).toBe(1000);
		expect(handoffDelay(HUGE)).toBe(1000);
	});
});

describe('TextHandoff', () => {
	it('a small text is handed over at every change, as it always was', () => {
		expect(handoff.changed('a', SMALL, () => 'one')).toBe('now');
		expect(handoff.changed('a', SMALL, () => 'two')).toBe('now');
		expect(emitted.map((e) => e.value)).toEqual(['one', 'two']);
		expect(handoff.pendingKey).toBeNull();
		expect(clock.pending).toBe(0);
	});

	it('a large text is not read while the keys come, and once after the pause', () => {
		let reads = 0;
		const read = () => `text after ${++reads} reads`;
		for (let i = 0; i < 5; i++) {
			expect(handoff.changed('a', LARGE, read)).toBe('later');
			clock.advance(150);
		}
		expect(reads).toBe(0);
		expect(emitted).toEqual([]);
		expect(handoff.pendingKey).toBe('a');
		clock.advance(300);
		expect(reads).toBe(1);
		expect(emitted).toEqual([{ value: 'text after 1 reads', key: 'a', waited: 300 }]);
		expect(handoff.pendingKey).toBeNull();
	});

	it('flush hands the waiting text over at once, with the time since the last key, and only once', () => {
		handoff.changed('a', HUGE, () => 'typed');
		clock.advance(30);
		expect(handoff.flush()).toBe(true);
		expect(emitted).toEqual([{ value: 'typed', key: 'a', waited: 30 }]);
		// Nothing left: the timer is gone, a second flush hands nothing over.
		expect(handoff.flush()).toBe(false);
		clock.advance(5000);
		expect(emitted).toHaveLength(1);
	});

	it('reads the text when it hands it over, not when the key was typed', () => {
		let text = 'a';
		handoff.changed('doc', LARGE, () => text);
		text = 'ab';
		handoff.changed('doc', LARGE, () => text);
		text = 'abc';
		handoff.flush();
		expect(emitted.map((e) => e.value)).toEqual(['abc']);
	});

	it('a change to another document hands the waiting one over first, as its own', () => {
		handoff.changed('a', LARGE, () => 'text of a');
		handoff.changed('b', LARGE, () => 'text of b');
		expect(emitted).toEqual([{ value: 'text of a', key: 'a', waited: 0 }]);
		expect(handoff.pendingKey).toBe('b');
	});

	it('a large text that shrinks below the limit is handed over at once', () => {
		handoff.changed('a', LARGE, () => 'large');
		expect(handoff.changed('a', SMALL, () => 'small now')).toBe('now');
		expect(emitted.map((e) => e.value)).toEqual(['small now']);
		expect(handoff.pendingKey).toBeNull();
		expect(clock.pending).toBe(0);
	});

	it('cancel forgets the waiting edits (the text was replaced as a whole), only for the document named', () => {
		handoff.changed('a', LARGE, () => 'typed');
		handoff.cancel('b');
		expect(handoff.pendingKey).toBe('a');
		handoff.cancel('a');
		expect(handoff.pendingKey).toBeNull();
		clock.advance(5000);
		expect(handoff.flush()).toBe(false);
		expect(emitted).toEqual([]);
	});
});
