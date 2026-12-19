import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { messageStore } from './messages.svelte';
import type { ParseResult } from '#lib/types/hl7.ts';
import { setLocale } from '#lib/i18n/index.ts';

// The store never inspects the parse result's internals — an opaque
// placeholder keeps these tests decoupled from the ParseResult shape.
const fakeParse = () => ({ marker: Math.random() }) as unknown as ParseResult;

beforeEach(() => {
	messageStore.closeAllTabs();
});

describe('newTab', () => {
	it('creates an empty Untitled tab and activates it', () => {
		const id = messageStore.newTab();
		expect(messageStore.tabs).toHaveLength(1);
		expect(messageStore.activeTabId).toBe(id);
		expect(messageStore.activeTab?.label).toBe('Untitled');
		expect(messageStore.activeTab?.content).toBe('');
		expect(messageStore.activeTab?.isModified).toBe(false);
	});

	it('assigns unique ids across calls', () => {
		const a = messageStore.newTab();
		const b = messageStore.newTab();
		expect(a).not.toBe(b);
	});

	it('an Untitled tab follows the language; a file or a given name does not, even "Untitled"', () => {
		try {
			messageStore.newTab();
			const named = messageStore.newTab();
			messageStore.setLabel(named, 'ADT^A01');
			// A test case, template or sample may well be called so.
			const caseTab = messageStore.newTab();
			messageStore.setLabel(caseTab, 'Untitled');
			const anon = messageStore.newTab();
			messageStore.setLabel(anon, 'Anonymized', 'tab.anonymized');
			messageStore.openMessage(fakeParse(), '/tmp/Untitled', 'MSH|');
			setLocale('it');
			expect(messageStore.tabs.map((t) => t.label)).toEqual(['Senza titolo', 'ADT^A01', 'Untitled', 'Anonimizzato', 'Untitled']);
			setLocale('de');
			expect(messageStore.tabs[0].label).toBe('Unbenannt');
			expect(messageStore.tabs[2].label).toBe('Untitled');
		} finally {
			setLocale('en');
		}
	});

	it('the session keeps which names the app gave: Untitled comes back in the current language, a name as it was', () => {
		try {
			messageStore.newTab();
			const caseTab = messageStore.newTab();
			messageStore.setLabel(caseTab, 'Untitled');
			const saved = messageStore.serializeSession();
			expect(saved.map((s) => s.label)).toEqual(['', 'Untitled']);
			setLocale('fr');
			messageStore.restoreSession(saved);
			expect(messageStore.tabs.map((t) => t.label)).toEqual(['Sans titre', 'Untitled']);
			// An older session stored the text: it is left as it was.
			messageStore.restoreSession([{ tab_order: 0, label: 'Senza titolo', file_path: null, content: '', is_modified: false, is_active: true, cursor_line: 1, cursor_column: 1 }]);
			setLocale('de');
			expect(messageStore.tabs[0].label).toBe('Senza titolo');
		} finally {
			setLocale('en');
		}
	});
});

describe('openMessage', () => {
	it('derives the label from a unix path', () => {
		messageStore.openMessage(fakeParse(), '/data/msgs/adt_a01.hl7', 'MSH|...');
		expect(messageStore.activeTab?.label).toBe('adt_a01.hl7');
	});

	it('derives the label from a windows path', () => {
		messageStore.openMessage(fakeParse(), 'C:\\data\\msgs\\oru_r01.hl7', 'MSH|...');
		expect(messageStore.activeTab?.label).toBe('oru_r01.hl7');
	});

	it('reactivates the existing tab instead of duplicating an open file', () => {
		const first = messageStore.openMessage(fakeParse(), '/tmp/a.hl7', 'MSH|1');
		messageStore.newTab();
		const second = messageStore.openMessage(fakeParse(), '/tmp/a.hl7', 'MSH|2');
		expect(second).toBe(first);
		expect(messageStore.tabs).toHaveLength(2);
		expect(messageStore.activeTabId).toBe(first);
	});

	it('always creates a new tab for pasted content (no file path)', () => {
		messageStore.openMessage(fakeParse(), null, 'MSH|1');
		messageStore.openMessage(fakeParse(), null, 'MSH|1');
		expect(messageStore.tabs).toHaveLength(2);
	});
});

