import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock('#lib/ipc/message-list.ts', async (importOriginal) => {
	const real = await importOriginal<typeof import('#lib/ipc/message-list.ts')>();
	return {
		...real,
		listQuery: vi.fn(),
		listLocate: vi.fn(async () => null),
		listLineMap: vi.fn(async () => ({ starts: [], ends: [], cols: [] })),
		listParseMessage: vi.fn(),
		listMessageText: vi.fn(async () => ''),
		listBuild: vi.fn(async () => null),
		listCellCondition: vi.fn(async () => null),
		listSaveMessages: vi.fn(),
		listExportCsv: vi.fn(),
	};
});

import { invoke } from '@tauri-apps/api/core';
import {
	listQuery, listLineMap, listBuild, listLocate, listMessageText, listParseMessage, listCellCondition, listSaveMessages, listExportCsv,
	type ListPage, type ListMessageRow, type ListQuery, type ListCondition, type ListColumn,
} from '#lib/ipc/message-list.ts';
import type { ListInfo, ParseResult } from '#lib/types/hl7.ts';
import { isTabFile, messageListStore as store, tabFileRefusal } from './message-list.svelte';
import { messageStore } from './messages.svelte';
import { editorOptionsStore } from './editor-options.svelte';
import { sweep, trackMessage } from './message-gc';

const info = (id: string, count = 3): ListInfo => ({ id, count, envelopes: 0, text_rows: 0, has_log: false, mode: 'whole' });

const row = (index: number, control: string): ListMessageRow => ({
	kind: 'message', index, line: index * 2, last_line: index * 2 + 1, col: 0, width: 40, seg_ordinal: index * 2, flags: 0,
	cells: [{ value: control, more: 0, cut: false }],
});

const page = (rows: ListMessageRow[]): ListPage => ({ total: rows.length, messages: rows.length, offset: 0, rows });

/** The query of a search alone. */
const q = (text: string, more: Partial<ListQuery> = {}): ListQuery => ({ text, conditions: [], any: false, sort: null, ...more });

/** A promise resolved from the outside, for answers that come back late. */
function deferred<T>() {
	let resolve!: (v: T) => void;
	const promise = new Promise<T>((r) => { resolve = r; });
	return { promise, resolve };
}

const flush = () => new Promise((r) => setTimeout(r, 0));

/** A tab holding `list`. */
function tabWith(list: ListInfo | null) {
	const id = messageStore.newTab();
	messageStore.setMessageList(id, list);
	return messageStore.tabs.find((t) => t.id === id)!;
}

beforeEach(() => {
	messageStore.closeAllTabs();
	store.show(undefined);
	store.resetColumns();
	store.panelOpen = false;
	vi.mocked(listQuery).mockReset();
	vi.mocked(listLocate).mockReset().mockResolvedValue(null);
	vi.mocked(listLineMap).mockReset().mockResolvedValue({ starts: [], ends: [], cols: [] });
	vi.mocked(listParseMessage).mockReset();
	vi.mocked(listMessageText).mockReset().mockResolvedValue('');
	vi.mocked(listCellCondition).mockReset().mockResolvedValue(null);
});

describe('message list store', () => {
	it('drops the rows of a list the tab no longer has, whatever order they come back in', async () => {
		const first = deferred<ListPage>();
		const second = deferred<ListPage>();
		vi.mocked(listQuery).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
		const tab = tabWith(info('A'));
		store.show(tab);
		// The text was parsed again: a new list for the same tab.
		messageStore.setMessageList(tab.id, info('B'));
		store.show(messageStore.tabs[0]);
		second.resolve(page([row(0, 'B0'), row(1, 'B1')]));
		await flush();
		first.resolve(page([row(0, 'A0'), row(1, 'A1'), row(2, 'A2')]));
		await flush();
		expect(store.total).toBe(2);
		expect((store.rowAt(0) as ListMessageRow).cells[0].value).toBe('B0');
		expect(vi.mocked(listQuery).mock.calls.map((c) => c[0])).toEqual(['A', 'B']);
	});

	it('drops the rows of an earlier search', async () => {
		const all = deferred<ListPage>();
		const searched = deferred<ListPage>();
		vi.mocked(listQuery).mockReturnValueOnce(all.promise).mockReturnValueOnce(searched.promise);
		store.show(tabWith(info('A')));
		store.setSearch('  rossi ');
		store.applySearch();
		expect(vi.mocked(listQuery).mock.calls[1][1]).toEqual(q('rossi'));
		searched.resolve(page([row(1, 'M1')]));
		await flush();
		all.resolve(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		await flush();
		expect(store.total).toBe(1);
		expect((store.rowAt(0) as ListMessageRow).index).toBe(1);
	});

	it('keeps each tab its own search', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		const a = tabWith(info('A'));
		const b = tabWith(info('B'));
		store.show(a);
		store.setSearch('glucose');
		store.applySearch();
		store.show(b);
		expect(store.search).toBe('');
		expect(store.query.text).toBe('');
		store.show(a);
		expect(store.search).toBe('glucose');
		expect(store.query.text).toBe('glucose');
	});

	it('finds the selected message again in a new list of the same tab', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		vi.mocked(listLocate).mockResolvedValue(2);
		const tab = tabWith(info('A'));
		store.show(tab);
		await flush();
		store.selectRow(2);
		messageStore.setMessageList(tab.id, info('B'));
		store.show(messageStore.tabs[0]);
		await flush();
		expect(vi.mocked(listLocate)).toHaveBeenLastCalledWith('B', q(''), 2);
		expect(store.selected).toBe(2);
		expect(store.scrollRequest?.row).toBe(2);
	});

	it('names the message under the caret from the line map', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1')]));
		vi.mocked(listLineMap).mockResolvedValue({ starts: [0, 3], ends: [1, 4], cols: [0, 0] });
		store.show(tabWith(info('A', 2)));
		await flush();
		store.cursorAt(5);
		expect(store.cursorMessage).toBe(1);
		store.cursorAt(3);
		expect(store.cursorMessage).toBeNull();
		store.cursorAt(1);
		expect(store.cursorMessage).toBe(0);
	});

	it('opens the panel for a file of several messages unless the setting says not to', () => {
		const stamp = store.frontStamp;
		editorOptionsStore.listAutoOpen = false;
		store.fileOpened();
		expect(store.panelOpen).toBe(false);
		editorOptionsStore.listAutoOpen = true;
		store.fileOpened();
		expect(store.panelOpen).toBe(true);
		expect(store.frontStamp).toBe(stamp + 1);
	});

	it('keeps a list made without a parse only for the text it was made from', async () => {
		const made = deferred<ListInfo | null>();
		vi.mocked(listBuild).mockReturnValueOnce(made.promise).mockResolvedValueOnce(info('L2'));
		const tab = tabWith(null);
		messageStore.setCharset(tab.id, 'windows-1252');
		messageStore.updateContent(tab.id, 'log\nMSH|a\nMSH|b');
		const pending = store.textParsedWithoutList(tab.id, 'log\nMSH|a\nMSH|b');
		expect(vi.mocked(listBuild)).toHaveBeenLastCalledWith('log\nMSH|a\nMSH|b', 'windows-1252');
		messageStore.updateContent(tab.id, 'log\nMSH|a\nMSH|b\nedited');
		made.resolve(info('L1'));
		await pending;
		expect(messageStore.tabs[0].messageList).toBeNull();
		await store.textParsedWithoutList(tab.id, 'log\nMSH|a\nMSH|b\nedited');
		expect(messageStore.tabs[0].messageList?.id).toBe('L2');
	});
});

