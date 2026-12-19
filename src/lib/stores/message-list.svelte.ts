/**
 * The message list panel's state: which list it shows (the active tab's),
 * the search, the rows loaded so far, the selected row, and the message
 * under the editor's caret (the status bar's "Message i of N").
 *
 * The rows stay in the backend: the panel asks for the pages that come
 * into view, 200 rows at a time. Every answer is checked against the list
 * and query (search, conditions, order) it was asked for, and dropped when
 * either has changed since (a newer parse, another letter typed): requests
 * may come back in any order.
 *
 * The filter (search box and conditions) and the order are each tab's
 * own, kept while another tab is shown; what the rows answer changes only
 * in takeSearch. The columns (which, in what order, how wide) are the
 * user's, the same for every text, and remembered across restarts (the
 * `message_list_columns` preference). Each row keeps the columns its
 * cells were read for, so a page read before the columns changed never
 * shows a cell under another column's header.
 *
 * A text read one message at a time (the list's mode `current`) has a
 * current message, which the tree, the panels and the tools describe: the
 * one the caret is in, or the one chosen in the list. When the caret moves
 * to another message, it is parsed alone (`focusMessage`) after a pause.
 *
 * What the panel shows can be written out: the messages, to a new file of
 * their own (`saveShown`), and the rows, as CSV (`exportCsv`). The backend
 * reads them from the list; the text is made current first.
 */
import type { ListInfo, MessageFocus, ParseResult } from '#lib/types/hl7.ts';
import {
	listQuery, listLocate, listLineMap, listMessageText, listBuild, listParseMessage, listCellCondition, listSaveMessages, listExportCsv,
	isOverTabFile, isSuperseded,
	type CsvLabels, type LineMap, type ListColumn, type ListCondition, type ListMessageRow, type ListQuery, type ListRow, type ListSort,
	type ListWritten, type SummaryColumn,
} from '#lib/ipc/message-list.ts';
import {
	FOLLOW_MS, LIST_PAGE, SEARCH_MS, SUMMARY_COLUMNS, SUMMARY_PLACE, appliedCondition, clampWidth, columnWidth, decodedAs, defaultLayout,
	focusLine, isSummaryColumn, messageAtLine, nextSort, normalisePath, pagesFor, queryKey, readLayout, readsOneAtATime, sameCondition,
	shownColumns, stepTarget, writeLayout, type ColumnLayout, type DraftCondition,
} from '#lib/hl7/message-list.ts';
import { getPreference, setPreference } from '#lib/ipc/database.ts';
import { t } from '#lib/i18n/index.ts';
import { samePath } from '#lib/paths.ts';
import { messageStore, type MessageTab } from './messages.svelte';
import { editorOptionsStore } from './editor-options.svelte';

/** The preference that remembers the columns. */
export const COLUMNS_PREFERENCE = 'message_list_columns';

/** An empty query: every row, in file order. */
const NO_QUERY: ListQuery = { text: '', conditions: [], any: false, sort: null };

/**
 * `ask` again once if the backend dropped it for another request on the
 * same list while its answer is still `wanted` (the panel's own list and
 * search have not changed since).
 */
async function askAgainIfSuperseded<T>(ask: () => Promise<T>, wanted: () => boolean): Promise<T> {
	try {
		return await ask();
	} catch (e) {
		if (isSuperseded(e) && wanted()) return ask();
		throw e;
	}
}

/** What the panel keeps of a tab while another is shown: its filter and
 *  order as written, and its selected message. */
interface TabMemo {
	search: string;
	conditions: DraftCondition[];
	any: boolean;
	sort: ListSort | null;
	selectedMessage: number | null;
}

/** The pages of a view, each with the columns its rows were read for. */
type PageKey = string;

/** `sort` if `columns` show the column it sorts by (`#` always counts),
 *  else null: the order of the file. */
function sortable(sort: ListSort | null, columns: readonly ListColumn[]): ListSort | null {
	return sort && (sort.column === 'number' || columns.includes(sort.column)) ? sort : null;
}

/** The CSV's words in the user's language: the panel's column names (a
 *  field column's the backend writes), and the ⚠ column's and the
 *  footer's. The ⚠ column's texts keep their placeholders, which the
 *  backend fills for each message. */
export function csvLabels(columns: readonly ListColumn[]): CsvLabels {
	return {
		titles: columns.map((c) => (isSummaryColumn(c) ? t(`list.col.${c}`) : '')),
		bad_header: t('list.badHeader'),
		other_charset: t('list.otherCharset'),
		filter: t('list.csvFilter'),
		search: t('list.csvSearch'),
	};
}

/** A write of what the panel shows: the messages, or the rows as CSV. */
export type ListWriteKind = 'messages' | 'csv';

/**
 * True when `path` is the file `tab` shows, by its path or the one its
 * symbolic links lead to: a write there is refused at once. The backend
 * refuses it in any case, and also knows the file by any other name (a
 * link to it, a hard link): see tabFileRefusal.
 */
export function isTabFile(tab: Pick<MessageTab, 'filePath' | 'realPath'>, path: string): boolean {
	return [tab.filePath, tab.realPath].some((own) => !!own && samePath(path, own));
}