describe('content and parse updates', () => {
	it('updateContent marks the tab modified', () => {
		const id = messageStore.newTab();
		messageStore.updateContent(id, 'MSH|edited');
		expect(messageStore.activeTab?.content).toBe('MSH|edited');
		expect(messageStore.activeTab?.isModified).toBe(true);
	});

	it('updateParseResult keeps editor content unless truncatedText is given', () => {
		const id = messageStore.newTab();
		messageStore.updateContent(id, 'user is typing');
		messageStore.updateParseResult(id, fakeParse());
		expect(messageStore.activeTab?.content).toBe('user is typing');

		messageStore.updateParseResult(id, fakeParse(), 'truncated view');
		expect(messageStore.activeTab?.content).toBe('truncated view');
	});

	it('updateCursor tracks position', () => {
		const id = messageStore.newTab();
		messageStore.updateCursor(id, 7, 42);
		expect(messageStore.activeTab?.cursorLine).toBe(7);
		expect(messageStore.activeTab?.cursorColumn).toBe(42);
	});

	it('ignores updates for unknown tab ids', () => {
		messageStore.newTab();
		messageStore.updateContent('tab-does-not-exist', 'x');
		expect(messageStore.activeTab?.content).toBe('');
	});
});

describe('markSaved', () => {
	it('clears the modified flag', () => {
		const id = messageStore.newTab();
		messageStore.updateContent(id, 'MSH|x');
		messageStore.markSaved(id);
		expect(messageStore.activeTab?.isModified).toBe(false);
		expect(messageStore.activeTab?.filePath).toBeNull();
	});

	it('adopts the new path and label on save-as', () => {
		const id = messageStore.newTab();
		messageStore.markSaved(id, '/exports/renamed.hl7');
		expect(messageStore.activeTab?.filePath).toBe('/exports/renamed.hl7');
		expect(messageStore.activeTab?.label).toBe('renamed.hl7');
	});
});

describe('closeTab', () => {
	it('activates the tab that took the closed tab position', () => {
		const a = messageStore.newTab();
		const b = messageStore.newTab();
		const c = messageStore.newTab();
		messageStore.setActiveTab(b);
		const next = messageStore.closeTab(b);
		expect(next).toBe(c);
		expect(messageStore.tabs.map((t) => t.id)).toEqual([a, c]);
	});

	it('falls back to the previous tab when the last tab is closed', () => {
		const a = messageStore.newTab();
		const b = messageStore.newTab();
		const next = messageStore.closeTab(b);
		expect(next).toBe(a);
	});

	it('returns null when the only tab is closed', () => {
		const a = messageStore.newTab();
		expect(messageStore.closeTab(a)).toBeNull();
		expect(messageStore.tabs).toHaveLength(0);
	});

	it('keeps the active tab when a background tab is closed', () => {
		const a = messageStore.newTab();
		const b = messageStore.newTab();
		expect(messageStore.closeTab(a)).toBe(b);
		expect(messageStore.activeTabId).toBe(b);
	});

	it('is a no-op for unknown ids', () => {
		const a = messageStore.newTab();
		expect(messageStore.closeTab('nope')).toBe(a);
		expect(messageStore.tabs).toHaveLength(1);
	});
});

describe('bulk close and activation', () => {
	it('closeOtherTabs keeps only the given tab', () => {
		messageStore.newTab();
		const keep = messageStore.newTab();
		messageStore.newTab();
		messageStore.closeOtherTabs(keep);
		expect(messageStore.tabs.map((t) => t.id)).toEqual([keep]);
		expect(messageStore.activeTabId).toBe(keep);
	});

	it('setActiveTab ignores unknown ids', () => {
		const a = messageStore.newTab();
		messageStore.setActiveTab('ghost');
		expect(messageStore.activeTabId).toBe(a);
	});
});

