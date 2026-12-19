import { messageStore } from './messages.svelte';

/** How soon after an edit the backend gets the latest tabs (see
 *  [`SessionStore.flushExitSnapshot`]): shorter than the autosave, since on
 *  a Windows shutdown it is all there is. */
export const EXIT_SNAPSHOT_DELAY_MS = 300;

/** Timed snapshots and saves (see `scheduleAutosave`) skip a change of the
 *  carets alone once the tabs they send hold more text than this: each
 *  sends every text again, tens of MB through the IPC, and doing it for a
 *  caret that moved stalled the window at every pause in typing. The
 *  snapshot sent when the window loses the focus or closes, or the system
 *  ends the app, has the carets. */
export const CARET_ONLY_SKIP_ABOVE = 1024 * 1024;

/** The tabs as sent, apart from their texts, with and without the carets. */
function describeTabs(tabs: ReturnType<typeof messageStore.serializeSession>) {
	const meta = tabs.map(({ content: _c, ...rest }) => rest);
	return {
		key: JSON.stringify(meta),
		place: JSON.stringify(meta.map(({ cursor_line: _l, cursor_column: _c, ...rest }) => rest)),
		contents: tabs.map((t) => t.content),
	};
}

/** Whether a timed send of `now` can wait: only carets moved since `last`,
 *  in texts too large to send again for that. */
function onlyCaretsMoved(now: ReturnType<typeof describeTabs>, last: { place: string; contents: string[] }): boolean {
	return now.place === last.place && now.contents.length === last.contents.length
		&& now.contents.every((c, i) => c === last.contents[i])
		&& now.contents.reduce((n, c) => n + c.length, 0) > CARET_ONLY_SKIP_ABOVE;
}

/** What a send says of each tab, by tab id: its description (carets
 *  included) and its text as sent; and the text every open tab held then,
 *  sent or not (a large file tab without edits is sent without it, and
 *  with restore off only the unsaved tabs are sent). */
interface SentTabs {
	sent: Map<string, { desc: string; content: string }>;
	texts: ReadonlyMap<string, string>;
}

function sentTabs({ tabs, ids, texts }: TabsToSend): SentTabs {
	const sent: SentTabs['sent'] = new Map();
	tabs.forEach(({ content, ...rest }, i) => sent.set(ids[i], { desc: JSON.stringify(rest), content }));
	return { sent, texts };
}

/**
 * Whether a timed send of `now` can wait for the editor: every tab it
 * describes otherwise than `last` did (or that one of the two lacks)
 * holds keys the editor has not handed over yet, and holds the very text
 * it held at `last`. Such a send adds no text: only the modified mark of
 * the first key, with the text from before the keys (tens of MB through
 * the IPC for a large text, which held the window up to half a second,
 * and again for the autosave, before the hand-off), or carets. The
 * hand-off, after the pause, changes the tab again and brings a send with
 * the keys. A text handed over since `last` is sent even while more keys
 * wait: typing again before the send that follows a hand-off would
 * otherwise keep every later hand-off out of the session too. A change to
 * any other tab is sent as before.
 */
function waitsForEditor(now: SentTabs, last: SentTabs | null, pending: ReadonlySet<string>): boolean {
	if (!last || pending.size === 0) return false;
	let waiting = false;
	for (const id of new Set([...now.sent.keys(), ...last.sent.keys()])) {
		const a = now.sent.get(id);
		const b = last.sent.get(id);
		if (a && b && a.desc === b.desc && a.content === b.content) continue;
		if (!pending.has(id)) return false;
		// The same string while nothing was handed over: no cost to compare.
		const text = now.texts.get(id);
		if (text === undefined || text !== last.texts.get(id)) return false;
		waiting = true;
	}
	return waiting;
}

/**
 * Notepad++-style session persistence: restore the open tab set on startup,
 * autosave it (debounced) whenever tabs change. The dependency-tracking
 * $effects stay in AppShell — this store owns the state and the I/O.
 */
class SessionStore {
	/** Mirrors the `restore_session` preference; Settings updates it live. */
	restoreEnabled = $state(true);
	/**
	 * Welcome screen must not render (and accept input) until the async
	 * startup — including session restore — has finished, or a tab created
	 * meanwhile would be clobbered by restoreSession().
	 */
	startupComplete = $state(false);

	private saveTimer: ReturnType<typeof setTimeout> | null = null;

