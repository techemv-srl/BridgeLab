/**
 * When the app asks the editor for the keys of a large text it has not
 * handed over yet (it does so after a pause in typing: see
 * components/editor/handoff.ts and MessageStore.flushEdits).
 *
 * Besides each place that reads a tab's text (save, parse, the tools...),
 * two catch-alls: every keyboard shortcut, and every press outside the
 * editor (a button, the menu, a tab, a panel). The menu does not take the
 * focus, so leaving the editor is not always a blur.
 */

/** `actions`, each run once `flush` has handed the editor's waiting edits
 *  over: Ctrl+S right after typing saves what was typed. */
export function afterHandOver(actions: Record<string, () => void>, flush: () => unknown): Record<string, () => void> {
	return Object.fromEntries(Object.entries(actions).map(([id, run]) => [id, () => {
		flush();
		run();
	}]));
}

/** Whether a press on `target` is outside the editor: what it does may
 *  need the text. A press in the editor (its text, scroll bar, minimap,
 *  find widget) goes on editing. */
export function pressOutsideEditor(target: EventTarget | null): boolean {
	const el = target as { closest?: (selector: string) => unknown } | null;
	if (!el || typeof el.closest !== 'function') return true;
	return !el.closest('.monaco-editor');
}