describe('session persistence', () => {
	it('serializes order, active flag and cursor', () => {
		const a = messageStore.newTab();
		messageStore.updateContent(a, 'MSH|a');
		const b = messageStore.openMessage(fakeParse(), '/tmp/b.hl7', 'MSH|b');
		messageStore.updateCursor(b, 3, 9);
		messageStore.setActiveTab(a);

		const s = messageStore.serializeSession();
		expect(s).toHaveLength(2);
		expect(s[0]).toMatchObject({
			tab_order: 0, content: 'MSH|a', is_modified: true, is_active: true,
		});
		expect(s[1]).toMatchObject({
			tab_order: 1, file_path: '/tmp/b.hl7', label: 'b.hl7',
			is_active: false, cursor_line: 3, cursor_column: 9,
		});
	});

	it('restores tabs sorted by tab_order and reactivates the right one', () => {
		const restored = messageStore.restoreSession([
			{ tab_order: 1, label: 'second', file_path: null, content: 'B', is_modified: false, is_active: true, cursor_line: 1, cursor_column: 1 },
			{ tab_order: 0, label: 'first', file_path: '/x/first.hl7', content: 'A', is_modified: true, is_active: false, cursor_line: 2, cursor_column: 5 },
		]);
		expect(restored).toBe(true);
		expect(messageStore.tabs.map((t) => t.label)).toEqual(['first', 'second']);
		expect(messageStore.activeTab?.label).toBe('second');
		expect(messageStore.tabs[0].isModified).toBe(true);
		// parseResult is re-derived after restore, never persisted
		expect(messageStore.tabs.every((t) => t.parseResult === null)).toBe(true);
	});

	it('returns false for an empty session and leaves the store untouched', () => {
		messageStore.newTab();
		expect(messageStore.restoreSession([])).toBe(false);
		expect(messageStore.tabs).toHaveLength(1);
	});

	it('round-trips serialize → restore', () => {
		const a = messageStore.newTab();
		messageStore.updateContent(a, 'MSH|roundtrip');
		const snapshot = messageStore.serializeSession();

		messageStore.closeAllTabs();
		messageStore.restoreSession(snapshot);
		expect(messageStore.tabs).toHaveLength(1);
		expect(messageStore.activeTab?.content).toBe('MSH|roundtrip');
		expect(messageStore.activeTab?.isModified).toBe(true);
	});
});

describe('same file, same text', () => {
	it('finds an open file however its path is written', () => {
		const id = messageStore.openMessage(fakeParse(), '/tmp/x/a.hl7', 'MSH|1');
		expect(messageStore.openMessage(fakeParse(), '/tmp/x/../x/a.hl7', 'MSH|1')).toBe(id);
		expect(messageStore.tabs).toHaveLength(1);
	});

	it('setting the same text again is not an edit', () => {
		const id = messageStore.openMessage(fakeParse(), '/tmp/b.hl7', 'MSH|1');
		messageStore.updateContent(id, 'MSH|1');
		expect(messageStore.activeTab?.isModified).toBe(false);
	});
});

describe('session serialisation', () => {
	it('leaves out the text of large unedited file tabs, which restore reads from disk', async () => {
		const { messageStore, SESSION_INLINE_MAX } = await import('./messages.svelte');
		messageStore.closeAllTabs();
		const big = 'MSH|' + 'x'.repeat(SESSION_INLINE_MAX + 10);
		const a = messageStore.newTab();
		messageStore.updateContent(a, big);
		messageStore.markSaved(a, '/data/big.hl7');
		const b = messageStore.newTab();
		messageStore.updateContent(b, big); // edited, untitled: kept
		const [sa, sb] = messageStore.serializeSession();
		expect(sa.content).toBe('');
		expect(sb.content).toBe(big);
	});
});

describe('parseStale', () => {
	it('marks a parsed tab whose new text failed to parse, and clears on the next parse', () => {
		const id = messageStore.openMessage(fakeParse(), null, '{"resourceType":"Patient"}');
		messageStore.updateContent(id, '{"resourceType":"Patient",}');
		messageStore.markParseStale(id, 'trailing comma');
		expect(messageStore.activeTab?.parseStale).toBe('trailing comma');
		messageStore.updateParseResult(id, fakeParse());
		expect(messageStore.activeTab?.parseStale).toBeNull();
	});

	it('does nothing for a tab that was never parsed', () => {
		const id = messageStore.newTab();
		messageStore.markParseStale(id, 'bad');
		expect(messageStore.activeTab?.parseStale).toBeFalsy();
	});
});

