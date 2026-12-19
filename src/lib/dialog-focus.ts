/**
 * Keyboard focus for a modal dialog.
 *
 * A dialog opened from the editor (a shortcut, or a menu, which keeps the
 * editor's focus for its Edit commands) used to leave the focus in the
 * editor behind it: what was typed "into" the dialog changed the message,
 * Tab inserted a tab, Enter split a segment, and the editor took Escape,
 * so the dialog stayed open.
 *
 * `use:dialogFocus` on a dialog's box moves the focus into it as it opens
 * (to an element marked `autofocus` or `data-autofocus`, or to a field the
 * dialog focuses itself, otherwise to the box), keeps Tab and Shift+Tab
 * among its controls, closes it on Escape when given `onEscape`, and gives
 * the focus back to where it was (the editor, most often) when it closes.
 * Only the dialog on top acts on a key: a message box over Settings takes
 * Escape for itself.
 *
 * A dialog can move the focus before the action starts: the template,
 * sample and test case searches focus themselves as they are drawn, and
 * the licence dialog lets go of the focus. By then the action cannot see
 * where the focus was, so the module follows the focus on the page all
 * along: such a dialog goes back to the element that last had the focus
 * outside any dialog.
 */

export interface DialogFocusOptions {
	/** Close the dialog: Escape calls it, unless something inside already
	 *  used the key (a shortcut being recorded, an open list). Left out
	 *  for dialogs that handle Escape themselves. */
	onEscape?: () => void;
}

/** What the action needs of an element; a DOM element has it all. */
export interface FocusTarget {
	focus(options?: { preventScroll?: boolean }): void;
	blur?(): void;
	readonly isConnected: boolean;
}

interface Entry {
	node: HTMLElement;
	/** Where the focus was when the dialog opened, to go back to. */
	previous: FocusTarget | null;
	options: DialogFocusOptions;
}

/** The dialogs open now, the last one on top. */
const open: Entry[] = [];

/** Where a dialog that just closed gave the focus back, for a dialog that
 *  opens at the same moment and finds nothing focused: Settings closes as
 *  the licence dialog opens, whose own field may have taken the focus
 *  first. Forgotten once the moment has passed. */
let handedBack: FocusTarget | null = null;

/** The elements that last had the focus outside any open dialog, the
 *  latest last, per document. */
const recent = new WeakMap<Document, FocusTarget[]>();
const RECENT = 8;

/** Follow where the focus goes in `doc`; done for the page as this module
 *  loads, and by a dialog for its own document. */
export function watchFocus(doc: Document): void {
	if (recent.has(doc)) return;
	const list: FocusTarget[] = [];
	recent.set(doc, list);
	doc.addEventListener('focusin', (e) => {
		const el = e.target;
		if (!isFocusTarget(el) || el === doc.body) return;
		if (open.some((o) => o.node.contains(el as unknown as Node))) return;
		const at = list.indexOf(el);
		if (at >= 0) list.splice(at, 1);
		list.push(el);
		// Elements gone from the page are of no more use.
		for (let i = list.length - 1; i >= 0; i--) if (!list[i].isConnected) list.splice(i, 1);
		if (list.length > RECENT) list.splice(0, list.length - RECENT);
	}, true);
}

if (typeof document !== 'undefined') watchFocus(document);

/** The element that last had the focus outside any open dialog and
 *  outside `node`, still on the page. */
function lastOutside(doc: Document, node: HTMLElement): FocusTarget | null {
	const list = recent.get(doc) ?? [];
	for (let i = list.length - 1; i >= 0; i--) {
		const el = list[i];
		const at = el as unknown as Node;
		if (el.isConnected && !node.contains(at) && !open.some((o) => o.node.contains(at))) return el;
	}
	return null;
}

/** How many dialogs are open (tests). */
export function openDialogCount(): number {
	return open.length;
}

const FOCUSABLE = [
	'a[href]', 'button:not([disabled])', 'input:not([disabled]):not([type="hidden"])', 'select:not([disabled])',
	'textarea:not([disabled])', '[tabindex]:not([tabindex="-1"])', '[contenteditable="true"]',
].join(', ');

/** The controls of `node` that Tab reaches, in order; hidden ones left out. */
function tabbable(node: HTMLElement): HTMLElement[] {
	return [...node.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.getClientRects().length > 0);
}