describe('requests that cross', () => {
	const superseded = 'Parse error: superseded: a newer request for the same list replaced this one';

	it('a search with a message selected lists its rows, even when a request for the same list replaced the first page', async () => {
		vi.mocked(listQuery).mockResolvedValueOnce(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		store.show(tabWith(info('A')));
		await flush();
		store.selectRow(1);
		// The first page of the search is answered "superseded" (the
		// locate for the selected message started a scan of its own).
		const searched = deferred<ListPage>();
		vi.mocked(listQuery).mockRejectedValueOnce(superseded).mockReturnValueOnce(searched.promise);
		vi.mocked(listLocate).mockResolvedValue(0);
		store.setSearch('m1');
		store.applySearch();
		await flush();
		// The selected message is looked for once the page is in, not beside it.
		expect(vi.mocked(listLocate)).not.toHaveBeenCalled();
		searched.resolve(page([row(1, 'M1')]));
		await flush();
		await flush();
		expect(store.total).toBe(1);
		expect((store.rowAt(0) as ListMessageRow).cells[0].value).toBe('M1');
		expect(vi.mocked(listLocate)).toHaveBeenCalledWith('A', q('m1'), 1);
		expect(store.selected).toBe(0);
	});

	it('asks for the first page again when nothing came of it', async () => {
		vi.mocked(listQuery).mockRejectedValueOnce(superseded).mockRejectedValueOnce(superseded);
		store.show(tabWith(info('A')));
		await flush();
		expect(store.total).toBeNull();
		vi.mocked(listQuery).mockResolvedValueOnce(page([row(0, 'M0')]));
		store.need(0, 10);
		await flush();
		expect(store.total).toBe(1);
	});

	it("switching tabs never shows, or acts on, the other tab's rows", async () => {
		vi.mocked(listQuery).mockResolvedValueOnce(page([row(0, 'A0'), row(1, 'A1'), row(2, 'A2')]));
		const a = tabWith(info('A'));
		store.show(a);
		await flush();
		store.selectRow(2);
		const old = store.rowAt(2) as ListMessageRow;
		const b = tabWith(info('B'));
		const pending = deferred<ListPage>();
		vi.mocked(listQuery).mockReturnValueOnce(pending.promise);
		store.show(b);
		// Nothing of A's list while B's first page is on its way.
		expect(store.total).toBeNull();
		expect(store.rowAt(2)).toBeUndefined();
		expect(store.selected).toBeNull();
		expect(store.current).toBe(false);
		// A row of A's list, still held by the panel (a menu opened on it).
		expect(old.cells[0].value).toBe('A2');
		expect(store.owns(old)).toBe(false);
		expect(await store.messageText(old)).toBeNull();
		expect(vi.mocked(listMessageText)).not.toHaveBeenCalled();
		pending.resolve(page([row(0, 'B0')]));
		await flush();
		expect(store.current).toBe(true);
		expect((store.rowAt(0) as ListMessageRow).cells[0].value).toBe('B0');
		expect(store.owns(store.rowAt(0)!)).toBe(true);
	});

	it("a new list of the same tab keeps the old rows on screen, inert, until its own come in", async () => {
		vi.mocked(listQuery).mockResolvedValueOnce(page([row(0, 'A0'), row(1, 'A1')]));
		const tab = tabWith(info('A'));
		store.show(tab);
		await flush();
		const old = store.rowAt(1) as ListMessageRow;
		const pending = deferred<ListPage>();
		vi.mocked(listQuery).mockReturnValueOnce(pending.promise);
		messageStore.setMessageList(tab.id, info('A2'));
		store.show(messageStore.tabs[0]);
		expect(store.rowAt(1)).toBe(old);
		expect(store.current).toBe(false);
		expect(store.owns(old)).toBe(false);
		expect(await store.messageText(old)).toBeNull();
		pending.resolve(page([row(0, 'N0'), row(1, 'N1')]));
		await flush();
		expect(store.current).toBe(true);
		vi.mocked(listMessageText).mockResolvedValueOnce('MSH|N1');
		expect(await store.messageText(store.rowAt(1) as ListMessageRow)).toBe('MSH|N1');
		expect(vi.mocked(listMessageText)).toHaveBeenCalledWith('A2', 1);
	});

	it('drops the text of a message whose list was made again while it was read', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'A0')]));
		const tab = tabWith(info('A', 1));
		store.show(tab);
		await flush();
		const text = deferred<string>();
		vi.mocked(listMessageText).mockReturnValueOnce(text.promise);
		const asked = store.messageText(store.rowAt(0) as ListMessageRow);
		messageStore.setMessageList(tab.id, info('A2', 1));
		store.show(messageStore.tabs[0]);
		text.resolve('MSH|old');
		expect(await asked).toBeNull();
	});
});

describe('the search and a list made again', () => {
	it('queries a list made while a search was being typed with the typed text', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		const tab = tabWith(info('A'));
		store.show(tab);
		await flush();
		// Typed, and the automatic parse makes a new list before the pause
		// that runs the search is over.
		store.setSearch('rossi ');
		messageStore.setMessageList(tab.id, info('B'));
		store.show(messageStore.tabs[0]);
		const forB = () => vi.mocked(listQuery).mock.calls.filter((c) => c[0] === 'B');
		expect(forB().map((c) => c[1])).toEqual([q('rossi')]);
		expect(store.query.text).toBe(store.search.trim());
		await flush();
		expect(store.total).toBe(1);
		// The pause ends: the search the box shows is already the one asked.
		await new Promise((r) => setTimeout(r, 300));
		expect(forB()).toHaveLength(1);
		expect(store.search).toBe('rossi ');
		expect(store.query.text).toBe('rossi');
	});

	it('keeps the typed search of a tab left before the pause was over', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		const a = tabWith(info('A'));
		const b = tabWith(info('B'));
		store.show(a);
		store.setSearch('glucose');
		store.show(b);
		store.show(a);
		expect(store.search).toBe('glucose');
		expect(store.query.text).toBe('glucose');
		expect(vi.mocked(listQuery).mock.calls.at(-1)?.slice(0, 2)).toEqual(['A', q('glucose')]);
	});
});