describe('restored tabs being read', () => {
	it('say they are loading until the read and parse are done, failed or not', async () => {
		const id = messageStore.newTab();
		expect(messageStore.isLoading(id)).toBe(false);
		let finish!: () => void;
		const read = messageStore.trackLoad(id, new Promise<void>((r) => { finish = r; }));
		expect(messageStore.isLoading(id)).toBe(true);
		finish();
		await read;
		expect(messageStore.isLoading(id)).toBe(false);

		const failed = messageStore.trackLoad(id, Promise.reject(new Error('gone')));
		expect(messageStore.isLoading(id)).toBe(true);
		await failed.catch(() => {});
		expect(messageStore.isLoading(id)).toBe(false);
		expect(messageStore.isLoading(null)).toBe(false);
	});
});

describe('edits the editor hands over after a pause (a large text)', () => {
	/** Stands for the editor: the keys it holds of the tab it shows, not
	 *  handed over yet, and how it hands them over. */
	const editor = { pending: null as { tabId: string; text: string } | null };
	const type = (tabId: string, text: string, changed = true) => {
		editor.pending = { tabId, text };
		messageStore.markEdited(tabId, changed);
	};
	beforeEach(() => {
		editor.pending = null;
		messageStore.setFlusher(() => {
			const p = editor.pending;
			if (!p) return false;
			editor.pending = null;
			messageStore.updateContent(p.tabId, p.text);
			return true;
		});
	});
	afterEach(() => messageStore.setFlusher(null));

	const withList = (id: string) => messageStore.updateParseResult(id, { ...fakeParse(), list: { id: 'L1', count: 2, envelopes: 0, text_rows: 0, has_log: false, mode: 'current' } });

	it('a key marks the tab modified and its list out of date at once; the text follows', () => {
		const id = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|old');
		withList(id);
		expect(messageStore.activeTab?.listStale).toBe(false);
		type(id, 'MSH|new');
		const tab = messageStore.activeTab!;
		expect(tab.isModified).toBe(true);
		expect(tab.listStale).toBe(true);
		expect(tab.textPending).toBe(true);
		expect(tab.content).toBe('MSH|old');
		expect(messageStore.flushEdits()).toBe(true);
		expect(tab.content).toBe('MSH|new');
		expect(tab.textPending).toBe(false);
		expect(messageStore.flushEdits()).toBe(false);
	});

	it('an undo only marks the text as waiting: it may take back a fold, which changes nothing', () => {
		const id = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|same');
		withList(id);
		type(id, 'MSH|same', false);
		expect(messageStore.activeTab?.isModified).toBe(false);
		expect(messageStore.activeTab?.listStale).toBe(false);
		expect(messageStore.activeTab?.textPending).toBe(true);
		messageStore.flushEdits();
		expect(messageStore.activeTab?.isModified).toBe(false);
		expect(messageStore.activeTab?.textPending).toBe(false);
	});

	it('holds: a parse of the text is current only once no key waits', () => {
		const id = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|one');
		expect(messageStore.holds(id, 'MSH|one')).toBe(true);
		type(id, 'MSH|one two');
		// The tab still has the old text, but the editor has moved on.
		expect(messageStore.holds(id, 'MSH|one')).toBe(false);
		messageStore.flushEdits();
		expect(messageStore.holds(id, 'MSH|one two')).toBe(true);
		expect(messageStore.holds('no-such-tab', 'MSH|one two')).toBe(false);
	});

	it('a list made of the text before the waiting keys stays out of date', () => {
		const id = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|a');
		type(id, 'MSH|ab');
		withList(id);
		expect(messageStore.activeTab?.listStale).toBe(true);
		messageStore.setMessageList(id, { id: 'L2', count: 2, envelopes: 0, text_rows: 0, has_log: false, mode: 'whole' });
		expect(messageStore.activeTab?.listStale).toBe(true);
		// Nor does another message of it become the current one.
		const tab = messageStore.activeTab!;
		tab.messageList = { id: 'L3', count: 2, envelopes: 0, text_rows: 0, has_log: false, mode: 'current' };
		tab.listStale = false;
		const focus = { index: 1, line: 3, last_line: 4, col: 0, segment_lines: [0, 1] };
		expect(messageStore.setCurrentMessage(id, 'L3', { ...fakeParse(), focus })).toBe(false);
		// Handed over, the text is another than the list's: out of date
		// until the next parse brings the list of this text.
		messageStore.flushEdits();
		expect(messageStore.activeTab?.listStale).toBe(true);
		withList(id);
		expect(messageStore.activeTab?.listStale).toBe(false);
		expect(messageStore.setCurrentMessage(id, 'L1', { ...fakeParse(), focus })).toBe(true);
	});

	it('switching tabs hands the shown tab\'s keys over first, as that tab\'s', () => {
		const a = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|a');
		const b = messageStore.openMessage(fakeParse(), '/b.hl7', 'MSH|b');
		messageStore.setActiveTab(a);
		type(a, 'MSH|a typed');
		messageStore.setActiveTab(b);
		expect(messageStore.tabs.find((t) => t.id === a)?.content).toBe('MSH|a typed');
		expect(messageStore.tabs.find((t) => t.id === b)?.content).toBe('MSH|b');
	});

	it('a new tab, another file opened, or a tab closed hands the keys over first', () => {
		const a = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|a');
		type(a, 'MSH|a 1');
		messageStore.newTab();
		expect(messageStore.tabs.find((t) => t.id === a)?.content).toBe('MSH|a 1');

		messageStore.setActiveTab(a);
		type(a, 'MSH|a 2');
		messageStore.openMessage(fakeParse(), '/b.hl7', 'MSH|b');
		expect(messageStore.tabs.find((t) => t.id === a)?.content).toBe('MSH|a 2');

		messageStore.setActiveTab(a);
		type(a, 'MSH|a 3');
		// Closing another tab: the active one keeps its keys, handed over.
		messageStore.closeTab(messageStore.tabs[1].id);
		expect(messageStore.tabs.find((t) => t.id === a)?.content).toBe('MSH|a 3');
	});

	it('a save of the text marks the tab saved; keys typed while it was written keep it modified', () => {
		const id = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|a');
		type(id, 'MSH|ab');
		messageStore.flushEdits();
		messageStore.markSaved(id, undefined, 'MSH|ab');
		expect(messageStore.activeTab?.isModified).toBe(false);

		type(id, 'MSH|abc');
		messageStore.flushEdits();
		const saved = messageStore.activeTab!.content;
		type(id, 'MSH|abcd'); // during the write
		messageStore.markSaved(id, undefined, saved);
		expect(messageStore.activeTab?.isModified).toBe(true);
		messageStore.flushEdits();
		messageStore.markSaved(id, undefined, 'MSH|abc'); // an older write ending late
		expect(messageStore.activeTab?.isModified).toBe(true);
	});

	it('a text replaced as a whole (reloaded from disk) has no key waiting any more', () => {
		const id = messageStore.openMessage(fakeParse(), '/a.hl7', 'MSH|a');
		type(id, 'MSH|ab');
		messageStore.reloadFromDisk(id, 'MSH|disk', fakeParse(), undefined);
		// The editor drops its keys when it shows the reloaded text.
		editor.pending = null;
		expect(messageStore.holds(id, 'MSH|disk')).toBe(true);
	});
});

