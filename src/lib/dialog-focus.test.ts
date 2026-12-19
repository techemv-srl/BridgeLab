import { describe, it, expect, afterEach, vi } from 'vitest';
import { dialogFocus, openDialogCount, watchFocus } from './dialog-focus';

// Just enough of a DOM for the action: elements in a tree, a document that
// knows which one has the focus, and a window that delivers keys and frames.

class FakeWindow {
	listeners: Array<(e: KeyboardEvent) => void> = [];
	frames = new Map<number, () => void>();
	private nextFrame = 1;
	addEventListener(_type: string, fn: (e: KeyboardEvent) => void) { this.listeners.push(fn); }
	removeEventListener(_type: string, fn: (e: KeyboardEvent) => void) { this.listeners = this.listeners.filter((l) => l !== fn); }
	requestAnimationFrame(fn: () => void) { const id = this.nextFrame++; this.frames.set(id, fn); return id; }
	cancelAnimationFrame(id: number) { this.frames.delete(id); }
	runFrames() { const f = [...this.frames.values()]; this.frames.clear(); f.forEach((fn) => fn()); }
	/** A key pressed where the focus is: what the window's listeners make of it. */
	key(key: string, mods: { shiftKey?: boolean; usedInside?: boolean; code?: string } = {}) {
		const e = {
			key, code: mods.code ?? key, shiftKey: !!mods.shiftKey, ctrlKey: false, altKey: false, metaKey: false, isComposing: false,
			defaultPrevented: !!mods.usedInside,
			preventDefault() { this.defaultPrevented = true; },
		};
		for (const l of [...this.listeners]) l(e as unknown as KeyboardEvent);
		return e;
	}
}

class FakeDocument {
	defaultView = new FakeWindow();
	body: FakeElement;
	activeElement: FakeElement;
	focusListeners: Array<(e: { target: FakeElement }) => void> = [];
	constructor() {
		this.body = new FakeElement(this, 'body');
		this.body.connected = true;
		this.activeElement = this.body;
	}
	addEventListener(type: string, fn: (e: { target: FakeElement }) => void) { if (type === 'focusin') this.focusListeners.push(fn); }
}

class FakeElement {
	children: FakeElement[] = [];
	parent: FakeElement | null = null;
	connected = false;
	attrs = new Map<string, string>();
	style: Record<string, string> = {};
	constructor(public ownerDocument: FakeDocument, public name: string, public tabbable = false, public autofocus = false) {}
	get isConnected(): boolean {
		for (let n: FakeElement | null = this; n; n = n.parent) if (n.connected) return true;
		return false;
	}
	append(...kids: FakeElement[]) { for (const k of kids) { k.parent = this; this.children.push(k); } return this; }
	remove() { if (this.parent) this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = null; if (!this.isConnected && this.contains(this.ownerDocument.activeElement)) this.ownerDocument.activeElement = this.ownerDocument.body; }
	contains(other: FakeElement | null): boolean { for (let n = other; n; n = n.parent) if (n === this) return true; return false; }
	focus() {
		if (this.ownerDocument.activeElement === this) return;
		this.ownerDocument.activeElement = this;
		for (const l of this.ownerDocument.focusListeners) l({ target: this });
	}
	blur() { if (this.ownerDocument.activeElement === this) this.ownerDocument.activeElement = this.ownerDocument.body; }
	hasAttribute(n: string) { return this.attrs.has(n); }
	setAttribute(n: string, v: string) { this.attrs.set(n, v); }
	private all(): FakeElement[] { return this.children.flatMap((c) => [c, ...c.all()]); }
	querySelector(sel: string) { return sel.includes('autofocus') ? this.all().find((e) => e.autofocus) ?? null : null; }
	querySelectorAll() { return this.all().filter((e) => e.tabbable); }
	getClientRects() { return [{}]; }
}

let doc: FakeDocument;
let editor: FakeElement;
const opened: Array<{ node: FakeElement; action: ReturnType<typeof dialogFocus> }> = [];

function setup() {
	doc = new FakeDocument();
	// As the module does for the page when it loads.
	watchFocus(doc as unknown as Document);
	editor = new FakeElement(doc, 'monaco-textarea', true);
	doc.body.append(editor);
	editor.focus();
}

/** Mount a dialog box holding `kids`, with the action on it. */
function openDialog(kids: FakeElement[], options?: Parameters<typeof dialogFocus>[1]) {
	const node = new FakeElement(doc, 'dialog').append(...kids);
	doc.body.append(node);
	const action = dialogFocus(node as unknown as HTMLElement, options);
	opened.push({ node, action });
	return { node, action };
}

/** Unmount it as Svelte does: the elements go, then the action. */
function closeDialog(d: { node: FakeElement; action: ReturnType<typeof dialogFocus> }) {
	d.node.remove();
	d.action.destroy();
	opened.splice(opened.indexOf(d), 1);
}

afterEach(async () => {
	for (const d of [...opened].reverse()) closeDialog(d);
	// The moment a closing dialog hands its focus target over passes.
	await new Promise((resolve) => setTimeout(resolve, 0));
});