/** The note that the file chosen for a write (`kind`) is the tab's own:
 *  the messages it does not show would be gone from it, or the whole of it
 *  replaced by the CSV, while the tab still shows it as it was. */
export function tabFileNote(kind: ListWriteKind): string {
	return t(kind === 'messages' ? 'list.saveOverSource' : 'list.exportOverSource');
}

/** tabFileNote when `e`, a failed write, is the backend's refusal to
 *  write over the tab's own file; null for any other failure. */
export function tabFileRefusal(kind: ListWriteKind, e: unknown): string | null {
	return isOverTabFile(e) ? tabFileNote(kind) : null;
}

class MessageListStore {
	/** View → Messages: the panel is open. It shows while the active tab
	 *  has a list. */
	panelOpen = $state(false);
	/** Bumped to bring the panel to the front of the bottom panels. */
	frontStamp = $state(0);

	/** The list shown: the active tab's. */
	info = $state.raw<ListInfo | null>(null);
	/** The search box, the conditions and All/Any as written, and the order
	 *  of the rows; and the query the rows answer (what is written, after a
	 *  pause in typing, without the conditions that cannot filter yet). */
	search = $state('');
	conditions = $state.raw<DraftCondition[]>([]);
	any = $state(false);
	sort = $state.raw<ListSort | null>(null);
	query = $state.raw<ListQuery>(NO_QUERY);
	/** The columns, their order and widths (see COLUMNS_PREFERENCE). */
	layout = $state.raw<ColumnLayout>(defaultLayout());
	/** The catalogue's name of each field column, from the latest page. */
	names = $state.raw<ReadonlyMap<ListColumn, string>>(new Map());
	/** Rows of the current view, null until the first page is in. */
	total = $state<number | null>(null);
	/** How many of the rows are messages. */
	messages = $state(0);
	/** The rows loaded, by page. */
	pages = $state.raw<Map<number, ListRow[]>>(new Map());
	error = $state('');
	/** The selected row of the view. */
	selected = $state<number | null>(null);
	/** A request to scroll a row into view (`center` for a jump). */
	scrollRequest = $state.raw<{ row: number; center: boolean; stamp: number } | null>(null);
	/** The message under the editor's caret, when the caret is in one. */
	cursorMessage = $state<number | null>(null);

	private tabId: string | null = null;
	/** The message of the selected row: kept across a new list (an edit
	 *  made one) and a new search, by number. */
	private selectedMessage: number | null = null;
	private lineMap = $state.raw<({ id: string } & LineMap) | null>(null);
	/** The line map being read, by list: what waits for it (see mapOf). */
	private mapLoad: { id: string; done: Promise<void> } | null = null;
	/** A request to make a message current, by list and message: a second
	 *  request for the same one waits for it instead of asking again. */
	private focusing: { list: string; index: number; done: Promise<boolean> } | null = null;
	/** Bumped for each request to make a message current: an answer to an
	 *  older one is dropped (the caret moved on meanwhile). */
	private focusToken = 0;

	/** Called when a tab's current message changes without a parse of its
	 *  text (`focusMessage`): a validation report on screen follows it. */
	onCurrentMessage: ((tabId: string, result: ParseResult) => void) | null = null;
	/** Bumped for each new list or search: answers to older ones are dropped. */
	private token = 0;
	/** Pages on their way, by page and the columns asked for. */
	private inFlight = new Set<string>();
	/** The columns each loaded page was read for (see columnsKey). */
	private pageKeys = new Map<number, PageKey>();
	private searchTimer: ReturnType<typeof setTimeout> | null = null;
	private followTimer: ReturnType<typeof setTimeout> | null = null;
	private memo = new Map<string, TabMemo>();
	private conditionIds = 0;

	/** The columns shown, left to right. */
	columns = $derived<ListColumn[]>(shownColumns(this.layout, this.info?.has_log ?? false));
	/** The columns asked of the backend: those shown, and the type, which
	 *  names a message's tab when it opens on its own. */
	private requested = $derived<ListColumn[]>(this.columns.includes('type') ? this.columns : [...this.columns, 'type']);
	/** Changes with the columns asked for: the panel asks again for the
	 *  rows in view, read for them. */
	columnsKey = $derived<PageKey>(this.requested.join('\n'));

	/** Changes with each new list or search: the panel asks again for the
	 *  rows in view. */
	version = $state(0);
	/** The version the loaded pages are of: a new list of the same tab keeps
	 *  showing the rows of the old one until its own come in, instead of
	 *  going blank at every parse while the user types. */
	private pagesVersion = $state(0);

	/** The rows on screen are those of the list and search shown: until
	 *  then (the first page of a new list on its way) they are inert. */
	get current(): boolean {
		return this.info !== null && this.pagesVersion === this.version && this.total !== null;
	}

	/** Whether `row` was read from the list shown: a row the panel still
	 *  holds from another list (another tab's, or this tab's before an
	 *  edit) must not be acted on, as its index names another message. */
	owns(row: ListRow | null | undefined): boolean {
		return !!row && !!row.list && row.list === this.info?.id;
	}