describe("a parse result's tree roots", () => {
	const parsed = (n: number, id = 'm1') => ({
		message_id: id, message_type: 'ORU^R01', format: 'HL7v2', version: '2.5', truncated_text: '', truncation_count: 0, file_size_bytes: 0, segment_count: n,
		tree_roots: Array.from({ length: n }, (_, i) => ({ id: `seg${i}`, label: `OBX (${i})`, value_preview: `OBX|${i}`, node_type: 'segment' as const, depth: 1, has_children: true, is_truncated: false, child_count: 5 })),
	}) as ParseResult;

	// See tree-roots-state.test.ts for why, in the window's own runtime.
	it('are kept as they came on every path that gives a tab its parse', () => {
		const first = parsed(2);
		const id = messageStore.openMessage(first, null, 'MSH|');
		expect(messageStore.activeTab!.parseResult!.tree_roots[1]).toBe(first.tree_roots[1]);
		expect(Object.getPrototypeOf(messageStore.activeTab!.parseResult!.tree_roots)).not.toBe(Array.prototype);
		const next = parsed(3, 'm2');
		messageStore.updateParseResult(id, next);
		expect(messageStore.activeTab!.parseResult!.tree_roots[2]).toBe(next.tree_roots[2]);
		expect(Object.getPrototypeOf(messageStore.activeTab!.parseResult!.tree_roots)).not.toBe(Array.prototype);
		expect(messageStore.activeTab!.parseResult!.message_id).toBe('m2');
	});
});
