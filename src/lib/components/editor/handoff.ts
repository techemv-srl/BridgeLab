/**
 * When the editor hands a document's text to the rest of the app.
 *
 * The editor's model is where the text is edited; the tab keeps a copy of
 * the full text (folded runs expanded, the document's own line endings),
 * which is what is parsed, saved and kept in the session. Making that copy
 * reads the whole model: a few milliseconds for a message, but about
 * 60 ms for a text of 20 MB and 200 to 300 ms for one of 64 MB. Made at
 * every key, it was what made typing in a large text stutter.
 *
 * A small text is still handed over at every change. A large one is
 * handed over after a pause in typing, or at once when something needs it
 * (`flush`: saving, the session, a parse, the tools, sending, copying, a
 * switch to another document). Meanwhile the tab is marked as edited
 * without its text (see MessageStore.markEdited).
 */

const MiB = 1024 * 1024;

/** Texts up to this many characters are handed over at every change:
 *  reading one costs a few milliseconds. */
export const HANDOFF_EVERY_CHANGE_MAX = 1 * MiB;

/**
 * How long after the last change a text of `length` characters is handed
 * over: 0 for at once (a small text); otherwise about 60 ms per MB, ten
 * times what reading it costs, between 0.3 and 1 s, so that the hand-off
 * falls in a real pause rather than between the keys of a word.
 */
export function handoffDelay(length: number): number {
	if (length <= HANDOFF_EVERY_CHANGE_MAX) return 0;
	return Math.round(Math.min(1000, Math.max(300, length / 16384)));
}

/** Timers, replaceable in tests. */
export interface HandoffClock {
	setTimeout(fn: () => void, ms: number): unknown;
	clearTimeout(id: unknown): void;
	now(): number;
}

const realClock: HandoffClock = {
	setTimeout: (fn, ms) => setTimeout(fn, ms),
	clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
	now: () => Date.now(),
};

/**
 * The hand-off of one editor's documents. `emit(value, key, waited)` gives
 * the host what `read` returns for document `key`; `waited` is how long
 * after the last change that is (0 when at once).
 *
 * At most one document has changes waiting: the one shown, the only one
 * that can be edited. The editor flushes before it shows another, so a
 * text is never handed over as another document's.
 */
export class TextHandoff<T> {
	private pending: { key: string; read: () => T; at: number } | null = null;
	private timer: unknown = null;

	constructor(
		private readonly emit: (value: T, key: string, waited: number) => void,
		private readonly clock: HandoffClock = realClock,
	) {}

	/** The document whose changes are waiting, if any. */
	get pendingKey(): string | null {
		return this.pending?.key ?? null;
	}

	/**
	 * Document `key`, now `length` characters long, changed; `read` gives
	 * its text. Handed over at once when small ('now'), else after a pause
	 * ('later'). A change to another document than the one waiting hands
	 * that one over first.
	 */
	changed(key: string, length: number, read: () => T): 'now' | 'later' {
		if (this.pending && this.pending.key !== key) this.flush();
		const delay = handoffDelay(length);
		if (delay === 0) {
			this.cancel();
			this.emit(read(), key, 0);
			return 'now';
		}
		this.pending = { key, read, at: this.clock.now() };
		this.restartTimer(delay);
		return 'later';
	}

	/** Hand over the waiting changes now. True when there were some. */
	flush(): boolean {
		const p = this.pending;
		if (!p) return false;
		this.cancel();
		this.emit(p.read(), p.key, Math.max(0, this.clock.now() - p.at));
		return true;
	}

	/** Forget the waiting changes (the document's text was replaced as a
	 *  whole, or the document closed): there is nothing to hand over. With
	 *  `key`, only if they are that document's. */
	cancel(key?: string): void {
		if (key !== undefined && this.pending?.key !== key) return;
		this.pending = null;
		if (this.timer !== null) {
			this.clock.clearTimeout(this.timer);
			this.timer = null;
		}
	}

	private restartTimer(delay: number): void {
		if (this.timer !== null) this.clock.clearTimeout(this.timer);
		this.timer = this.clock.setTimeout(() => {
			this.timer = null;
			this.flush();
		}, delay);
	}
}