	// --- What is shown ---------------------------------------------------

	/** Show `tab`'s list (the active tab's): call when the active tab or
	 *  its list changes. The search and the selected message of each tab
	 *  are kept while another is shown. */
	show(tab: MessageTab | undefined): void {
		const tabId = tab?.id ?? null;
		const info = tab?.messageList ?? null;
		// Another tab: none of the rows on screen belong to it.
		const otherTab = tabId !== this.tabId;
		if (otherTab) {
			if (this.tabId) {
				this.memo.set(this.tabId, {
					search: this.search, conditions: this.conditions, any: this.any, sort: this.sort, selectedMessage: this.selectedMessage,
				});
			}
			const memo = (tabId && this.memo.get(tabId)) || { search: '', conditions: [], any: false, sort: null, selectedMessage: null };
			this.tabId = tabId;
			this.search = memo.search;
			this.conditions = memo.conditions;
			this.any = memo.any;
			// An order by a column removed while another tab was shown goes
			// back to the file's.
			this.sort = sortable(memo.sort, shownColumns(this.layout, info?.has_log ?? false));
			// That tab's filter as written is the one its rows answer.
			this.query = this.written();
			this.selectedMessage = memo.selectedMessage;
			this.cursorMessage = null;
		} else if (info?.id === this.info?.id) {
			return;
		}
		// The new list is asked for with the filter the panel shows, typed
		// a moment ago or not (the pause before it runs is cut short).
		this.takeSearch();
		const keep = !otherTab && this.info !== null && info !== null;
		this.info = info;
		this.restart(keep);
		if (!info) {
			this.lineMap = null;
			this.cursorMessage = null;
			return;
		}
		void this.loadLineMap(info.id);
	}

	/** A closed tab's memo goes with it. */
	forget(tabIds: Iterable<string>): void {
		const open = new Set(tabIds);
		for (const id of [...this.memo.keys()]) if (!open.has(id)) this.memo.delete(id);
	}

	/** Start again on the current list and search, and find the selected
	 *  message in the new view. `keep`: the same tab's list made again
	 *  (an edit): its rows stay on screen until the new ones are in, and
	 *  the view scrolls only if the selected row left it. */
	private restart(keep = false): void {
		this.token++;
		this.version = this.token;
		this.inFlight.clear();
		this.error = '';
		if (!keep) {
			this.pages = new Map();
			this.pageKeys = new Map();
			this.pagesVersion = this.token;
			this.total = null;
			this.messages = 0;
			this.selected = null;
			// Another list or search starts at the top (unless the selected
			// message is found in it, below).
			this.scrollRequest = { row: 0, center: false, stamp: Date.now() };
		}
		if (!this.info) return;
		void this.start(this.token, keep);
	}

	/** The first page, then the selected message's row: the row is looked
	 *  for in the view the page has made, not in a second scan beside it. */
	private async start(token: number, keep: boolean): Promise<void> {
		await this.loadPage(0);
		const info = this.info;
		if (token !== this.token || !info) return;
		const index = this.selectedMessage;
		if (index !== null && index < info.count) await this.select(index, !keep);
		else if (keep) this.selected = null;
	}

	// --- Search, conditions and order ------------------------------------

	/** The search box changed: the rows follow after a pause in typing. */
	setSearch(text: string): void {
		this.search = text;
		this.applySoon();
	}

	/** Run the filter as written now (Enter in a box). */
	applySearch(): void {
		if (this.takeSearch()) this.restart();
	}

	/** Run the filter as written after a pause in typing. */
	private applySoon(): void {
		if (this.searchTimer) clearTimeout(this.searchTimer);
		this.searchTimer = setTimeout(() => this.applySearch(), SEARCH_MS);
	}

	/** The query the panel's filter and order make, as written now: the
	 *  conditions that cannot filter yet (no field, a field that is no
	 *  path, no value) are left out; All or Any counts from two on. */
	private written(): ListQuery {
		const conditions = this.conditions.map(appliedCondition).filter((c): c is ListCondition => c !== null);
		return { text: this.search.trim(), conditions, any: this.any && conditions.length > 1, sort: this.sort };
	}

	/** The query the rows answer becomes the one the panel shows. Apart
	 *  from a tab switch, which brings back that tab's filter and query
	 *  together, the query changes only here. True when it changed. */
	private takeSearch(): boolean {
		if (this.searchTimer) clearTimeout(this.searchTimer);
		this.searchTimer = null;
		const query = this.written();
		if (queryKey(query) === queryKey(this.query)) return false;
		this.query = query;
		return true;
	}

	/** A new, empty condition at the end; its ID. */
	addCondition(): number {
		const id = ++this.conditionIds;
		this.conditions = [...this.conditions, { id, path: '', op: 'eq', value: '', case_sensitive: false }];
		return id;
	}