function isFocusTarget(el: unknown): el is FocusTarget {
	return !!el && typeof (el as FocusTarget).focus === 'function';
}

export function dialogFocus(node: HTMLElement, options: DialogFocusOptions = {}) {
	const doc = node.ownerDocument;
	const win = doc.defaultView;
	watchFocus(doc);
	const before = doc.activeElement;
	// Not a field of this dialog that took the focus before the action
	// started, nor the page itself: that would leave nothing to go back to.
	const fromBefore = before && before !== doc.body && isFocusTarget(before) && !node.contains(before) ? before : null;
	const entry: Entry = {
		node,
		previous: fromBefore ?? (handedBack?.isConnected ? handedBack : null) ?? lastOutside(doc, node),
		options,
	};
	open.push(entry);

	// The box itself can take the focus when nothing inside asks for it:
	// keys then go nowhere, Tab goes to its first control.
	if (!node.hasAttribute('tabindex')) {
		node.setAttribute('tabindex', '-1');
		node.style.outline = 'none';
	}

	const take = () => {
		if (!node.isConnected) return;
		const now = doc.activeElement;
		if (now && node.contains(now)) return;
		if (now && now !== doc.body && isFocusTarget(now)) now.blur?.();
		const target = node.querySelector<HTMLElement>('[autofocus], [data-autofocus]') ?? node;
		target.focus({ preventScroll: true });
	};
	take();
	// Once more after the dialog is drawn: the editor can take the focus
	// back while the key or click that opened the dialog is still handled.
	const frame = win?.requestAnimationFrame?.(take);

	const onKeydown = (e: KeyboardEvent) => {
		if (open[open.length - 1] !== entry || e.defaultPrevented || e.isComposing) return;
		if (e.key === 'Escape') {
			if (!entry.options.onEscape) return;
			e.preventDefault();
			entry.options.onEscape();
		} else if ((e.key === 'Tab' || e.code === 'Tab') && !e.ctrlKey && !e.altKey && !e.metaKey) {
			// By its code too: WebKitGTK can give Shift+Tab (ISO_Left_Tab)
			// the key "Unidentified".
			const items = tabbable(node);
			const now = doc.activeElement;
			const inside = !!now && node.contains(now);
			if (items.length === 0) {
				e.preventDefault();
				node.focus({ preventScroll: true });
				return;
			}
			const first = items[0];
			const last = items[items.length - 1];
			if (!inside) {
				e.preventDefault();
				(e.shiftKey ? last : first).focus();
			} else if (e.shiftKey && (now === first || now === node)) {
				e.preventDefault();
				last.focus();
			} else if (!e.shiftKey && now === last) {
				e.preventDefault();
				first.focus();
			}
		}
	};
	// On the window, after the handlers of the elements inside (which Svelte
	// runs from the document): a key one of them used is left alone.
	win?.addEventListener('keydown', onKeydown);

	return {
		update(next: DialogFocusOptions = {}) {
			entry.options = next;
		},
		destroy() {
			if (frame !== undefined) win?.cancelAnimationFrame?.(frame);
			win?.removeEventListener('keydown', onKeydown);
			const at = open.indexOf(entry);
			if (at >= 0) open.splice(at, 1);
			// A dialog opened from this one (Settings → licence) goes back
			// to where this one came from: one that had the focus from
			// inside it, or none at all because it opened as this one's
			// elements went.
			open.forEach((other, i) => {
				const fromHere = other.previous ? node.contains(other.previous as unknown as Node) : i >= at;
				if (fromHere) other.previous = entry.previous;
			});
			// Back where it was, unless the focus went somewhere else since
			// (another dialog, a tab the dialog opened that took it). With a
			// dialog still open on top, the focus stays in that one.
			if (entry.previous) {
				const given = entry.previous;
				handedBack = given;
				setTimeout(() => { if (handedBack === given) handedBack = null; }, 0);
			}
			const now = doc.activeElement;
			const lost = !now || now === doc.body || node.contains(now) || !now.isConnected;
			if (!lost) return;
			const top = open[open.length - 1];
			const back = entry.previous?.isConnected && (!top || top.node.contains(entry.previous as unknown as Node)) ? entry.previous : null;
			const target = back ?? (top ? top.node.querySelector<HTMLElement>('[autofocus], [data-autofocus]') ?? top.node : null);
			target?.focus({ preventScroll: true });
		},
	};
}