describe('a text that no longer holds messages', () => {
	beforeEach(() => vi.mocked(listBuild).mockReset().mockResolvedValue(null));

	/** A tab showing a list of three, its text then replaced with `text`. */
	async function replaced(text: string) {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		const id = messageStore.openMessage({ message_id: 'm', tree_roots: [], list: info('A') } as unknown as ParseResult, null, 'MSH|1\rMSH|2\rMSH|3');
		store.show(messageStore.activeTab);
		await flush();
		messageStore.updateContent(id, text);
		await store.textParsedWithoutList(id, text);
		store.show(messageStore.activeTab);
		return messageStore.tabs.find((t) => t.id === id)!;
	}

	it('drops the list of a text without MSH, without asking the backend', async () => {
		const tab = await replaced('just some notes, no message here');
		expect(tab.messageList).toBeNull();
		expect(tab.listStale).toBe(false);
		expect(vi.mocked(listBuild)).not.toHaveBeenCalled();
		// The panel has nothing to show, the status bar no count.
		expect(store.info).toBeNull();
		expect(store.total).toBeNull();
		expect(store.cursorMessage).toBeNull();
	});

	it('drops the list of an emptied or short text', async () => {
		expect((await replaced('')).messageList).toBeNull();
		expect((await replaced('PID|1')).messageList).toBeNull();
		expect(vi.mocked(listBuild)).not.toHaveBeenCalled();
	});

	it('drops the list of a FHIR text, MSH in it or not', async () => {
		const id = messageStore.openMessage({ message_id: 'm', tree_roots: [], list: info('A') } as unknown as ParseResult, null, 'MSH|1\rMSH|2');
		const json = '{"resourceType":"Bundle","entry":[{"x":"MSH|^~\\\\&|A"}]';
		messageStore.updateContent(id, json);
		await store.textParsedWithoutList(id, json, true);
		expect(messageStore.tabs.find((t) => t.id === id)!.messageList).toBeNull();
		expect(vi.mocked(listBuild)).not.toHaveBeenCalled();
	});

	it('asks the backend for a text with MSH the whole-text parse refused, and keeps what it says', async () => {
		vi.mocked(listBuild).mockResolvedValueOnce(null);
		const tab = await replaced('log line\nMSH|^~\\&|A|B');
		// The tab's charset is known (UTF-8 here): the list is told so.
		expect(vi.mocked(listBuild)).toHaveBeenCalledWith('log line\nMSH|^~\\&|A|B', 'UTF-8');
		expect(tab.messageList).toBeNull();
		vi.mocked(listBuild).mockResolvedValueOnce(info('L'));
		const again = 'log\nMSH|^~\\&|A\nMSH|^~\\&|B';
		messageStore.updateContent(tab.id, again);
		await store.textParsedWithoutList(tab.id, again);
		expect(messageStore.tabs.find((t) => t.id === tab.id)!.messageList?.id).toBe('L');
	});

	it('leaves the list of a tab whose text changed again meanwhile', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		const id = messageStore.openMessage({ message_id: 'm', tree_roots: [], list: info('A') } as unknown as ParseResult, null, 'MSH|1\rMSH|2');
		messageStore.updateContent(id, 'plain');
		messageStore.updateContent(id, 'MSH|1\rMSH|2\rMSH|3');
		await store.textParsedWithoutList(id, 'plain');
		expect(messageStore.tabs.find((t) => t.id === id)!.messageList?.id).toBe('A');
	});
});

describe('a tab and its list', () => {
	const withList = (list?: ListInfo) => ({ message_id: 'm1', tree_roots: [], list }) as unknown as ParseResult;

	it('marks the list out of date when the text changes, until the next parse', () => {
		const id = messageStore.openMessage(withList(info('A')), null, 'MSH|1\rMSH|2');
		const tab = () => messageStore.tabs.find((t) => t.id === id)!;
		expect(tab().messageList?.id).toBe('A');
		expect(tab().listStale).toBe(false);
		messageStore.updateContent(id, 'MSH|1\rMSH|2\rPID|1');
		expect(tab().listStale).toBe(true);
		messageStore.markParseStale(id, 'parse failed');
		expect(tab().listStale).toBe(true);
		messageStore.updateParseResult(id, withList(info('B')));
		expect(tab().messageList?.id).toBe('B');
		expect(tab().listStale).toBe(false);
		// A parse of one message: no list any more.
		messageStore.updateParseResult(id, withList(undefined));
		expect(tab().messageList).toBeNull();
		messageStore.updateContent(id, 'MSH|1');
		expect(tab().listStale).toBe(false);
	});

	it('keeps a list an unparsed file came with', () => {
		const unparsed = { message_id: '', tree_roots: [], parse_error: 'no MSH', list: info('A') } as unknown as ParseResult;
		const id = messageStore.openMessage(unparsed, '/tmp/engine.log', 'log\nMSH|1\nMSH|2');
		const tab = messageStore.tabs.find((t) => t.id === id)!;
		expect(tab.parseResult).toBeNull();
		expect(tab.messageList?.id).toBe('A');
	});

	it('holds on to the lists the tabs show, and releases the others', () => {
		vi.mocked(invoke).mockClear();
		const id = messageStore.openMessage(withList(info('LIVE')), null, 'MSH|1\rMSH|2');
		trackMessage('LIVE');
		trackMessage('GONE');
		const later = Date.now() + 60_000;
		expect(sweep(later)).toEqual(['GONE']);
		messageStore.closeTab(id);
		expect(sweep(later + 60_000)).toContain('LIVE');
	});
});

