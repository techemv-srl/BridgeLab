import { describe, it, expect } from 'vitest';
import { afterHandOver, pressOutsideEditor } from './edit-handoff';

describe('afterHandOver', () => {
	it('runs every action after the hand-off, keeping the ids', () => {
		const order: string[] = [];
		const actions = afterHandOver({
			'file.save': () => order.push('save'),
			'tools.validate': () => order.push('validate'),
		}, () => order.push('flush'));
		expect(Object.keys(actions)).toEqual(['file.save', 'tools.validate']);
		actions['file.save']();
		actions['tools.validate']();
		expect(order).toEqual(['flush', 'save', 'flush', 'validate']);
	});
});

describe('pressOutsideEditor', () => {
	const el = (inEditor: boolean) => ({ closest: (sel: string) => (sel === '.monaco-editor' && inEditor ? {} : null) });

	it('a press in the editor goes on editing; anywhere else it may need the text', () => {
		expect(pressOutsideEditor(el(true) as unknown as EventTarget)).toBe(false);
		expect(pressOutsideEditor(el(false) as unknown as EventTarget)).toBe(true);
	});

	it('a target that is no element (the window, a text node) counts as outside', () => {
		expect(pressOutsideEditor(null)).toBe(true);
		expect(pressOutsideEditor({} as EventTarget)).toBe(true);
	});
});