	/** A condition changed. A field or value being typed filters after a
	 *  pause; another operator or the Aa button at once. */
	updateCondition(id: number, change: Partial<Omit<DraftCondition, 'id'>>): void {
		this.conditions = this.conditions.map((c) => (c.id === id ? { ...c, ...change } : c));
		if ('op' in change || 'case_sensitive' in change) this.applySearch();
		else this.applySoon();
	}

	removeCondition(id: number): void {
		this.conditions = this.conditions.filter((c) => c.id !== id);
		this.applySearch();
	}

	/** All the conditions must hold, or any of them. */
	setAny(any: boolean): void {
		this.any = any;
		this.applySearch();
	}

	/** No condition any more (the search box stays as it is). */
	clearConditions(): void {
		this.conditions = [];
		this.any = false;
		this.applySearch();
	}

	/**
	 * "Filter by this value" on `row`'s cell in `column`: a condition on
	 * the column's field, equal to the message's value, joins the filter
	 * (unless it is there already). Nothing happens when the row is not of
	 * the list shown and up to date, then or once the backend answers
	 * (another tab, a text edited or parsed again): its index names another
	 * message, or an earlier version of it. True when the filter has the
	 * condition.
	 */
	async filterByValue(row: ListMessageRow, column: ListColumn): Promise<boolean> {
		const usable = () => this.owns(row) && this.current && !messageStore.tabs.find((t) => t.id === this.tabId)?.listStale;
		if (!usable()) return false;
		let found: ListCondition | null;
		try {
			found = await listCellCondition(row.list!, row.index, column);
		} catch {
			return false;
		}
		if (!found || !usable()) return false;
		const condition = found;
		if (!this.conditions.some((c) => sameCondition(c, condition))) {
			this.conditions = [...this.conditions, { id: ++this.conditionIds, ...condition }];
		}
		this.applySearch();
		return true;
	}

	/** A click on `column`'s header: the rows sorted by it (see nextSort). */
	sortBy(column: ListColumn): void {
		this.sort = nextSort(this.sort, column);
		this.applySearch();
	}

	// --- Columns ------------------------------------------------------------

	/** The columns as remembered: read once, at start. */
	async loadLayout(): Promise<void> {
		try {
			this.setLayout(readLayout(await getPreference(COLUMNS_PREFERENCE)), false);
		} catch { /* web mode: the default columns */ }
	}

	/** `layout` becomes the columns, remembered unless `save` is false. An
	 *  order by a column no longer shown goes back to the file's. */
	private setLayout(layout: ColumnLayout, save = true): void {
		this.layout = layout;
		if (save) void setPreference(COLUMNS_PREFERENCE, writeLayout(layout)).catch(() => {});
		if (this.sort && !sortable(this.sort, this.columns)) {
			this.sort = null;
			this.applySearch();
		}
	}

	/**
	 * Add a column for the field `text` names (`OBR-4.2`), at the right.
	 * What is wrong with it, if anything: `path` (not a field path),
	 * `exists` (that column is there already); null once added.
	 */
	addColumn(text: string): 'path' | 'exists' | null {
		const path = normalisePath(text);
		if (!path) return 'path';
		if (this.layout.some((c) => c.id === path)) return 'exists';
		this.setLayout([...this.layout, { id: path }]);
		return null;
	}

	/** Show or hide a summary column (`#` stays); shown again, it takes its
	 *  default place among the summary columns shown. */
	toggleColumn(id: SummaryColumn): void {
		if (id === 'number') return;
		if (this.layout.some((c) => c.id === id)) {
			this.setLayout(this.layout.filter((c) => c.id !== id));
			return;
		}
		const place = (c: ListColumn) => SUMMARY_PLACE.indexOf(c as SummaryColumn);
		const at = this.layout.findIndex((c) => place(c.id) > place(id));
		const layout = [...this.layout];
		layout.splice(at < 0 ? layout.length : at, 0, { id });
		this.setLayout(layout);
	}

	/** Remove a column (`#` stays). */
	removeColumn(id: ListColumn): void {
		if (id === 'number') return;
		this.setLayout(this.layout.filter((c) => c.id !== id));
	}

	/** Move a column one place left (-1) or right (1). */
	moveColumn(id: ListColumn, step: -1 | 1): void {
		const from = this.layout.findIndex((c) => c.id === id);
		const to = from + step;
		if (from < 0 || to < 0 || to >= this.layout.length) return;
		const layout = [...this.layout];
		[layout[from], layout[to]] = [layout[to], layout[from]];
		this.setLayout(layout);
	}

	/** The width the user dragged a column to. */
	setColumnWidth(id: ListColumn, width: number): void {
		this.setLayout(this.layout.map((c) => (c.id === id ? { ...c, width: clampWidth(width) } : c)));
	}

	/** A column's width now. */
	widthOf(id: ListColumn): number {
		return columnWidth(this.layout, id);
	}

	/** Back to the default columns and widths. */
	resetColumns(): void {
		this.setLayout(defaultLayout());
	}

	/** The summary columns hidden now, which the Columns menu offers. */
	get hiddenColumns(): SummaryColumn[] {
		return SUMMARY_COLUMNS.filter((c) => !this.layout.some((l) => l.id === c));
	}

