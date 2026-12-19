import type { ListInfo, MessageFocus, ParseResult, TreeNode } from '#lib/types/hl7.ts';
import { t, subscribeLocale } from '#lib/i18n/index.ts';
import { baseName, samePath } from '#lib/paths.ts';
import { setLiveIds } from './message-gc';
import type { ConversionMeta } from '#lib/convert/flow.ts';

/** What a tab last knew of its file on disk (see file_stat). */
export interface FileStamp {
	modified_ms: number;
	size: number;
}

/**
 * Rows the tabs' `$state` keeps as they are. Deep state makes a proxy, and
 * a signal for each field, of every plain object and array read through
 * it: a class instance is left alone. The tree's roots are replaced whole
 * by each parse and never changed in place, and a message of 200,000
 * short segments has 200,000 of them: read through the tab, the tree's
 * first look at them held the window 2 to 3 seconds after every parse.
 */
class KeptRows<T> extends Array<T> {}

/** `rows` as an array the tabs' state does not proxy (see KeptRows). */
export function keptRows<T>(rows: T[]): T[] {
	if (rows instanceof KeptRows) return rows;
	Object.setPrototypeOf(rows, KeptRows.prototype);
	return rows;
}

/**
 * The parse result as a tab keeps it: without the texts it carries, and
 * with its tree's roots out of the tab's deep state (see KeptRows). The
 * tab's content is the text; a second copy of a 10 MB message (open_file's
 * full_text, a FHIR resource's truncated_text) stayed in memory for as
 * long as the tab was open.
 */
export function leanResult(result: ParseResult): ParseResult | null {
	// open_file's answer for a file that did not parse: no message.
	if (result.parse_error) return null;
	const lean = { ...result, full_text: undefined, truncated_text: '' };
	if (Array.isArray(lean.tree_roots)) lean.tree_roots = keptRows(lean.tree_roots);
	return lean;
}

/** A single open message tab. */
export interface MessageTab {
	/** Unique tab ID */
	id: string;
	/** Display label (filename or "Untitled") */
	label: string;
	/** File path if opened from file, null if pasted */
	filePath: string | null;
	/** The file with symlinks resolved (canonical_path), when known: the
	 *  same file opened under another spelling is this tab. */
	realPath?: string | null;
	/** The text: the editor's, folded runs expanded, with the document's
	 *  own line endings. For a large text the editor hands its edits over
	 *  after a pause in typing (see `textPending`): read it after
	 *  `messageStore.flushEdits()` when the latest keys matter. */
	content: string;
	/** The editor holds edits of this tab that `content` does not have yet
	 *  (a large text, handed over after a pause in typing, see
	 *  editor/handoff.ts). Cleared when they are handed over. */
	textPending?: boolean;
	/** Parse result from Rust (null if not yet parsed) */
	parseResult: ParseResult | null;
	/** Whether the content has been modified since last save/parse */
	isModified: boolean;
	/** Cursor position */
	cursorLine: number;
	cursorColumn: number;
	/** Charset of the file this tab was opened from, when it was not UTF-8 */
	charset?: string | null;
	/** The file as it was when opened or last saved: a different one on
	 *  disk means another program changed it. Undefined = not known. */
	diskStamp?: FileStamp;
	/** Restored from the session with unsaved edits: what the file looked
	 *  like when those edits were made is not known, so it may have changed
	 *  while the app was closed and the first save asks. */
	diskUnverified?: boolean;
	/** The changed file the user was already told about (null: deleted),
	 *  so the same change is not reported on every focus. */
	externalNotice?: FileStamp | null;
	/** The current text did not parse: `parseResult` (tree, status bar,
	 *  FHIRPath) still describes an earlier version. Null/undefined = the
	 *  parse result is current, as far as is known. */
	parseStale?: string | null;
	/** Restored without its text (an unedited file tab too large for the
	 *  session): `content` is an empty placeholder until the file is read,
	 *  when the tab is first shown. Saving the placeholder would empty the
	 *  file, so a save waits for the read and the editor is read-only. */
	contentPending?: boolean;
	/** Restored from the session and left without its text on purpose: the
	 *  file is now too large or not a regular file, or the user chose not
	 *  to load it. Opening the file again loads it into this tab. */
	notLoaded?: boolean;
	/** Set while `label` is a name the app gave the tab ("Untitled",
	 *  "Anonymized"): its translation key, so the name follows the language.
	 *  A tab keeps its name as text, and "Untitled" stayed in the language
	 *  it was created in. Any other name (a file, a test case, a template,
	 *  even one called "Untitled") clears it: see setLabel. */
	labelKey?: string | null;
	/** The list of the messages in the text, when it holds two or more:
	 *  from the last parse, or from opening the file even when the text did
	 *  not parse as a whole (a log that starts with a line of its own). */
	messageList?: ListInfo | null;
	/** The text changed after `messageList` was made: it describes an
	 *  earlier version until the next parse. */
	listStale?: boolean;
	/** A text read one message at a time (`messageList.mode` is `current`):
	 *  the message `parseResult` describes, and where it is in the text.
	 *  Kept apart from the result: a current message whose header cannot
	 *  be read has no parse result, and is still the current one. */
	messageFocus?: MessageFocus | null;
	/** A Bundle converted from an HL7 v2 message (Tools → Convert to FHIR
	 *  R4): where it came from and the conversion's report, for the
	 *  Conversion panel. In memory only: the session does not keep it, and
	 *  after a restart the tab is an ordinary FHIR tab. */
	conversion?: ConversionMeta | null;
}