	/**
	 * Turn tab restore on or off. Off also deletes the saved tabs: they can
	 * hold patient data, and with restore off nothing would ever read (or
	 * overwrite) them again.
	 */
	async setRestoreEnabled(enabled: boolean): Promise<void> {
		this.restoreEnabled = enabled;
		// A snapshot still waiting for its delay was made for the other
		// setting: it must not land after the one sent below (on, it would
		// put back as a recovery copy tabs the session already holds).
		this.cancelExitSnapshot();
		if (enabled) {
			// The backend now holds the whole session instead of the
			// unsaved tabs.
			await this.flushExitSnapshot();
			return;
		}
		if (this.saveTimer) {
			clearTimeout(this.saveTimer);
			this.saveTimer = null;
		}
		try {
			const { clearSession } = await import('#lib/ipc/database.ts');
			await clearSession();
		} catch { /* web mode or backend unavailable */ }
		await this.flushExitSnapshot();
	}

	/**
	 * Restore the persisted tab set. Skips if disabled or if the user already
	 * created a tab while startup I/O was in flight — restoreSession()
	 * replaces the whole tabs array and would discard their work.
	 * Returns true if at least one tab was restored.
	 */
	async restoreFromDisk(onTabRestored: (tabId: string, content: string) => void): Promise<boolean> {
		if (!this.restoreEnabled || messageStore.tabs.length !== 0) return false;
		const { loadSession } = await import('#lib/ipc/database.ts');
		const sessionTabs = await loadSession();
		if (sessionTabs && sessionTabs.length > 0 && messageStore.tabs.length === 0) {
			const restored = messageStore.restoreSession(sessionTabs);
			// Re-parse any HL7/FHIR content so tree + inspector populate
			// Each result goes to its own tab: parsing "the active tab" gave
			// the active tab whichever parse finished last.
			for (const tab of messageStore.tabs) {
				onTabRestored(tab.id, tab.content);
			}
			return restored;
		}
		return false;
	}

	/**
	 * Debounced autosave of the current tab set, and, sooner, the snapshot
	 * the backend keeps for the system ending the app (see
	 * [`flushExitSnapshot`]). Not before startup has finished: an early save
	 * of the still-empty tab set used to wipe the saved session before it
	 * was restored. With restore off nothing is written to disk.
	 */
	scheduleAutosave(delayMs = 800): void {
		if (!this.startupComplete) return;
		this.scheduleExitSnapshot();
		if (!this.restoreEnabled) return;
		if (this.saveTimer) clearTimeout(this.saveTimer);
		this.saveTimer = setTimeout(() => {
			this.saveTimer = null;
			void this.saveNow(true);
		}, delayMs);
	}

	private snapshotTimer: ReturnType<typeof setTimeout> | null = null;
	/** What was sent last, so an unchanged tab set is not sent again. */
	private lastSnapshotKey = '';
	private lastSnapshotPlace = '';
	private lastSnapshotContents: string[] = [];
	/** The tabs of the last snapshot sent, and whether it was the session. */
	private lastSnapshotTabs: { session: boolean; tabs: SentTabs } | null = null;
	/** Set once the window closes the normal way: nothing to keep. */
	private closingNormally = false;

	private scheduleExitSnapshot(): void {
		this.cancelExitSnapshot();
		this.snapshotTimer = setTimeout(() => {
			this.snapshotTimer = null;
			// The texts as the editor has handed them over. The keys of a
			// large text it still holds come after a pause in typing, and
			// bring another snapshot: asking for them here would stall the
			// typing a third of a second on a text of 64 MB.
			if (this.startupComplete) void this.sendCurrentSnapshot(true);
		}, EXIT_SNAPSHOT_DELAY_MS);
	}

	private cancelExitSnapshot(): void {
		if (this.snapshotTimer) {
			clearTimeout(this.snapshotTimer);
			this.snapshotTimer = null;
		}
	}

	/**
	 * Hand the backend the latest tabs now, made for the setting as it is
	 * now: with restore on the whole session, with it off only the unsaved
	 * tabs. Held in memory, never on disk while the app runs. When the
	 * operating system ends the app without the window's close request (log
	 * out, shut down, the standard macOS Quit, Windows' end of session)
	 * nothing can ask the window any more, and on Windows and macOS not even
	 * for its latest text: the backend then writes this, once, as the
	 * session or as a recovery copy offered at the next start. Sent
	 * [`EXIT_SNAPSHOT_DELAY_MS`] after an edit, and at once when the window
	 * loses focus or is hidden (a shutdown from the Start menu or the Dock
	 * does that first).
	 */
	flushExitSnapshot(): Promise<boolean> {
		this.cancelExitSnapshot();
		if (!this.startupComplete) return Promise.resolve(false);
		// The window lost the focus or is hidden, which a shutdown does
		// first: the latest keys of a large text too.
		messageStore.flushEdits();
		return this.sendCurrentSnapshot();
	}