describe('dialogFocus', () => {
	it('takes the focus from the editor as the dialog opens and gives it back as it closes', () => {
		setup();
		const ok = new FakeElement(doc, 'ok', true);
		const d = openDialog([ok]);
		// Keys no longer go to the editor: the box has them (nothing in it
		// asked for the focus), and it can be focused.
		expect(doc.activeElement).toBe(d.node);
		expect(d.node.attrs.get('tabindex')).toBe('-1');
		closeDialog(d);
		expect(doc.activeElement).toBe(editor);
		expect(openDialogCount()).toBe(0);
	});

	it('focuses the control marked autofocus, and leaves a field the dialog focused itself', () => {
		setup();
		const search = new FakeElement(doc, 'search', true, true);
		const a = openDialog([new FakeElement(doc, 'close', true), search]);
		expect(doc.activeElement).toBe(search);
		closeDialog(a);
		expect(doc.activeElement).toBe(editor);
		const field = new FakeElement(doc, 'field', true);
		const node = new FakeElement(doc, 'dialog').append(field);
		doc.body.append(node);
		field.focus();
		const action = dialogFocus(node as unknown as HTMLElement);
		const d = { node, action };
		opened.push(d);
		expect(doc.activeElement).toBe(field);
		closeDialog(d);
		expect(doc.activeElement).toBe(editor);
	});

	it('a dialog whose own field took the focus before it started gives it back to the editor', () => {
		// New from Template, Test Case Library and Sample Messages focus
		// their search box as they are drawn, before the action on the box
		// around it starts: the focus was then taken to be in the search
		// box, and went nowhere when the dialog closed.
		setup();
		const search = new FakeElement(doc, 'search', true);
		const node = new FakeElement(doc, 'dialog').append(new FakeElement(doc, 'close', true), search);
		doc.body.append(node);
		search.focus();
		const d = { node, action: dialogFocus(node as unknown as HTMLElement) };
		opened.push(d);
		expect(doc.activeElement).toBe(search);
		closeDialog(d);
		expect(doc.activeElement).toBe(editor);
	});

	it('a dialog that let go of the focus before it started gives it back to the editor', () => {
		// License Activation blurs the editor as it is drawn, then focuses
		// its key field a frame later.
		setup();
		const key = new FakeElement(doc, 'key', true);
		const node = new FakeElement(doc, 'dialog').append(key);
		doc.body.append(node);
		editor.blur();
		const d = { node, action: dialogFocus(node as unknown as HTMLElement) };
		opened.push(d);
		key.focus();
		closeDialog(d);
		expect(doc.activeElement).toBe(editor);
	});

	it('a dialog over another, whose own field took the focus first, leaves it in the one below', () => {
		setup();
		const below = openDialog([new FakeElement(doc, 'cancel', true)]);
		const search = new FakeElement(doc, 'search', true);
		const node = new FakeElement(doc, 'dialog').append(search);
		doc.body.append(node);
		search.focus();
		const above = { node, action: dialogFocus(node as unknown as HTMLElement) };
		opened.push(above);
		closeDialog(above);
		expect(doc.activeElement).toBe(below.node);
		closeDialog(below);
		expect(doc.activeElement).toBe(editor);
	});

	it('what had the focus inside a dialog is not where a later one goes back to', () => {
		setup();
		const tree = new FakeElement(doc, 'tree', true);
		doc.body.append(tree);
		tree.focus();
		const settings = openDialog([]);
		const button = new FakeElement(doc, 'button', true);
		settings.node.append(button);
		button.focus();
		// A second dialog over Settings, focusing nothing of its own and
		// finding the page focused: it goes back into Settings.
		doc.body.focus();
		const box = openDialog([]);
		closeDialog(box);
		expect(doc.activeElement).toBe(settings.node);
		closeDialog(settings);
		expect(doc.activeElement).toBe(tree);
	});

	it('takes the focus again after the frame if the editor took it back', () => {
		setup();
		const d = openDialog([new FakeElement(doc, 'ok', true)]);
		editor.focus();
		doc.defaultView.runFrames();
		expect(doc.activeElement).toBe(d.node);
	});

	it('closes on Escape, unless something inside used the key', () => {
		setup();
		let closed = 0;
		openDialog([new FakeElement(doc, 'ok', true)], { onEscape: () => { closed++; } });
		const used = doc.defaultView.key('Escape', { usedInside: true });
		expect(closed).toBe(0);
		expect(used.defaultPrevented).toBe(true);
		const e = doc.defaultView.key('Escape');
		expect(closed).toBe(1);
		expect(e.defaultPrevented).toBe(true);
		doc.defaultView.key('a');
		expect(closed).toBe(1);
	});

	it('only the dialog on top answers Escape: a message box over Settings closes first', () => {
		setup();
		let settingsClosed = 0;
		const settings = openDialog([new FakeElement(doc, 'cancel', true)], { onEscape: () => { settingsClosed++; } });
		// The message box handles Escape itself: no onEscape.
		const box = openDialog([new FakeElement(doc, 'ok', true, true)]);
		doc.defaultView.key('Escape');
		expect(settingsClosed).toBe(0);
		closeDialog(box);
		expect(doc.activeElement).toBe(settings.node);
		doc.defaultView.key('Escape');
		expect(settingsClosed).toBe(1);
	});

	it('keeps Tab and Shift+Tab among the dialog controls', () => {
		setup();
		const first = new FakeElement(doc, 'first', true);
		const middle = new FakeElement(doc, 'middle', true);
		const last = new FakeElement(doc, 'last', true);
		const d = openDialog([first, middle, last]);
		// From the box, Tab goes on to the first control as the browser does.
		expect(doc.defaultView.key('Tab').defaultPrevented).toBe(false);
		last.focus();
		const wrapped = doc.defaultView.key('Tab');
		expect(wrapped.defaultPrevented).toBe(true);
		expect(doc.activeElement).toBe(first);
		doc.defaultView.key('Tab', { shiftKey: true });
		expect(doc.activeElement).toBe(last);
		middle.focus();
		expect(doc.defaultView.key('Tab').defaultPrevented).toBe(false);
		// Focus somehow behind the dialog: Tab brings it back in.
		editor.focus();
		doc.defaultView.key('Tab');
		expect(doc.activeElement).toBe(first);
		d.node.focus();
		doc.defaultView.key('Tab', { shiftKey: true });
		expect(doc.activeElement).toBe(last);
		// Shift+Tab as WebKitGTK may give it: key "Unidentified", code "Tab".
		first.focus();
		const iso = doc.defaultView.key('Unidentified', { shiftKey: true, code: 'Tab' });
		expect(iso.defaultPrevented).toBe(true);
		expect(doc.activeElement).toBe(last);
	});

	it('a dialog opened from another gives the focus back to the editor, where the first came from', () => {
		setup();
		const licence = new FakeElement(doc, 'licence', true);
		const settings = openDialog([licence]);
		licence.focus();
		const activation = openDialog([new FakeElement(doc, 'key', true, true)]);
		// Settings closes as the licence dialog opens: the focus stays there.
		closeDialog(settings);
		expect(doc.activeElement?.name).toBe('key');
		closeDialog(activation);
		expect(doc.activeElement).toBe(editor);
	});

	it('the same when the second dialog opens before the first one\'s action ends, with nothing focused', () => {
		// Svelte may draw the licence dialog after Settings' elements went
		// (the focus on the page itself) but end Settings' action later.
		setup();
		const button = new FakeElement(doc, 'activate', true);
		const settings = openDialog([button]);
		button.focus();
		settings.node.remove();
		expect(doc.activeElement).toBe(doc.body);
		const activation = openDialog([new FakeElement(doc, 'key', true, true)]);
		settings.action.destroy();
		opened.splice(opened.indexOf(settings), 1);
		// The licence dialog keeps the keys...
		expect(doc.activeElement?.name).toBe('key');
		closeDialog(activation);
		// ...and gives them to the editor, where Settings came from.
		expect(doc.activeElement).toBe(editor);
	});

	it('a dialog opening as another closes, whose own field blurred the editor first, still goes back to the editor', () => {
		// Settings closes and gives the focus back to the editor; the licence
		// dialog's field takes it away before the dialog's action starts.
		vi.useFakeTimers();
		try {
			setup();
			const settings = openDialog([new FakeElement(doc, 'activate', true)]);
			closeDialog(settings);
			expect(doc.activeElement).toBe(editor);
			editor.blur();
			const activation = openDialog([new FakeElement(doc, 'key', true, true)]);
			closeDialog(activation);
			expect(doc.activeElement).toBe(editor);
			// Later, a dialog opened with nothing focused goes back to what
			// last had the focus outside a dialog...
			vi.runAllTimers();
			editor.blur();
			const later = openDialog([new FakeElement(doc, 'ok', true)]);
			closeDialog(later);
			expect(doc.activeElement).toBe(editor);
			// ...and, with that gone from the page, leaves the focus where it is.
			editor.blur();
			editor.remove();
			const last = openDialog([new FakeElement(doc, 'ok', true)]);
			closeDialog(last);
			expect(doc.activeElement).toBe(doc.body);
		} finally {
			vi.useRealTimers();
		}
	});

	it('a dialog that closes under another one leaves the focus in the one on top', () => {
		setup();
		const below = openDialog([new FakeElement(doc, 'cancel', true)]);
		const above = openDialog([new FakeElement(doc, 'ok', true)]);
		doc.body.focus();
		closeDialog(below);
		expect(doc.activeElement).toBe(above.node);
		closeDialog(above);
		expect(doc.activeElement).toBe(editor);
	});

	it('leaves the focus where it went if it is no longer in the dialog', () => {
		setup();
		const d = openDialog([new FakeElement(doc, 'ok', true)]);
		const tree = new FakeElement(doc, 'tree', true);
		doc.body.append(tree);
		tree.focus();
		closeDialog(d);
		expect(doc.activeElement).toBe(tree);
	});
});