	/** The field columns the user added: the condition's field offers them. */
	get fieldColumns(): string[] {
		return this.layout.map((c) => c.id).filter((id) => !isSummaryColumn(id));
	}

	// --- Rows --------------------------------------------------------------

	/** Rows `start..end` are in view: load the pages they are on. */
	need(start: number, end: number): void {
		if (!this.info) return;
		const key = this.columnsKey;
		if (this.total === null) {
			// Nothing came of the first page (dropped): ask for it again.
			if (!this.inFlight.has(`0|${key}`) && !this.error) void this.loadPage(0);
			return;
		}
		const current = this.pagesVersion === this.token;
		for (const p of pagesFor(start, end, LIST_PAGE, this.total)) {
			// A page read for other columns is read again for these.
			const fresh = current && this.pages.has(p) && this.pageKeys.get(p) === key;
			if (!fresh && !this.inFlight.has(`${p}|${key}`)) void this.loadPage(p);
		}
	}

	/** Row `i` of the view, its page loaded first when it is not in yet
	 *  (End pressed on a long list). */
	async loadRow(i: number): Promise<ListRow | undefined> {
		if (this.pagesVersion === this.token && this.rowAt(i)) return this.rowAt(i);
		const token = this.token;
		await this.loadPage(Math.floor(i / LIST_PAGE));
		return token === this.token && this.pagesVersion === token ? this.rowAt(i) : undefined;
	}

	/** Row `i` of the view, once its page is in. */
	rowAt(i: number): ListRow | undefined {
		return this.pages.get(Math.floor(i / LIST_PAGE))?.[i % LIST_PAGE];
	}

	private async loadPage(p: number): Promise<void> {
		const info = this.info;
		if (!info) return;
		const token = this.token;
		const query = this.query;
		const columns = this.requested;
		const key = this.columnsKey;
		const flight = `${p}|${key}`;
		this.inFlight.add(flight);
		try {
			const page = await askAgainIfSuperseded(() => listQuery(info.id, query, columns, p * LIST_PAGE, LIST_PAGE), () => token === this.token);
			if (token !== this.token) return;
			this.total = page.total;
			this.messages = page.messages;
			// Names come with the columns they were read for: an answer for
			// earlier columns would leave a new field's header without one.
			if (page.names && key === this.columnsKey) this.names = new Map(columns.map((c, i) => [c, page.names?.[i] ?? '']));
			const sameVersion = this.pagesVersion === token;
			// A page read for earlier columns, answered after the same page
			// read for the columns now: the newer stays.
			if (sameVersion && key !== this.columnsKey && this.pageKeys.get(p) === this.columnsKey) return;
			// The first page of a new version replaces the old rows at once.
			const pages = sameVersion ? new Map(this.pages) : new Map<number, ListRow[]>();
			if (!sameVersion) this.pageKeys = new Map();
			// Each row says which list it was read from (see owns), and a
			// message's row which columns its cells are of.
			pages.set(p, page.rows.map((r) => (r.kind === 'message' ? { ...r, list: info.id, columns } : { ...r, list: info.id })));
			this.pageKeys.set(p, key);
			this.pages = pages;
			this.pagesVersion = token;
		} catch (e) {
			if (token !== this.token || isSuperseded(e)) return;
			this.error = String(e);
		} finally {
			if (token === this.token) this.inFlight.delete(flight);
		}
	}

	/** `row`'s cell in `column`, if it was read for that column. */
	cellOf(row: ListMessageRow, column: ListColumn): ListMessageRow['cells'][number] | undefined {
		const at = (row.columns ?? this.requested).indexOf(column);
		return at < 0 ? undefined : row.cells[at];
	}

	/** Select row `row` (a click, a key). */
	selectRow(row: number): void {
		this.selected = row;
		const r = this.rowAt(row);
		this.selectedMessage = r?.kind === 'message' && this.owns(r) ? r.index : null;
	}

	/** The selected row turned out to be `row` once its page came in. */
	noteSelected(row: ListRow | undefined): void {
		if (row?.kind === 'message' && this.owns(row)) this.selectedMessage = row.index;
	}

	/** Select message `index` (from 0) and scroll it into view, if the
	 *  current view holds it. */
	async select(index: number, center = false): Promise<boolean> {
		const info = this.info;
		if (!info) return false;
		const token = this.token;
		const query = this.query;
		this.selectedMessage = index;
		try {
			const row = await askAgainIfSuperseded(() => listLocate(info.id, query, index), () => token === this.token);
			if (token !== this.token || this.info?.id !== info.id || this.selectedMessage !== index) return false;
			this.selected = row;
			if (row !== null) this.scrollRequest = { row, center, stamp: Date.now() };
			return row !== null;
		} catch {
			return false;
		}
	}

	// --- The editor's caret ----------------------------------------------

	private loadLineMap(id: string): Promise<void> {
		const done = this.readLineMap(id);
		this.mapLoad = { id, done };
		return done;
	}