describe('a text read one message at a time', () => {
	const current = (id: string, count = 3): ListInfo => ({ ...info(id, count), mode: 'current' });
	/** The parse of message `index` alone, as list_parse_message gives it. */
	const parsed = (index: number, id = `m${index}`): ParseResult => ({
		message_id: id, message_type: `ADT^A0${index + 1}`, format: 'HL7v2', tree_roots: [], segment_count: 2,
		focus: { index, line: index * 3, last_line: index * 3 + 1, col: 0, segment_lines: [0, 1] },
	}) as unknown as ParseResult;
	// Messages on lines 0-1, 3-4, 6-7: lines 2 and 5 are log text.
	const map = { starts: [0, 3, 6], ends: [1, 4, 7], cols: [0, 0, 9] };

	/** A tab whose text is read one message at a time, on message 0. */
	async function shown(list = current('A')) {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		vi.mocked(listLineMap).mockResolvedValue(map);
		const id = messageStore.openMessage({ ...parsed(0), list }, '/tmp/engine.log', 'log\nMSH|0\nPID|0\nlog\nMSH|1\nPID|1\nlog\nMSH|2\nPID|2');
		store.show(messageStore.activeTab);
		await flush();
		return () => messageStore.tabs.find((t) => t.id === id)!;
	}

	it('makes a message the current one, parsed alone, and says so', async () => {
		const tab = await shown();
		const seen: string[] = [];
		store.onCurrentMessage = (_, r) => seen.push(r.message_id);
		vi.mocked(listParseMessage).mockResolvedValueOnce(parsed(2));
		expect(await store.focusMessage(2)).toBe(true);
		expect(vi.mocked(listParseMessage)).toHaveBeenCalledWith('A', 2);
		expect(tab().messageFocus?.index).toBe(2);
		expect(tab().parseResult?.message_type).toBe('ADT^A03');
		// The list stays the list.
		expect(tab().messageList?.id).toBe('A');
		expect(seen).toEqual(['m2']);
		store.onCurrentMessage = null;
	});

	it('keeps the last message asked for, whatever order the answers come in', async () => {
		const tab = await shown();
		const one = deferred<ParseResult>();
		const two = deferred<ParseResult>();
		vi.mocked(listParseMessage).mockReturnValueOnce(one.promise).mockReturnValueOnce(two.promise);
		const first = store.focusMessage(1);
		const second = store.focusMessage(2);
		two.resolve(parsed(2));
		one.resolve(parsed(1));
		expect(await second).toBe(true);
		expect(await first).toBe(false);
		expect(tab().messageFocus?.index).toBe(2);
	});

	it('asks once for a message asked for twice, and not at all for the current one', async () => {
		await shown();
		const two = deferred<ParseResult>();
		vi.mocked(listParseMessage).mockReturnValueOnce(two.promise);
		const a = store.focusMessage(2);
		const b = store.focusMessage(2);
		two.resolve(parsed(2));
		expect([await a, await b]).toEqual([true, true]);
		expect(await store.focusMessage(2)).toBe(true);
		expect(vi.mocked(listParseMessage)).toHaveBeenCalledTimes(1);
	});

	it('going back to the current message drops the request for another', async () => {
		const tab = await shown();
		const one = deferred<ParseResult>();
		vi.mocked(listParseMessage).mockReturnValueOnce(one.promise);
		const away = store.focusMessage(1);
		expect(await store.focusMessage(0)).toBe(true);
		one.resolve(parsed(1));
		expect(await away).toBe(false);
		expect(tab().messageFocus?.index).toBe(0);
	});

	it("drops a message of the tab's earlier list or text", async () => {
		const tab = await shown();
		// An edit while the message was parsed: the answer is of the old text.
		const one = deferred<ParseResult>();
		vi.mocked(listParseMessage).mockReturnValueOnce(one.promise);
		const pending = store.focusMessage(1);
		messageStore.updateContent(tab().id, `${tab().content}\nedited`);
		one.resolve(parsed(1));
		expect(await pending).toBe(false);
		expect(tab().messageFocus?.index).toBe(0);
		// While the text is not parsed again, no message is asked for.
		expect(await store.focusMessage(2)).toBe(false);
		expect(vi.mocked(listParseMessage)).toHaveBeenCalledTimes(1);
		// The parse of the edit came first: a new list, its own message.
		messageStore.updateParseResult(tab().id, { ...parsed(0, 'n0'), list: current('B') });
		store.show(messageStore.activeTab);
		const late = deferred<ParseResult>();
		vi.mocked(listParseMessage).mockReturnValueOnce(late.promise);
		const forB = store.focusMessage(1);
		expect(messageStore.setCurrentMessage(tab().id, 'A', parsed(2))).toBe(false);
		late.resolve(parsed(1, 'n1'));
		expect(await forB).toBe(true);
		expect(tab().parseResult?.message_id).toBe('n1');
	});

	it('does nothing for a list read whole', async () => {
		await shown(info('W'));
		expect(await store.focusMessage(1)).toBe(false);
		expect(vi.mocked(listParseMessage)).not.toHaveBeenCalled();
	});

	it('follows the caret into another message after a pause, and stays on a line between messages', async () => {
		const tab = await shown();
		vi.useFakeTimers();
		try {
			await vi.advanceTimersByTimeAsync(200);
			vi.mocked(listParseMessage).mockResolvedValue(parsed(1));
			store.cursorAt(4); // line 4 (from 1) is in message 1
			expect(store.cursorMessage).toBe(1);
			expect(vi.mocked(listParseMessage)).not.toHaveBeenCalled();
			await vi.advanceTimersByTimeAsync(200);
			expect(vi.mocked(listParseMessage)).toHaveBeenCalledWith('A', 1);
			expect(tab().messageFocus?.index).toBe(1);
			store.cursorAt(6); // line 6: log text between messages 1 and 2
			await vi.advanceTimersByTimeAsync(200);
			expect(vi.mocked(listParseMessage)).toHaveBeenCalledTimes(1);
			expect(tab().messageFocus?.index).toBe(1);
		} finally {
			vi.useRealTimers();
		}
	});

	it('looks at the caret again when the parse of an edit brings a new list', async () => {
		const tab = await shown();
		vi.useFakeTimers();
		try {
			await vi.advanceTimersByTimeAsync(200);
			// Typed in message 0, then the caret moved to message 2 while the
			// text was parsed: nothing could be asked then (the list was out
			// of date), and the parse describes message 0, where the caret was.
			messageStore.updateContent(tab().id, `${tab().content} `);
			messageStore.updateCursor(tab().id, 8, 1);
			store.cursorAt(8);
			await vi.advanceTimersByTimeAsync(200);
			expect(vi.mocked(listParseMessage)).not.toHaveBeenCalled();
			messageStore.updateParseResult(tab().id, { ...parsed(0, 'n0'), list: current('B') });
			store.show(messageStore.activeTab);
			vi.mocked(listParseMessage).mockResolvedValue(parsed(2, 'n2'));
			await vi.advanceTimersByTimeAsync(200);
			expect(vi.mocked(listParseMessage)).toHaveBeenCalledWith('B', 2);
			expect(tab().messageFocus?.index).toBe(2);
		} finally {
			vi.useRealTimers();
		}
	});

	it('parses a text at the caret, or at the current message from a line between messages', async () => {
		const tab = await shown();
		messageStore.updateCursor(tab().id, 5, 1);
		expect(store.focusLineFor(tab())).toBe(4);
		messageStore.updateCursor(tab().id, 6, 1);
		expect(store.focusLineFor(tab())).toBe(0);
		// Another tab's caret: its line, the map being this tab's.
		expect(store.focusLineFor({ id: 'other', cursorLine: 6, messageFocus: tab().messageFocus })).toBe(5);
	});

	it('finds the next and previous message from the caret', async () => {
		await shown();
		expect(store.stepFrom(1, 1)).toEqual({ index: 1, line: 3, col: 0 });
		expect(store.stepFrom(6, 1)).toEqual({ index: 2, line: 6, col: 9 });
		expect(store.stepFrom(8, 1)).toBeNull();
		expect(store.stepFrom(8, -1)).toEqual({ index: 1, line: 3, col: 0 });
		expect(store.stepFrom(1, -1)).toBeNull();
		// Between messages, from the current one.
		expect(store.stepFrom(3, 1, 0)).toEqual({ index: 1, line: 3, col: 0 });
		expect(store.stepFrom(3, -1, 0)).toBeNull();
	});

	it('keeps the current message alive and lets the one before go', async () => {
		const tab = await shown();
		trackMessage('m0');
		vi.mocked(listParseMessage).mockResolvedValueOnce(parsed(1));
		await store.focusMessage(1);
		trackMessage('m1');
		const later = Date.now() + 60_000;
		const released = sweep(later);
		expect(released).toContain('m0');
		expect(released).not.toContain('m1');
		expect(tab().parseResult?.message_id).toBe('m1');
	});

	describe('an action on the current message', () => {
		const texts = ['MSH|0\rPID|0', 'MSH|1\rPID|1', 'MSH|2\rPID|2'];
		const noParse = vi.fn(async () => {});

		it('works on the message the caret just moved into, not the one it left', async () => {
			const tab = await shown();
			vi.mocked(listParseMessage).mockImplementation(async (_, i) => parsed(i));
			vi.mocked(listMessageText).mockImplementation(async (_, i) => texts[i]);
			// The caret moves into message 2 (line 7, from 1) and Copy runs at
			// once: the current message still is message 0, which follows
			// only after a pause.
			messageStore.updateCursor(tab().id, 7, 1);
			store.cursorAt(7);
			expect(tab().messageFocus?.index).toBe(0);
			expect(await store.currentText(tab().id, noParse)).toBe('MSH|2\rPID|2');
			expect(vi.mocked(listParseMessage)).toHaveBeenCalledWith('A', 2);
			expect(vi.mocked(listMessageText)).toHaveBeenCalledWith('A', 2);
			expect(tab().messageFocus?.index).toBe(2);
			expect(noParse).not.toHaveBeenCalled();
		});

		it('keeps the current message from a line between messages', async () => {
			const tab = await shown();
			vi.mocked(listMessageText).mockImplementation(async (_, i) => texts[i]);
			messageStore.updateCursor(tab().id, 6, 1); // log text before message 2
			store.cursorAt(6);
			expect(await store.settle(tab().id, noParse)).toEqual({ list: 'A', index: 0 });
			expect(await store.currentText(tab().id, noParse)).toBe('MSH|0\rPID|0');
			expect(vi.mocked(listParseMessage)).not.toHaveBeenCalled();
		});

		it('refuses rather than act on another message when the caret\'s cannot be had', async () => {
			const tab = await shown();
			vi.mocked(listParseMessage).mockRejectedValue('backend gone');
			messageStore.updateCursor(tab().id, 4, 1);
			store.cursorAt(4);
			expect(await store.settle(tab().id, noParse)).toBeNull();
			expect(await store.currentText(tab().id, noParse)).toBeNull();
			expect(vi.mocked(listMessageText)).not.toHaveBeenCalled();
		});

		it('parses an edited text first, and takes the message at the caret in the new list', async () => {
			const tab = await shown();
			messageStore.updateCursor(tab().id, 4, 1);
			messageStore.updateContent(tab().id, `${tab().content} `);
			// The parse of the edit describes message 0 (where it was asked
			// for before the caret moved); the caret is in message 1.
			const parse = vi.fn(async () => { messageStore.updateParseResult(tab().id, { ...parsed(0, 'n0'), list: current('B') }); });
			vi.mocked(listParseMessage).mockResolvedValue(parsed(1, 'n1'));
			vi.mocked(listMessageText).mockResolvedValue('MSH|1 edited');
			expect(await store.currentText(tab().id, parse)).toBe('MSH|1 edited');
			expect(parse).toHaveBeenCalledOnce();
			expect(vi.mocked(listLineMap)).toHaveBeenLastCalledWith('B');
			expect(vi.mocked(listParseMessage)).toHaveBeenCalledWith('B', 1);
			expect(vi.mocked(listMessageText)).toHaveBeenCalledWith('B', 1);
		});

		it('says the text is read whole when the parse of an edit makes it so', async () => {
			const tab = await shown();
			messageStore.updateContent(tab().id, 'MSH|0\rPID|0\rMSH|1\rPID|1');
			const parse = vi.fn(async () => { messageStore.updateParseResult(tab().id, { message_id: 'w', tree_roots: [], list: info('W', 2) } as unknown as ParseResult); });
			expect(await store.settle(tab().id, parse)).toBe('whole');
		});
	});

	it('steps right after an edit, once the new list\'s lines are in', async () => {
		const tab = await shown();
		messageStore.updateCursor(tab().id, 1, 1);
		/** An edit, and the parse that makes list `id` of it. */
		const edit = (id: string) => {
			messageStore.updateContent(tab().id, `${tab().content} `);
			return vi.fn(async () => { messageStore.updateParseResult(tab().id, { ...parsed(0, `${id}0`), list: current(id) }); });
		};
		// The step as it was: the parse, the panel taking the new list, and
		// the line map at once: the new list's is not in yet, no step.
		const before = edit('B');
		await before();
		store.show(messageStore.activeTab);
		expect(store.stepFrom(1, 1, 0)).toBeNull();
		const parse = edit('C');
		expect(await store.step(tab().id, 1, parse)).toEqual({ index: 1, line: 3, col: 0 });
		expect(parse).toHaveBeenCalledOnce();
		expect(vi.mocked(listLineMap)).toHaveBeenLastCalledWith('C');
	});
});