/** Largest unedited file tab whose text the session stores itself. */
export const SESSION_INLINE_MAX = 64 * 1024;

/** Global message store using Svelte 5 runes. */
class MessageStore {
	tabs = $state<MessageTab[]>([]);
	activeTabId = $state<string | null>(null);

	private nextId = 1;

	/** Hands the editor's waiting edits over (see `flushEdits`). */
	private flusher: (() => boolean) | null = null;

	/** Set by the host of the editor: how its waiting edits are handed
	 *  over (they arrive through updateContent); true when there were. */
	setFlusher(flush: (() => boolean) | null) {
		this.flusher = flush;
	}

	/**
	 * Bring `content` up to date with the editor: the edits of a large text
	 * it has not handed over yet (it does so after a pause in typing) are
	 * handed over now. Call before reading a tab's text for anything that
	 * must see the latest keys: saving, the session, a parse, the tools,
	 * sending, copying, comparing. Costs next to nothing when no edit is
	 * waiting. Not from a $derived or a template: it writes the tab.
	 * True when edits were waiting (the tab's text just changed).
	 */
	flushEdits(): boolean {
		return this.flusher?.() ?? false;
	}

	/**
	 * Tab `tabId` was edited in the editor, whose text follows after a
	 * pause (`textPending`). `changed`: an edit that changes the text for
	 * sure (typing, a paste): the tab is modified as of now, and its list
	 * (made of the text before) out of date. An undo or a redo may only
	 * take back the folding of a field, which changes nothing: the text,
	 * once handed over, tells.
	 */
	markEdited(tabId: string, changed = true) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (!tab) return;
		if (!tab.textPending) tab.textPending = true;
		if (!changed) return;
		if (!tab.isModified) tab.isModified = true;
		if (tab.messageList && !tab.listStale) tab.listStale = true;
	}

	/** Whether tab `tabId`'s text is `value`, the latest edits included: a
	 *  parse of `value` that returns while the editor still holds edits
	 *  describes an earlier text. */
	holds(tabId: string, value: string): boolean {
		const tab = this.tabs.find((t) => t.id === tabId);
		return !!tab && !tab.textPending && tab.content === value;
	}

	/** Reads of restored tabs' files in progress, by tab id. */
	private loads = new Map<string, Promise<unknown>>();

	/** The same, for the view: tab id → reads in progress. A large restored
	 *  tab takes seconds to read and parse, and showed an empty editor
	 *  marked "Not parsed" meanwhile. */
	loading = $state<Record<string, number>>({});

	/** Note that the text of restored tab `tabId` is being read (`load`). */
	trackLoad<T>(tabId: string, load: Promise<T>): Promise<T> {
		this.loading[tabId] = (this.loading[tabId] ?? 0) + 1;
		const done = load.finally(() => {
			if (this.loads.get(tabId) === done) this.loads.delete(tabId);
			const left = (this.loading[tabId] ?? 1) - 1;
			if (left > 0) this.loading[tabId] = left;
			else delete this.loading[tabId];
		});
		this.loads.set(tabId, done);
		return done;
	}

	/** True while the restored tab's text is being read or parsed. */
	isLoading(tabId: string | null | undefined): boolean {
		return !!tabId && (this.loading[tabId] ?? 0) > 0;
	}

	/** Resolves when no read of the tab's file is in progress. */
	async whenLoaded(tabId: string): Promise<void> {
		for (let p = this.loads.get(tabId); p; p = this.loads.get(tabId)) {
			try { await p; } catch { /* the read failed: the tab stays pending */ }
		}
	}

	/** Get the active tab. */
	get activeTab(): MessageTab | undefined {
		return this.tabs.find((t) => t.id === this.activeTabId);
	}

	/** Put the names the app gave tabs ("Untitled") into the current
	 *  language; runs when the language changes. */
	relabelForLocale() {
		for (const tab of this.tabs) {
			if (!tab.labelKey) continue;
			const label = t(tab.labelKey);
			if (label !== tab.label) tab.label = label;
		}
	}

	/** Name a tab. `key` when the name is the app's own, by its translation
	 *  key ("tab.anonymized"); without it the name is the tab's for good
	 *  and does not change with the language. */
	setLabel(tabId: string, label: string, key: string | null = null) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			tab.label = label;
			tab.labelKey = key;
		}
	}

	/** Create a new empty tab. */
	newTab(): string {
		// The editor shows the new tab next: what it holds of the one shown
		// now is handed over first.
		this.flushEdits();
		const id = `tab-${this.nextId++}`;
		const tab: MessageTab = {
			id,
			label: t('tab.untitled'),
			labelKey: 'tab.untitled',
			filePath: null,
			content: '',
			parseResult: null,
			isModified: false,
			cursorLine: 1,
			cursorColumn: 1,
		};
		this.tabs.push(tab);
		this.activeTabId = id;
		return id;
	}

	/** Open a message in a new tab. A result with `parse_error` opens it
	 *  unparsed (a file that is not a message BridgeLab can read). */
	openMessage(parseResult: ParseResult, filePath: string | null, content: string, realPath: string | null = null): string {
		this.flushEdits();
		// Check if file is already open
		if (filePath) {
			const existing = this.findByPath(filePath, realPath);
			if (existing) {
				this.activeTabId = existing.id;
				return existing.id;
			}
		}

		const id = `tab-${this.nextId++}`;
		const label = filePath ? baseName(filePath) : t('tab.untitled');
		const tab: MessageTab = {
			id,
			label,
			labelKey: filePath ? null : 'tab.untitled',
			filePath,
			realPath,
			content,
			parseResult: leanResult(parseResult),
			isModified: false,
			cursorLine: 1,
			cursorColumn: 1,
			charset: parseResult.source_charset ?? null,
			messageList: parseResult.list ?? null,
			listStale: false,
			messageFocus: parseResult.focus ?? null,
		};
		this.tabs.push(tab);
		this.activeTabId = id;
		return id;
	}

	/** The tab showing this file (however its path is written, or through
	 *  whichever symlink when `realPath` is known), if any. */
	findByPath(filePath: string, realPath: string | null = null): MessageTab | undefined {
		return this.tabs.find((t) => t.filePath !== null && samePath(t.filePath, filePath))
			?? (realPath ? this.tabs.find((t) => t.realPath && samePath(t.realPath, realPath)) : undefined);
	}

	/** Update the content of a tab. The same text again (the editor echoing
	 *  Expand All, say) is not an edit. It is the tab's whole text: no edit
	 *  is waiting any more. */
	updateContent(tabId: string, content: string) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab?.textPending) tab.textPending = false;
		if (tab && tab.content !== content) {
			tab.content = content;
			tab.isModified = true;
			if (tab.messageList) tab.listStale = true;
		}
	}

	/** Replace a tab's text with its file as now on disk (unmodified). */
	reloadFromDisk(tabId: string, content: string, parseResult: ParseResult, stamp: FileStamp | undefined) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			tab.content = content;
			// The editor shows this text in place of its own, edits included.
			tab.textPending = false;
			tab.contentPending = false;
			tab.notLoaded = false;
			tab.parseResult = leanResult(parseResult);
			tab.parseStale = null;
			tab.messageList = parseResult.list ?? null;
			tab.listStale = false;
			tab.messageFocus = parseResult.focus ?? null;
			tab.isModified = false;
			tab.charset = parseResult.source_charset ?? null;
			tab.diskStamp = stamp;
			tab.diskUnverified = false;
			tab.externalNotice = undefined;
		}
	}

	/** Leave a restored tab without text (see `notLoaded`): the text the
	 *  session kept is no longer the file's, and saving it would overwrite
	 *  the file. Read-only and pending, as a tab not read yet. */
	leaveUnloaded(tabId: string) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			tab.content = '';
			tab.textPending = false;
			tab.contentPending = true;
			tab.notLoaded = true;
			tab.parseResult = null;
			tab.parseStale = null;
			tab.messageList = null;
			tab.listStale = false;
			tab.messageFocus = null;
			tab.diskStamp = undefined;
		}
	}

	/** Record what the tab's file on disk looks like now. */
	setDiskStamp(tabId: string, stamp: FileStamp | undefined) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			tab.diskStamp = stamp;
			tab.diskUnverified = false;
			tab.externalNotice = undefined;
		}
	}

	/**
	 * Update parse result for a tab.
	 * If truncatedText is provided, also replaces tab.content (use only for explicit
	 * user actions like open file / re-parse). When called from background auto-parse
	 * while the user is typing, omit truncatedText so the editor content/cursor is
	 * not disturbed.
	 */
	updateParseResult(tabId: string, parseResult: ParseResult, truncatedText?: string) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			tab.parseResult = leanResult(parseResult);
			tab.parseStale = null;
			// The parse is of the tab's text as it is now (callers check):
			// so is the list that came with it, or the lack of one, and the
			// message it describes when the text is read one at a time.
			// Unless the editor holds edits made since (a large text hands
			// them over after a pause): then the list is of the text before.
			tab.messageList = parseResult.list ?? null;
			tab.listStale = !!tab.textPending;
			tab.messageFocus = parseResult.focus ?? null;
			if (truncatedText !== undefined) {
				tab.content = truncatedText;
				tab.textPending = false;
				tab.listStale = false;
			}
		}
	}

	/** The list of the tab's current text, made without a parse (a text
	 *  the whole-text parse refuses); null when it holds fewer than two
	 *  messages. */
	setMessageList(tabId: string, list: ListInfo | null) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			tab.messageList = list;
			tab.listStale = !!tab.textPending;
			// Made without a parse: no message of it is read on its own.
			tab.messageFocus = null;
		}
	}

	/**
	 * Another message of list `listId` becomes the current one of a text
	 * read one message at a time (`result`, from list_parse_message: the
	 * caret moved to it, or it was chosen in the list). Refused (false)
	 * when the tab no longer has that list, or its text changed since the
	 * list was made (or edits of it wait in the editor): the message would
	 * be of an earlier text, and its lines would not be the editor's. The
	 * list itself stays.
	 */
	setCurrentMessage(tabId: string, listId: string, result: ParseResult): boolean {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (!tab || tab.messageList?.id !== listId || tab.messageList.mode !== 'current' || tab.listStale || tab.textPending || !result.focus) return false;
		tab.parseResult = leanResult(result);
		tab.parseStale = null;
		tab.messageFocus = result.focus;
		return true;
	}

	/** The charset of the file a tab's text came from (a message opened
	 *  from a list keeps its file's): Save As writes it back in it. */
	setCharset(tabId: string, charset: string | null | undefined) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) tab.charset = charset;
	}

	/** The tab's current text failed to parse (`reason`): what was parsed
	 *  before is kept, marked out of date. Only meaningful when there is a
	 *  parse result to keep. */
	markParseStale(tabId: string, reason: string) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab?.parseResult) tab.parseStale = reason || 'parse failed';
	}

	/** Update cursor position for a tab. */
	updateCursor(tabId: string, line: number, column: number) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			tab.cursorLine = line;
			tab.cursorColumn = column;
		}
	}

	/** The conversion tab `tabId` holds the result of (see `conversion`). */
	setConversion(tabId: string, meta: ConversionMeta | null) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) tab.conversion = meta;
	}

	/** Mark a tab as saved. `saved`: the text that was written; a tab
	 *  edited while it was written (its text is another, or edits are
	 *  waiting in the editor) stays modified. */
	markSaved(tabId: string, filePath?: string, saved?: string) {
		const tab = this.tabs.find((t) => t.id === tabId);
		if (tab) {
			if (saved === undefined || (!tab.textPending && tab.content === saved)) tab.isModified = false;
			if (filePath) {
				tab.filePath = filePath;
				tab.label = baseName(filePath) || tab.label;
				tab.labelKey = null;
			}
		}
	}

	/** Close a tab. Returns the next active tab ID or null. */
	closeTab(tabId: string): string | null {
		this.flushEdits();
		const idx = this.tabs.findIndex((t) => t.id === tabId);
		if (idx === -1) return this.activeTabId;

		this.tabs.splice(idx, 1);

		if (this.activeTabId === tabId) {
			if (this.tabs.length === 0) {
				this.activeTabId = null;
			} else {
				// Activate the tab at the same position or the last one
				const newIdx = Math.min(idx, this.tabs.length - 1);
				this.activeTabId = this.tabs[newIdx].id;
			}
		}
		return this.activeTabId;
	}

	/** Close all tabs except the specified one. */
	closeOtherTabs(tabId: string) {
		this.flushEdits();
		this.tabs = this.tabs.filter((t) => t.id === tabId);
		this.activeTabId = tabId;
	}

	/** Close all tabs. */
	closeAllTabs() {
		this.flushEdits();
		this.tabs = [];
		this.activeTabId = null;
	}

	/** Set the active tab. */
	setActiveTab(tabId: string) {
		if (tabId !== this.activeTabId) this.flushEdits();
		if (this.tabs.some((t) => t.id === tabId)) {
			this.activeTabId = tabId;
		}
	}

	/**
	 * Serialize the current session for persistence. Excludes parseResult
	 * (it is re-derived from content on restore). The texts as handed over
	 * so far: call flushEdits first for the latest keys of a large text.
	 */
	serializeSession(): Array<{
		tab_order: number;
		label: string;
		file_path: string | null;
		content: string;
		is_modified: boolean;
		is_active: boolean;
		cursor_line: number;
		cursor_column: number;
	}> {
		return this.tabs.map((t, idx) => ({
			tab_order: idx,
			// An app-given "Untitled" is stored as no name, which a restore
			// (this version's and older ones') shows as "Untitled" in the
			// language of that day. Other names are stored as they read: a
			// restored "Anonymized" keeps the language it had.
			label: t.labelKey === 'tab.untitled' ? '' : t.label,
			file_path: t.filePath,
			// A large file tab without edits is read back from its file at
			// restore (see adoptRestoredTab): storing it too rewrote megabytes
			// on every autosave and doubled the time to start.
			content: t.filePath && !t.isModified && t.content.length > SESSION_INLINE_MAX ? '' : t.content,
			is_modified: t.isModified,
			is_active: t.id === this.activeTabId,
			cursor_line: t.cursorLine,
			cursor_column: t.cursorColumn,
		}));
	}

	/**
	 * Restore tabs from a persisted session. Skips empty sessions.
	 * Returns true if at least one tab was restored.
	 */
	restoreSession(
		tabs: Array<{
			tab_order: number;
			label: string;
			file_path: string | null;
			content: string;
			is_modified: boolean;
			is_active: boolean;
			cursor_line: number;
			cursor_column: number;
		}>,
	): boolean {
		if (!tabs || tabs.length === 0) return false;
		const sorted = [...tabs].sort((a, b) => a.tab_order - b.tab_order);
		this.tabs = [];
		let activeId: string | null = null;
		for (const s of sorted) {
			const id = `tab-${this.nextId++}`;
			const tab: MessageTab = {
				id,
				// No name: an app-given "Untitled" (see serializeSession).
				// A name, even "Untitled" from an older session, is kept
				// as it is: it may be a test case or template called so.
				label: s.label || t('tab.untitled'),
				labelKey: s.label || s.file_path ? null : 'tab.untitled',
				filePath: s.file_path,
				content: s.content,
				parseResult: null,
				isModified: s.is_modified,
				cursorLine: s.cursor_line,
				cursorColumn: s.cursor_column,
				// Stored without its text (see serializeSession): the text is
				// the file's, read when the tab is first shown.
				contentPending: !!s.file_path && !s.is_modified && s.content === '',
			};
			this.tabs.push(tab);
			if (s.is_active) activeId = id;
		}
		this.activeTabId = activeId ?? this.tabs[0]?.id ?? null;
		return true;
	}

	/**
	 * Add the tabs of a recovery copy (unsaved tabs kept when the system
	 * ended the app) after the open ones, and show the first. Unlike
	 * restoreSession nothing open is replaced. Returns their ids.
	 */
	appendRecoveredTabs(
		tabs: Array<{
			tab_order: number;
			label: string;
			file_path: string | null;
			content: string;
			cursor_line: number;
			cursor_column: number;
		}>,
	): string[] {
		const sorted = [...tabs].sort((a, b) => a.tab_order - b.tab_order);
		const ids: string[] = [];
		for (const s of sorted) {
			const id = `tab-${this.nextId++}`;
			this.tabs.push({
				id,
				label: s.label || t('tab.untitled'),
				filePath: s.file_path,
				content: s.content,
				parseResult: null,
				// Unsaved by definition: that is why it was kept.
				isModified: true,
				cursorLine: s.cursor_line,
				cursorColumn: s.cursor_column,
			});
			ids.push(id);
		}
		if (ids.length > 0) this.activeTabId = ids[0];
		return ids;
	}
}

/** Singleton message store. */
export const messageStore = new MessageStore();
setLiveIds(() => messageStore.tabs.flatMap((t) => [t.parseResult?.message_id, t.messageList?.id]));
subscribeLocale(() => messageStore.relabelForLocale());