	private async readLineMap(id: string): Promise<void> {
		try {
			const map = await listLineMap(id);
			if (this.info?.id !== id) return;
			this.lineMap = { id, ...map };
			// A new list: where the caret is is looked at afresh, as the caret
			// may have moved to another message while the text was parsed.
			const line = messageStore.activeTab?.cursorLine;
			if (line !== undefined) this.cursorAt(line, true);
		} catch { /* the status bar says "N messages" only */ }
	}

	/**
	 * The line map of the list `tab` (the active tab) holds now, once it is
	 * in; null when there is none. Right after a parse the list shown may
	 * still be the tab's earlier one (the panel takes the new one when the
	 * window next updates): it is taken here first.
	 */
	private async mapOf(tab: MessageTab): Promise<({ id: string } & LineMap) | null> {
		const id = tab.messageList?.id;
		if (!id || tab.id !== messageStore.activeTabId) return null;
		if (this.info?.id !== id || this.tabId !== tab.id) this.show(tab);
		if (this.info?.id !== id) return null;
		if (this.lineMap?.id !== id) {
			if (this.mapLoad?.id !== id) void this.loadLineMap(id);
			await this.mapLoad?.done;
		}
		return this.lineMap?.id === id ? this.lineMap : null;
	}

	/** The line map of the list shown, once it is in. */
	private get map(): ({ id: string } & LineMap) | null {
		const map = this.lineMap;
		return map && map.id === this.info?.id ? map : null;
	}

	/** The editor's caret is on line `line` (from 1): the status bar names
	 *  its message at once; after a pause the rows follow, and so does the
	 *  current message of a text read one message at a time. `again`: look
	 *  even if the caret is in the message it was in (a new list). */
	cursorAt(line: number, again = false): void {
		const map = this.map;
		if (!map) return;
		const index = messageAtLine(map.starts, map.ends, line - 1);
		if (index === this.cursorMessage && !again) return;
		this.cursorMessage = index;
		if (this.followTimer) clearTimeout(this.followTimer);
		this.followTimer = setTimeout(() => {
			this.followTimer = null;
			this.follow(this.cursorMessage);
		}, FOLLOW_MS);
	}

	/** The rows follow the caret: select its message when another row is
	 *  selected (a click in the list put the caret there: nothing to do).
	 *  On a line between messages, the current message stays. */
	private follow(index: number | null): void {
		if (index === null) return;
		if (this.info?.mode === 'current') void this.focusMessage(index);
		if (index === this.selectedMessage || !this.panelOpen) return;
		void this.select(index);
	}

	// --- The current message (a text read one message at a time) ----------

	/**
	 * Make message `index` of the list shown the current one of its tab:
	 * parsed alone in the backend, without sending the text again. True
	 * once it is the current one; false when it cannot be made so: the
	 * list is not read one message at a time, the tab's text changed since
	 * the list was made (the next parse of the text brings the message at
	 * the caret), or another message was asked for meanwhile.
	 */
	focusMessage(index: number): Promise<boolean> {
		const info = this.info;
		const tabId = this.tabId;
		const tab = messageStore.tabs.find((t) => t.id === tabId);
		if (!info || info.mode !== 'current' || !tab || tab.messageList?.id !== info.id || tab.listStale) {
			return Promise.resolve(false);
		}
		if (this.focusing?.list === info.id && this.focusing.index === index) return this.focusing.done;
		const token = ++this.focusToken;
		this.focusing = null;
		// Already the current one: whatever was asked before is not wanted.
		if (tab.messageFocus?.index === index) return Promise.resolve(true);
		const done = this.parseCurrent(tab.id, info.id, index, token);
		this.focusing = { list: info.id, index, done };
		void done.finally(() => {
			if (this.focusing?.done === done) this.focusing = null;
		});
		return done;
	}

	/** Message `index` of list `listId` parsed alone, made the current one
	 *  of tab `tabId` unless another was asked for since (`token`). */
	private async parseCurrent(tabId: string, listId: string, index: number, token: number): Promise<boolean> {
		try {
			const result = await listParseMessage(listId, index);
			if (token !== this.focusToken) return false;
			const applied = messageStore.setCurrentMessage(tabId, listId, result);
			if (applied) this.onCurrentMessage?.(tabId, result);
			return applied;
		} catch {
			return false;
		}
	}

	/** The line (0-based) a parse of `tab`'s text describes the message of,
	 *  when the text is read one message at a time (see focusLine). */
	focusLineFor(tab: { id: string; cursorLine: number; messageFocus?: MessageFocus | null }): number {
		const caret = Math.max(0, tab.cursorLine - 1);
		const map = this.map;
		const inMessage = map && tab.id === this.tabId ? messageAtLine(map.starts, map.ends, caret) !== null : null;
		return focusLine(caret, tab.messageFocus, inMessage);
	}