	/** `timed`: the snapshot sent after a pause (see CARET_ONLY_SKIP_ABOVE). */
	private sendCurrentSnapshot(timed = false): Promise<boolean> {
		const session = this.restoreEnabled;
		return this.sendExitSnapshot(tabsToSend(session), session, false, timed);
	}

	/** Resolves true once the backend holds these tabs. */
	private sendExitSnapshot(send: TabsToSend, session: boolean, closing = false, timed = false): Promise<boolean> {
		if (this.closingNormally && !closing) return Promise.resolve(false);
		// One after the other, so an older snapshot still on its way can
		// never land after a newer one, nor after the empty one sent when
		// the window closes.
		const sent = this.snapshotQueue.then(() => this.writeExitSnapshot(send, session, timed));
		this.snapshotQueue = sent;
		return sent;
	}

	private snapshotQueue: Promise<boolean> = Promise.resolve(true);

	private async writeExitSnapshot(send: TabsToSend, session: boolean, timed = false): Promise<boolean> {
		const { tabs, pending } = send;
		const now = describeTabs(tabs);
		const key = `${session}${now.key}`;
		const place = `${session}${now.place}`;
		const contents = now.contents;
		if (key === this.lastSnapshotKey && contents.length === this.lastSnapshotContents.length
			&& contents.every((c, i) => c === this.lastSnapshotContents[i])) {
			return true;
		}
		if (timed && onlyCaretsMoved({ ...now, place }, { place: this.lastSnapshotPlace, contents: this.lastSnapshotContents })) return true;
		const byTab = sentTabs(send);
		const last = this.lastSnapshotTabs?.session === session ? this.lastSnapshotTabs.tabs : null;
		if (timed && waitsForEditor(byTab, last, pending)) return true;
		try {
			const { setExitSnapshot } = await import('#lib/ipc/database.ts');
			await setExitSnapshot(tabs, session);
			this.lastSnapshotKey = key;
			this.lastSnapshotPlace = place;
			this.lastSnapshotContents = contents;
			this.lastSnapshotTabs = { session, tabs: byTab };
			return true;
		} catch {
			// web mode or backend unavailable
			return false;
		}
	}

	/**
	 * The window is closing the normal way, having asked about the unsaved
	 * tabs itself (or saved the session): the backend must keep nothing.
	 */
	async closeNormally(): Promise<void> {
		this.cancelExitSnapshot();
		this.closingNormally = true;
		await this.sendExitSnapshot({ tabs: [], ids: [], texts: new Map(), pending: new Set() }, false, true);
	}

	/** The recovery copy a run the system ended left, or none. */
	async loadRecovery(): Promise<SnapshotTab[]> {
		try {
			const { loadRecoveryTabs } = await import('#lib/ipc/database.ts');
			return (await loadRecoveryTabs()) ?? [];
		} catch {
			return [];
		}
	}

	/** Delete the recovery copy. */
	async deleteRecovery(): Promise<void> {
		try {
			const { clearRecoveryTabs } = await import('#lib/ipc/database.ts');
			await clearRecoveryTabs();
		} catch { /* web mode or backend unavailable */ }
	}

	/**
	 * After the user answered the recovery offer: delete the copy, but when
	 * its tabs were restored (already added to the open tabs), only once
	 * they are kept elsewhere. This runs during startup, before the
	 * snapshot and the autosave start: deleting the copy first left the
	 * restored tabs nowhere but in the window, lost if the app ended before
	 * the first snapshot. So here, startup or not: with restore on the
	 * session is written with them, with it off the backend takes the exit
	 * snapshot holding them. If that fails the copy stays, and is offered
	 * again at the next start.
	 */
	async finishRecovery(restored: boolean): Promise<void> {
		if (restored && !(await this.keepOpenTabs())) return;
		await this.deleteRecovery();
	}

	private async keepOpenTabs(): Promise<boolean> {
		const snapshot = await this.sendCurrentSnapshot();
		return this.restoreEnabled ? this.saveNow() : snapshot;
	}

	/** Saves still being written, and whether the last one failed. */
	private savesInFlight = 0;
	private lastSaveFailed = false;

