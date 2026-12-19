import { describe, it, expect, vi } from 'vitest';
import { receiveLaunchFiles, type LaunchFileSource } from './launch-files';

/** A source whose launch files are `launch`; `forward` plays a later
 *  launch handing its files over. */
function source(launch: string[]) {
	let handler: ((paths: string[]) => void) | null = null;
	const order: string[] = [];
	const src: LaunchFileSource = {
		listen: async (h) => {
			order.push('listen');
			handler = h;
		},
		drain: async () => {
			order.push('drain');
			return launch;
		},
	};
	return { src, order, forward: (paths: string[]) => handler?.(paths) };
}

/** Lets pending promise callbacks run. */
const settle = () => new Promise((r) => setTimeout(r, 0));

describe('receiveLaunchFiles', () => {
	it('returns while a launch file is still opening, so startup goes on', async () => {
		// An open that never ends (a share that stopped answering, the
		// question before a large file left open) held up the rest of
		// startup: the close request, the licence, the shortcuts.
		const { src } = source(['/share/stuck.hl7', '/tmp/next.hl7']);
		const open = vi.fn(() => new Promise<void>(() => {}));
		const done = await Promise.race([
			receiveLaunchFiles(src, open).then(() => 'returned'),
			new Promise((r) => setTimeout(() => r('still waiting'), 200)),
		]);
		expect(done).toBe('returned');
		expect(open).toHaveBeenCalledWith('/share/stuck.hl7');
	});

	it('listens before it drains, and opens each list in order, one file at a time', async () => {
		const { src, order, forward } = source(['a.hl7', 'b.hl7']);
		const opened: string[] = [];
		const finish: Array<() => void> = [];
		const open = vi.fn((p: string) => {
			opened.push(p);
			return new Promise<void>((r) => finish.push(r));
		});
		await receiveLaunchFiles(src, open);
		expect(order).toEqual(['listen', 'drain']);
		await settle();
		expect(opened).toEqual(['a.hl7']);
		finish.shift()!();
		await settle();
		expect(opened).toEqual(['a.hl7', 'b.hl7']);
		// A later launch's files open too, even while this list waits.
		forward(['c.hl7']);
		await settle();
		expect(opened).toEqual(['a.hl7', 'b.hl7', 'c.hl7']);
	});

	it('goes on to the next file when one fails', async () => {
		const { src } = source(['bad.hl7', 'good.hl7']);
		const opened: string[] = [];
		const open = vi.fn(async (p: string) => {
			if (p === 'bad.hl7') throw new Error('unreadable');
			opened.push(p);
		});
		await receiveLaunchFiles(src, open);
		await settle();
		expect(opened).toEqual(['good.hl7']);
	});
});