describe('conditions, order and columns', () => {
	const cond = (path: string, op: ListCondition['op'], value: string, case_sensitive = false): ListCondition => ({ path, op, value, case_sensitive });
	const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
	/** The queries asked of list `id`, in order. */
	const asked = (id: string) => vi.mocked(listQuery).mock.calls.filter((c) => c[0] === id).map((c) => c[1]);
	/** A message row with a cell for each of `columns` ("<column><index>"). */
	const rowFor = (columns: readonly ListColumn[], index: number): ListMessageRow => ({
		...row(index, ''), cells: columns.map((c) => ({ value: `${c}${index}`, more: 0, cut: false })),
	});

	it('drops the rows of the filter before, whatever order the answers come in', async () => {
		const all = deferred<ListPage>();
		const filtered = deferred<ListPage>();
		vi.mocked(listQuery).mockReturnValueOnce(all.promise).mockReturnValueOnce(filtered.promise);
		store.show(tabWith(info('A')));
		const id = store.addCondition();
		store.updateCondition(id, { path: 'pid-8', value: 'F' });
		// Enter in the value: no pause.
		store.applySearch();
		expect(asked('A')).toEqual([q(''), q('', { conditions: [cond('PID-8', 'eq', 'F')] })]);
		filtered.resolve(page([row(1, 'M1')]));
		await flush();
		all.resolve(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		await flush();
		expect(store.total).toBe(1);
		expect((store.rowAt(0) as ListMessageRow).index).toBe(1);
		expect(store.current).toBe(true);
	});

	it('sends only the conditions that can filter, and All or Any from two of them on', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		store.show(tabWith(info('A')));
		await flush();
		const a = store.addCondition();
		store.updateCondition(a, { path: 'PID' });
		store.applySearch();
		store.updateCondition(a, { path: 'PID-8' });
		store.applySearch();
		// No field, a field that is none, no value: nothing asked.
		expect(asked('A')).toEqual([q('')]);
		store.updateCondition(a, { op: 'notEmpty' });
		expect(asked('A').at(-1)).toEqual(q('', { conditions: [cond('PID-8', 'notEmpty', '')] }));
		// Capitals mean nothing to "is not empty"; Any nothing to one condition.
		store.updateCondition(a, { case_sensitive: true });
		store.setAny(true);
		expect(asked('A')).toHaveLength(2);
		const b = store.addCondition();
		store.updateCondition(b, { path: 'MSH-9.1', op: 'in', value: ' , ' });
		expect(asked('A')).toHaveLength(2);
		store.updateCondition(b, { value: 'ADT, ORU' });
		store.applySearch();
		expect(asked('A').at(-1)).toEqual(q('', { conditions: [cond('PID-8', 'notEmpty', ''), cond('MSH-9.1', 'in', 'ADT, ORU')], any: true }));
		store.removeCondition(a);
		expect(asked('A').at(-1)).toEqual(q('', { conditions: [cond('MSH-9.1', 'in', 'ADT, ORU')] }));
		store.clearConditions();
		expect(asked('A').at(-1)).toEqual(q(''));
		expect(store.conditions).toEqual([]);
	});

	it('asks a list made while a condition is typed with the condition as typed, once', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		const tab = tabWith(info('A'));
		store.show(tab);
		await flush();
		const id = store.addCondition();
		store.updateCondition(id, { path: 'PID-8' });
		store.updateCondition(id, { value: 'F' });
		// The automatic parse makes a new list before the pause is over.
		messageStore.setMessageList(tab.id, info('B'));
		store.show(messageStore.tabs[0]);
		const typed = q('', { conditions: [cond('PID-8', 'eq', 'F')] });
		expect(asked('B')).toEqual([typed]);
		expect(store.query).toEqual(typed);
		await wait(300);
		expect(asked('B')).toHaveLength(1);
	});

	it("keeps each tab its own conditions and order, and never shows the other tab's rows", async () => {
		const forA = deferred<ListPage>();
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1')]));
		const a = tabWith(info('A'));
		const b = tabWith(info('B'));
		store.show(a);
		await flush();
		const id = store.addCondition();
		store.updateCondition(id, { path: 'PID-8', value: 'F' });
		store.sortBy('date');
		const inA = q('', { conditions: [cond('PID-8', 'eq', 'F')], sort: { column: 'date', descending: false } });
		expect(asked('A').at(-1)).toEqual(inA);
		store.show(b);
		expect(store.conditions).toEqual([]);
		expect(store.sort).toBeNull();
		expect(asked('B').at(-1)).toEqual(q(''));
		await flush();
		const other = store.addCondition();
		store.updateCondition(other, { path: 'MSH-10', op: 'startsWith', value: 'X' });
		store.applySearch();
		// Back to A: its filter and order, its rows only.
		vi.mocked(listQuery).mockReturnValueOnce(forA.promise);
		store.show(a);
		expect(store.conditions.map((c) => c.path)).toEqual(['PID-8']);
		expect(store.sort).toEqual({ column: 'date', descending: false });
		expect(store.query).toEqual(inA);
		expect(asked('A').at(-1)).toEqual(inA);
		expect(store.total).toBeNull();
		expect(store.rowAt(0)).toBeUndefined();
		forA.resolve(page([rowFor(store.columns, 1)]));
		await flush();
		expect(store.owns(store.rowAt(0))).toBe(true);
		store.show(b);
		expect(store.query).toEqual(q('', { conditions: [cond('MSH-10', 'startsWith', 'X')] }));
	});

	it('filters by the value of a cell once, and never for a row of a list made since', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1')]));
		const tab = tabWith(info('A'));
		store.show(tab);
		await flush();
		const patient = cond('PID-3.1', 'eq', '111');
		vi.mocked(listCellCondition).mockResolvedValue(patient);
		const first = store.rowAt(0) as ListMessageRow;
		expect(await store.filterByValue(first, 'patientId')).toBe(true);
		expect(vi.mocked(listCellCondition)).toHaveBeenCalledWith('A', 0, 'patientId');
		expect(store.query.conditions).toEqual([patient]);
		await flush();
		expect(await store.filterByValue(store.rowAt(0) as ListMessageRow, 'patientId')).toBe(true);
		expect(store.conditions).toHaveLength(1);
		// The text is parsed again while the backend answers: the row's index
		// names a message of the old list.
		await flush();
		const answer = deferred<ListCondition | null>();
		vi.mocked(listCellCondition).mockReturnValueOnce(answer.promise);
		const pending = store.filterByValue(store.rowAt(0) as ListMessageRow, 'control');
		messageStore.setMessageList(tab.id, info('A2'));
		store.show(messageStore.tabs[0]);
		answer.resolve(cond('MSH-10', 'eq', 'M0'));
		expect(await pending).toBe(false);
		expect(store.conditions).toHaveLength(1);
		// A row of the old list is not even asked about.
		vi.mocked(listCellCondition).mockClear();
		expect(await store.filterByValue(first, 'date')).toBe(false);
		expect(vi.mocked(listCellCondition)).not.toHaveBeenCalled();
		// The text edited while the backend answers (the list is the same
		// until the text is parsed again): the value may have changed.
		await flush();
		const edited = deferred<ListCondition | null>();
		vi.mocked(listCellCondition).mockReturnValueOnce(edited.promise);
		const current = store.rowAt(1) as ListMessageRow;
		const asked = store.filterByValue(current, 'control');
		messageStore.updateContent(tab.id, `${messageStore.tabs[0].content} edited`);
		edited.resolve(cond('MSH-10', 'eq', 'M1'));
		expect(await asked).toBe(false);
		expect(await store.filterByValue(current, 'control')).toBe(false);
		expect(store.conditions).toHaveLength(1);
	});

	it('sorts at a click on a header, and keeps the selected message', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		store.show(tabWith(info('A')));
		await flush();
		store.selectRow(2);
		vi.mocked(listLocate).mockResolvedValue(0);
		store.sortBy('date');
		const byDate = q('', { sort: { column: 'date', descending: false } });
		expect(asked('A').at(-1)).toEqual(byDate);
		await flush();
		await flush();
		expect(vi.mocked(listLocate)).toHaveBeenLastCalledWith('A', byDate, 2);
		expect(store.selected).toBe(0);
		store.sortBy('date');
		expect(store.query.sort).toEqual({ column: 'date', descending: true });
		store.sortBy('number');
		expect(store.query.sort).toBeNull();
		store.sortBy('number');
		expect(store.query.sort).toEqual({ column: 'number', descending: true });
	});

	it('reads the rows again for new columns, and never shows a cell under another column', async () => {
		const before = deferred<ListPage>();
		const after = deferred<ListPage>();
		vi.mocked(listQuery).mockReturnValueOnce(before.promise).mockReturnValueOnce(after.promise);
		store.show(tabWith(info('A')));
		const old = [...store.columns];
		expect(store.addColumn('obr-4.2')).toBeNull();
		// The panel asks for the rows in view with the new columns.
		store.need(0, 10);
		const columnsAsked = vi.mocked(listQuery).mock.calls.map((c) => c[2]);
		expect(columnsAsked).toEqual([old, [...old, 'OBR-4.2']]);
		after.resolve({ ...page([rowFor(columnsAsked[1], 0)]), names: columnsAsked[1].map((c) => (c === 'OBR-4.2' ? 'Universal Service Identifier › Text' : '')) });
		await flush();
		// The page read for the columns before comes in last: it stays out,
		// names included (the backend always sends them).
		before.resolve({ ...page([rowFor(old, 0)]), names: old.map(() => '') });
		await flush();
		const r = store.rowAt(0) as ListMessageRow;
		expect(store.cellOf(r, 'OBR-4.2')?.value).toBe('OBR-4.20');
		expect(store.cellOf(r, 'date')?.value).toBe('date0');
		expect(store.names.get('OBR-4.2')).toBe('Universal Service Identifier › Text');
		// A row read for the columns before shows nothing in the new one.
		const stale = { ...rowFor(old, 0), list: 'A', columns: old };
		expect(store.cellOf(stale, 'OBR-4.2')).toBeUndefined();
		expect(store.cellOf(stale, 'control')?.value).toBe('control0');
		// The view is the same: no new scan, nothing inert meanwhile.
		expect(store.current).toBe(true);
		expect(asked('A').every((x) => x.text === '' && x.conditions.length === 0)).toBe(true);
	});

	it('asks for the type even when its column is hidden: it names a message opened alone', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		store.toggleColumn('type');
		store.show(tabWith(info('A')));
		await flush();
		expect(store.columns).not.toContain('type');
		expect(vi.mocked(listQuery).mock.calls.at(-1)?.[2]).toContain('type');
	});

	it('remembers the columns, their order and widths', async () => {
		vi.mocked(invoke).mockClear();
		const saved = () => vi.mocked(invoke).mock.calls.filter((c) => c[0] === 'set_preference').map((c) => c[1] as { key: string; value: string }).at(-1);
		expect(store.addColumn(' pid-8 ')).toBeNull();
		expect(saved()?.key).toBe('message_list_columns');
		expect(JSON.parse(saved()!.value).at(-1)).toEqual({ id: 'PID-8' });
		expect(store.addColumn('PID-8')).toBe('exists');
		expect(store.addColumn('PID')).toBe('path');
		store.moveColumn('PID-8', -1);
		store.setColumnWidth('PID-8', 5);
		expect(store.layout.slice(-2)).toEqual([{ id: 'PID-8', width: 28 }, { id: 'problems' }]);
		store.toggleColumn('line');
		expect(store.columns).not.toContain('line');
		store.toggleColumn('line');
		expect(store.columns.slice(0, 2)).toEqual(['number', 'line']);
		store.toggleColumn('receiver');
		expect(store.columns.indexOf('receiver')).toBe(store.columns.indexOf('sender') + 1);
		store.removeColumn('number');
		expect(store.columns[0]).toBe('number');
		expect(readBack(saved()!.value)).toEqual(store.layout);
		// What a later start reads.
		vi.mocked(invoke).mockResolvedValueOnce(JSON.stringify([{ id: 'OBX-5', width: 90 }, { id: 'date' }]));
		await store.loadLayout();
		expect(store.layout).toEqual([{ id: 'number' }, { id: 'OBX-5', width: 90 }, { id: 'date' }]);
		vi.mocked(invoke).mockResolvedValueOnce('not json');
		await store.loadLayout();
		expect(store.columns).toEqual(['number', 'line', 'date', 'type', 'control', 'sender', 'patientId', 'patient', 'problems']);
	});

	it("goes back to the order of the file in a tab sorted by a column removed while another tab was shown", async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		const a = tabWith(info('A'));
		const b = tabWith(info('B'));
		store.show(a);
		await flush();
		store.addColumn('OBX-5');
		store.sortBy('OBX-5');
		store.show(b);
		store.removeColumn('OBX-5');
		store.show(a);
		expect(store.sort).toBeNull();
		expect(store.query).toEqual(q(''));
		expect(asked('A').at(-1)).toEqual(q(''));
	});

	it('goes back to the order of the file when the column sorted by is removed', async () => {
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0')]));
		store.show(tabWith(info('A')));
		await flush();
		store.addColumn('OBX-5');
		store.sortBy('OBX-5');
		expect(asked('A').at(-1)).toEqual(q('', { sort: { column: 'OBX-5', descending: false } }));
		store.removeColumn('OBX-5');
		expect(store.sort).toBeNull();
		expect(asked('A').at(-1)).toEqual(q(''));
	});
});