	/**
	 * Before an action on "the current message" of tab `tabId` (the active
	 * tab) read one message at a time: Copy, Send, the tools, F6. The text
	 * is parsed again first if it changed since its list was made (`parse`,
	 * the automatic parse), then the message at the caret is made the
	 * current one and waited for: the caret may have just moved into it,
	 * and the current message is still the one it left (it follows after a
	 * pause). On a line between messages the current one stays.
	 *
	 * What the action is to work on: the tab's list and current message;
	 * `whole` when the text is (now) read whole; null when the message at
	 * the caret cannot be told (the tab changed, a request failed or was
	 * overtaken by another), and the action must not run.
	 */
	async settle(tabId: string, parse: () => Promise<void>): Promise<{ list: string; index: number } | 'whole' | null> {
		const tabNow = () => (messageStore.activeTabId === tabId ? messageStore.tabs.find((t) => t.id === tabId) : undefined);
		let tab = tabNow();
		if (!tab) return null;
		if (!readsOneAtATime(tab)) return 'whole';
		if (tab.listStale) {
			await parse();
			tab = tabNow();
			if (!tab || tab.listStale) return null;
			if (!readsOneAtATime(tab)) return 'whole';
		}
		const map = await this.mapOf(tab);
		tab = tabNow();
		if (!map || !tab || tab.listStale || tab.messageList?.id !== map.id) return null;
		const index = messageAtLine(map.starts, map.ends, tab.cursorLine - 1);
		if (index !== null && !(await this.focusMessage(index))) return null;
		tab = tabNow();
		const focus = tab?.messageFocus;
		if (!tab || tab.listStale || tab.messageList?.id !== map.id || !focus) return null;
		if (index !== null && focus.index !== index) return null;
		return { list: map.id, index: focus.index };
	}

	/**
	 * The current message of tab `tabId` as written in the text (from its
	 * MSH to its last segment), once settled (see settle): the message at
	 * the caret, as it is now. Null when it cannot be told, or the text
	 * changed while it was read (that message may have changed). Rejects
	 * when the backend cannot read it.
	 */
	async currentText(tabId: string, parse: () => Promise<void>): Promise<string | null> {
		const at = await this.settle(tabId, parse);
		if (!at || at === 'whole') return null;
		const text = await listMessageText(at.list, at.index);
		const tab = messageStore.tabs.find((t) => t.id === tabId);
		return tab?.messageList?.id === at.list && !tab.listStale && tab.messageFocus?.index === at.index ? text : null;
	}

	/**
	 * View → Next / Previous message for tab `tabId` (the active tab): the
	 * text parsed again first if it changed since its list was made
	 * (`parse`), and the line map of the list that comes of it waited for.
	 * The message to go to and where its MSH is; null past either end, or
	 * when the tab changed meanwhile.
	 */
	async step(tabId: string, step: 1 | -1, parse: () => Promise<void>): Promise<{ index: number; line: number; col: number } | null> {
		const tabNow = () => (messageStore.activeTabId === tabId ? messageStore.tabs.find((t) => t.id === tabId) : undefined);
		let tab = tabNow();
		if (!tab?.messageList) return null;
		if (tab.listStale) {
			await parse();
			tab = tabNow();
			if (!tab?.messageList || tab.listStale) return null;
		}
		const map = await this.mapOf(tab);
		tab = tabNow();
		if (!map || !tab || tab.messageList?.id !== map.id) return null;
		return this.stepFrom(tab.cursorLine, step, readsOneAtATime(tab) ? (tab.messageFocus?.index ?? null) : null);
	}

	/** View → Next / Previous message from the caret on line `line` (from
	 *  1), or from `current` (the current message of a text read one at a
	 *  time) when the caret is between messages: the message to go to,
	 *  where its MSH is (0-based line, column); null past either end, or
	 *  before the line map is in. */
	stepFrom(line: number, step: 1 | -1, current: number | null = null): { index: number; line: number; col: number } | null {
		const map = this.map;
		if (!map) return null;
		const index = stepTarget(step, line - 1, map.starts, map.ends, current);
		return index === null ? null : { index, line: map.starts[index], col: map.cols[index] ?? 0 };
	}

	// --- Panel -------------------------------------------------------------

	/** A file of several messages was opened: the panel comes up, unless
	 *  Settings → Parser says not to. Pasting, editing and restoring the
	 *  session never open it. */
	fileOpened(): void {
		if (!editorOptionsStore.listAutoOpen) return;
		this.panelOpen = true;
		this.frontStamp++;
	}

	// --- Writing out ---------------------------------------------------------

	/** What is being written: the messages shown (`messages`) or the rows
	 *  as CSV (`csv`), from the question where to until it is written. */
	writing = $state<ListWriteKind | null>(null);

	/**
	 * Before tab `tabId`'s list (the active tab's) is written out: the
	 * editor's waiting keys handed over, the text parsed again if it
	 * changed since its list was made (`parse`, the automatic parse), and
	 * the filter as written applied at once (the pause after typing cut
	 * short). What is written is then the text as it is now, never an
	 * earlier version of a message just edited, and the rows the panel
	 * shows. The list and query to write; null when the tab has no list
	 * any more (or is not the active one), or its list cannot be brought
	 * up to date.
	 */
	async listToWrite(tabId: string, parse: () => Promise<void>): Promise<{ list: ListInfo; query: ListQuery } | null> {
		messageStore.flushEdits();
		const tabNow = () => (messageStore.activeTabId === tabId ? messageStore.tabs.find((x) => x.id === tabId) : undefined);
		let tab = tabNow();
		if (!tab?.messageList) return null;
		if (tab.listStale || tab.textPending) {
			await parse();
			tab = tabNow();
			if (!tab?.messageList || tab.listStale || tab.textPending) return null;
		}
		// The panel takes the new list now, as it would when the window
		// next updates.
		if (this.tabId !== tab.id || this.info?.id !== tab.messageList.id) this.show(tab);
		if (this.tabId !== tab.id || this.info?.id !== tab.messageList.id) return null;
		this.applySearch();
		return { list: tab.messageList, query: this.query };
	}