	/** The latest edits may not be in the saved session yet: a save is
	 *  waiting for its debounce, is still being written, or the last one
	 *  failed. A reload then would lose them. */
	get autosavePending(): boolean {
		return this.saveTimer !== null || this.savesInFlight > 0 || this.lastSaveFailed;
	}

	/** Save the tab set now (window closing, or the system ending the
	 *  app): the debounce would lose the last edits. The backend's exit
	 *  snapshot is brought up to date too. Resolves false when the session
	 *  write failed, so the caller can keep the window open. */
	async flush(): Promise<boolean> {
		// The latest keys of a large text, which the editor hands over
		// after a pause in typing.
		messageStore.flushEdits();
		if (this.saveTimer) {
			clearTimeout(this.saveTimer);
			this.saveTimer = null;
		}
		if (!this.startupComplete) return true;
		await this.flushExitSnapshot();
		if (!this.restoreEnabled) return true;
		return this.saveNow();
	}

	/**
	 * Whether the tabs left open come back at the next launch once the
	 * window closes: restore is on and the session goes to the database
	 * file. With the database in memory (its file could not be opened, or
	 * this is a second window) the session is written where it does not
	 * outlive the app, and closing must ask about unsaved tabs as with
	 * restore off. When that cannot be told, it asks too.
	 */
	async tabsKeptOnClose(): Promise<boolean> {
		if (!this.restoreEnabled) return false;
		try {
			const { databaseInMemory } = await import('#lib/ipc/database.ts');
			return !(await databaseInMemory());
		} catch {
			return false;
		}
	}

	/** What was saved last: autosave fires on every edit, tab switch and
	 *  cursor move, and an unchanged tab set is not written again. */
	private lastMeta = '';
	private lastPlace = '';
	private lastContents: string[] = [];
	private lastSessionTabs: SentTabs | null = null;

	/** `timed`: the autosave after a pause (see CARET_ONLY_SKIP_ABOVE). */
	private async saveNow(timed = false): Promise<boolean> {
		this.savesInFlight++;
		try {
			const ok = await this.writeSession(timed);
			this.lastSaveFailed = !ok;
			return ok;
		} finally {
			this.savesInFlight--;
		}
	}

	private async writeSession(timed = false): Promise<boolean> {
		try {
			const { saveSession } = await import('#lib/ipc/database.ts');
			// Turned off meanwhile: the saved tabs were just deleted.
			if (!this.restoreEnabled) return true;
			const send = tabsToSend(true);
			const { tabs, pending } = send;
			const now = describeTabs(tabs);
			const contents = now.contents;
			if (now.key === this.lastMeta && contents.length === this.lastContents.length && contents.every((c, i) => c === this.lastContents[i])) {
				return true;
			}
			if (timed && onlyCaretsMoved(now, { place: this.lastPlace, contents: this.lastContents })) return true;
			const byTab = sentTabs(send);
			if (timed && waitsForEditor(byTab, this.lastSessionTabs, pending)) return true;
			await saveSession(tabs);
			this.lastMeta = now.key;
			this.lastPlace = now.place;
			this.lastContents = contents;
			this.lastSessionTabs = byTab;
			return true;
		} catch {
			// web mode or backend unavailable
			return false;
		}
	}
}

type SnapshotTab = ReturnType<typeof messageStore.serializeSession>[number];

/** The tabs a send carries, each with its id; the text of every open
 *  tab, by id; and the ids of the tabs whose latest keys the editor still
 *  holds (see `waitsForEditor`). */
interface TabsToSend {
	tabs: SnapshotTab[];
	ids: string[];
	texts: ReadonlyMap<string, string>;
	pending: ReadonlySet<string>;
}

/** With `session` the whole session, else the tabs whose changes are not
 *  saved to a file, as the session stores tabs: a modified file tab, or
 *  an untitled one with text. */
function tabsToSend(session: boolean): TabsToSend {
	const all = messageStore.serializeSession();
	// serializeSession lists the tabs in their order.
	const ids = messageStore.tabs.map((t) => t.id);
	const texts = new Map(messageStore.tabs.map((t) => [t.id, t.content]));
	const pending = new Set(messageStore.tabs.filter((t) => t.textPending).map((t) => t.id));
	if (session) return { tabs: all, ids, texts, pending };
	const keep = all.map((t) => t.is_modified && (t.file_path !== null || t.content.trim() !== ''));
	return { tabs: all.filter((_, i) => keep[i]), ids: ids.filter((_, i) => keep[i]), texts, pending };
}

export const sessionStore = new SessionStore();