describe('writing the list out', () => {
	const written = (rows: number) => ({ path: '/out/file', rows, bytes: rows * 100 });
	/** Keys the editor holds back, handed over at the next flush. */
	let waiting: { tabId: string; text: string } | null = null;
	let flushes = 0;
	beforeEach(() => {
		waiting = null;
		flushes = 0;
		messageStore.setFlusher(() => {
			flushes++;
			const w = waiting;
			waiting = null;
			if (w) messageStore.updateContent(w.tabId, w.text);
			return !!w;
		});
		vi.mocked(listQuery).mockResolvedValue(page([row(0, 'M0'), row(1, 'M1'), row(2, 'M2')]));
		vi.mocked(listSaveMessages).mockReset().mockResolvedValue(written(3));
		vi.mocked(listExportCsv).mockReset().mockResolvedValue(written(3));
	});
	afterEach(() => messageStore.setFlusher(null));

	/** A tab of file `path` (charset as read: null for UTF-8) with list
	 *  `id`, shown in the panel. */
	async function fileTab(id = 'A', charset: string | null | undefined = null, path = '/logs/engine.log') {
		const tab = tabWith(info(id));
		messageStore.markSaved(tab.id, path, tab.content);
		messageStore.setCharset(tab.id, charset);
		store.show(tab);
		await flush();
		return () => messageStore.tabs.find((x) => x.id === tab.id)!;
	}
	/** The parse of the tab's text as it is now: list `id` of it. */
	const parseInto = (tab: () => { id: string }, id: string) => vi.fn(async () => {
		messageStore.updateParseResult(tab().id, { message_id: `p${id}`, tree_roots: [], list: info(id) } as unknown as ParseResult);
	});

	it('saves the messages shown, with the filter as typed, in the charset of the tab', async () => {
		const tab = await fileTab('A', 'windows-1252');
		const parse = vi.fn(async () => {});
		// Typed a moment ago: the pause before it filters is not over.
		store.setSearch('rossi');
		const pick = vi.fn(async () => '/out/rossi.hl7');
		expect(await store.saveShown(tab().id, pick, parse)).toEqual(written(3));
		expect(pick).toHaveBeenCalledOnce();
		expect(parse).not.toHaveBeenCalled();
		expect(vi.mocked(listSaveMessages)).toHaveBeenCalledWith('A', q('rossi'), '/out/rossi.hl7', 'windows-1252', null, '/logs/engine.log');
		// The panel shows what was saved.
		expect(store.query).toEqual(q('rossi'));
		expect(store.writing).toBeNull();
	});

	it("hands the editor's keys over and parses the edited text before the question, never saving the list of the text before", async () => {
		const tab = await fileTab('A');
		let pickedAt: string | null = null;
		waiting = { tabId: tab().id, text: 'MSH|edited' };
		const parse = parseInto(tab, 'B');
		const pick = vi.fn(async () => {
			pickedAt = tab().messageList?.id ?? null;
			return '/out/m.hl7';
		});
		await store.saveShown(tab().id, pick, parse);
		expect(flushes).toBeGreaterThan(0);
		expect(tab().content).toBe('MSH|edited');
		expect(parse).toHaveBeenCalledOnce();
		// The question was asked with the panel on the new list.
		expect(pickedAt).toBe('B');
		expect(store.info?.id).toBe('B');
		expect(vi.mocked(listSaveMessages).mock.calls.map((c) => c[0])).toEqual(['B']);
	});

	it('parses a list out of date first, as the Refresh button would', async () => {
		const tab = await fileTab('A');
		messageStore.updateContent(tab().id, 'MSH|changed');
		expect(tab().listStale).toBe(true);
		const parse = parseInto(tab, 'B');
		await store.exportCsv(tab().id, async () => '/out/list.csv', parse);
		expect(parse).toHaveBeenCalledOnce();
		expect(vi.mocked(listExportCsv).mock.calls[0][0]).toBe('B');
	});

	it('writes the list made while the dialog was open, and parses a text changed meanwhile', async () => {
		const tab = await fileTab('A');
		const parse = parseInto(tab, 'D');
		// A parse of the text brought a new list while the dialog was open.
		await store.saveShown(tab().id, async () => {
			messageStore.setMessageList(tab().id, info('C'));
			return '/out/1.hl7';
		}, parse);
		expect(parse).not.toHaveBeenCalled();
		expect(vi.mocked(listSaveMessages).mock.calls[0][0]).toBe('C');
		// The text changed while the dialog was open: parsed again after it.
		await store.exportCsv(tab().id, async () => {
			messageStore.updateContent(tab().id, 'MSH|again');
			return '/out/2.csv';
		}, parse);
		expect(parse).toHaveBeenCalledOnce();
		expect(vi.mocked(listExportCsv).mock.calls[0][0]).toBe('D');
	});

	it('writes nothing when the dialog is cancelled, or the text no longer has a list', async () => {
		const tab = await fileTab('A');
		expect(await store.saveShown(tab().id, async () => null, vi.fn(async () => {}))).toBeNull();
		messageStore.updateContent(tab().id, 'MSH|one message');
		const gone = vi.fn(async () => { messageStore.setMessageList(tab().id, null); });
		const pick = vi.fn(async () => '/out/x.csv');
		expect(await store.exportCsv(tab().id, pick, gone)).toBeNull();
		expect(pick).not.toHaveBeenCalled();
		expect(vi.mocked(listSaveMessages)).not.toHaveBeenCalled();
		expect(vi.mocked(listExportCsv)).not.toHaveBeenCalled();
		expect(store.writing).toBeNull();
	});

	it('runs one write at a time', async () => {
		const tab = await fileTab('A');
		const dialog = deferred<string | null>();
		const first = store.saveShown(tab().id, () => dialog.promise, vi.fn(async () => {}));
		await flush();
		expect(store.writing).toBe('messages');
		expect(await store.exportCsv(tab().id, async () => '/out/x.csv', vi.fn(async () => {}))).toBeNull();
		dialog.resolve('/out/x.hl7');
		expect(await first).toEqual(written(3));
		expect(store.writing).toBeNull();
		expect(vi.mocked(listExportCsv)).not.toHaveBeenCalled();
	});

	it('has the charset of a tab restored without it read from its file', async () => {
		const restored = await fileTab('A', null, '/logs/restored.hl7');
		// Restored from the session with its edits: the charset is not known.
		messageStore.setCharset(restored().id, undefined);
		await store.saveShown(restored().id, async () => '/out/r.hl7', vi.fn(async () => {}));
		expect(vi.mocked(listSaveMessages).mock.calls[0].slice(3, 5)).toEqual([null, '/logs/restored.hl7']);
		const utf8 = await fileTab('B', null, '/logs/utf8.hl7');
		await store.saveShown(utf8().id, async () => '/out/u.hl7', vi.fn(async () => {}));
		expect(vi.mocked(listSaveMessages).mock.calls[1].slice(3, 5)).toEqual([null, null]);
	});

	it("names the tab's own file to the backend, which refuses it under any name; the refusal is the note, not an error", async () => {
		const tab = await fileTab('A', null, '/logs/engine.log');
		// The backend's answer for a symbolic or hard link to the tab's file
		// (BridgeLabError::OverSourceFile).
		const refusal = 'Not written over the file the text was read from: /home/me/engine-link.log';
		vi.mocked(listSaveMessages).mockRejectedValueOnce(refusal);
		vi.mocked(listExportCsv).mockRejectedValueOnce(refusal);
		const saved = store.saveShown(tab().id, async () => '/home/me/engine-link.log', vi.fn(async () => {}));
		await expect(saved).rejects.toBe(refusal);
		expect(vi.mocked(listSaveMessages).mock.calls[0][5]).toBe('/logs/engine.log');
		const exported = store.exportCsv(tab().id, async () => '/home/me/engine-link.csv', vi.fn(async () => {}));
		await expect(exported).rejects.toBe(refusal);
		expect(vi.mocked(listExportCsv).mock.calls[0][5]).toBe('/logs/engine.log');
		expect(store.writing).toBeNull();
		expect(tabFileRefusal('messages', refusal)).toBe(
			'That is the file this tab shows. Choose another name: the messages go to a new file, and this one keeps them all.',
		);
		expect(tabFileRefusal('csv', new Error(refusal))).toBe(
			'That is the file this tab shows. Choose another name: the list goes to a file of its own, and this one stays as it is.',
		);
		// Any other failure is reported as one.
		expect(tabFileRefusal('messages', 'File error: Failed to write /out/x.hl7: Permission denied (os error 13)')).toBeNull();
		expect(tabFileRefusal('csv', undefined)).toBeNull();
		// A pasted text has no file of its own.
		const pasted = tabWith(info('P'));
		store.show(pasted);
		await flush();
		await store.saveShown(pasted.id, async () => '/out/p.hl7', vi.fn(async () => {}));
		expect(vi.mocked(listSaveMessages).mock.calls[1][5]).toBeNull();
	});

	it("knows the tab's own file at once by its path and by the file its links lead to", () => {
		const tab = { filePath: '/home/me/logs/engine.log', realPath: '/data/engine.log' };
		expect(isTabFile(tab, '/home/me/logs/../logs/engine.log')).toBe(true);
		expect(isTabFile(tab, '/data/engine.log')).toBe(true);
		expect(isTabFile(tab, '/home/me/engine.log')).toBe(false);
		expect(isTabFile({ filePath: 'C:\\Logs\\Engine.log', realPath: null }, 'c:\\logs\\engine.log')).toBe(true);
		expect(isTabFile({ filePath: null }, '/data/engine.log')).toBe(false);
	});

	it('exports the columns shown, in their order, with their names in the language of the app', async () => {
		const tab = await fileTab('A');
		store.addColumn('obr-4.2');
		store.moveColumn('OBR-4.2', -1);
		store.toggleColumn('date');
		store.sortBy('control');
		await store.exportCsv(tab().id, async () => '/out/list.csv', vi.fn(async () => {}));
		const [list, query, columns, labels, path, tabFile] = vi.mocked(listExportCsv).mock.calls[0];
		expect([list, path, tabFile]).toEqual(['A', '/out/list.csv', '/logs/engine.log']);
		expect(query).toEqual(q('', { sort: { column: 'control', descending: false } }));
		expect(columns).toEqual(['number', 'line', 'type', 'control', 'sender', 'patientId', 'patient', 'OBR-4.2', 'problems']);
		expect(labels.titles).toEqual(['#', 'Line', 'Type', 'Control ID', 'Sender', 'Patient ID', 'Patient', '', 'Problems']);
		expect(labels.bad_header).toContain('{reason}');
		expect(labels.other_charset).toContain('{charset}');
		expect([labels.filter, labels.search]).toEqual(['Filter', 'Search']);
	});
});

/** A saved layout read back as the store reads it. */
function readBack(value: string) {
	return JSON.parse(value).map((c: { id: string; width?: number }) => (c.width === undefined ? { id: c.id } : c));
}