	/**
	 * Write tab `tabId`'s list out (`kind`): made current first, asked
	 * where (`pick`, the save dialog: null to cancel), and made current
	 * again, as the text may have changed or been parsed again while the
	 * dialog was open; then written (`write`) from the list and query of
	 * that moment, never over the tab's own file. What was written; null
	 * when nothing was (cancelled, the list gone, another write still
	 * running). Rejects when the backend cannot write, or will not: the
	 * file chosen is the tab's own by another name (see tabFileRefusal).
	 */
	private async writeOut(
		kind: ListWriteKind,
		tabId: string,
		pick: () => Promise<string | null>,
		parse: () => Promise<void>,
		write: (at: { list: ListInfo; query: ListQuery }, path: string) => Promise<ListWritten>,
	): Promise<ListWritten | null> {
		if (this.writing) return null;
		this.writing = kind;
		try {
			if (!(await this.listToWrite(tabId, parse))) return null;
			const path = await pick();
			if (!path) return null;
			const at = await this.listToWrite(tabId, parse);
			return at ? await write(at, path) : null;
		} finally {
			this.writing = null;
		}
	}

	/**
	 * Save the messages the panel shows for tab `tabId` (its filter and
	 * order; with none, every message: a log without its log text) to a
	 * new file: each as written in the text, without log text or batch
	 * envelopes, in the charset the tab would be saved in. A save of no
	 * message writes no file (`rows` 0). See writeOut.
	 */
	saveShown(tabId: string, pick: () => Promise<string | null>, parse: () => Promise<void>): Promise<ListWritten | null> {
		return this.writeOut('messages', tabId, pick, parse, ({ list, query }, path) => {
			const tab = messageStore.tabs.find((x) => x.id === tabId);
			// A tab that does not know its file's charset (restored with its
			// edits) has it read from its file, as Save does.
			const source = tab && tab.charset === undefined ? tab.filePath : null;
			return listSaveMessages(list.id, query, path, tab?.charset ?? null, source, tab?.filePath ?? null);
		});
	}

	/**
	 * Export the rows the panel shows for tab `tabId` as CSV: the columns
	 * shown, in their order and with their names in the user's language,
	 * and what the rows are filtered by under them. See writeOut.
	 */
	exportCsv(tabId: string, pick: () => Promise<string | null>, parse: () => Promise<void>): Promise<ListWritten | null> {
		return this.writeOut('csv', tabId, pick, parse, ({ list, query }, path) => {
			const columns = this.columns;
			const tab = messageStore.tabs.find((x) => x.id === tabId);
			return listExportCsv(list.id, query, columns, csvLabels(columns), path, tab?.filePath ?? null);
		});
	}

	// --- Actions -----------------------------------------------------------

	/** The message of `row`, as written; null when the row is not of the
	 *  list shown, or the list was made again while the text was read (the
	 *  text would be an earlier version of the message). */
	async messageText(row: ListRow & { kind: 'message' }): Promise<string | null> {
		if (!this.owns(row)) return null;
		const text = await listMessageText(row.list!, row.index);
		return this.owns(row) ? text : null;
	}

	/**
	 * Tab `tabId` holds `value`, which was not parsed into a result that
	 * carries its list: it did not parse as a whole (a log that starts with
	 * a line of its own), it is FHIR (`fhir`), or it was not parsed at all
	 * (empty, too short, no header). Every way a tab's text changes ends
	 * either in a parse result, which brings the list or its absence, or
	 * here, so the list always follows the text:
	 * - a text without MSH, or FHIR, holds no message: the list goes, and
	 *   with it the panel's rows and the status bar's count (the backend
	 *   releases it once no tab names it, see message-gc);
	 * - otherwise the backend lists it, or says there are fewer than two.
	 * Nothing happens when the tab holds another text by then.
	 */
	async textParsedWithoutList(tabId: string, value: string, fhir = false): Promise<void> {
		const holds = () => messageStore.tabs.find((t) => t.id === tabId)?.content === value;
		const tab = messageStore.tabs.find((t) => t.id === tabId);
		if (!tab || !holds()) return;
		if (fhir || !value.includes('MSH')) {
			if (tab.messageList || tab.listStale) messageStore.setMessageList(tabId, null);
			return;
		}
		try {
			const info = await listBuild(value, decodedAs(tab));
			if (holds()) messageStore.setMessageList(tabId, info);
		} catch { /* the list stays as it was, marked out of date */ }
	}
}

export const messageListStore = new MessageListStore();
