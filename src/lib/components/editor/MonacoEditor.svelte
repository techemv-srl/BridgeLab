<script lang="ts">
	import { untrack, onDestroy } from 'svelte';
	import { registerHL7Language } from './HL7MonarchLanguage';
	import { registerHL7AutoComplete } from './HL7AutoComplete';
	import { t, subscribeLocale } from '#lib/i18n/index.ts';
	import { collapseText, expandText, tokensIn, describe, fullToDisplayCol, displayToFullCol, tokenForRunOf, retainIds, tokensMatching, searchMatcher, tokenNearCaret, type FoldMode } from './fold';
	import { defaultEol, firstEol, joinLines, LineEndings, mixedEols, touchedLines, withEol, type Eol } from './eol';
	// Monaco web workers, bundled by Vite. The JSON language service needs
	// its own worker: handing it the generic editor worker makes that worker
	// try to AMD-load the JSON module ("undefined is not an object
	// (evaluating 'require.toUrl')") and FHIR JSON tabs lose validation.
	import EditorWorker from 'monaco-editor/esm/vs/editor/editor.worker?worker';
	import JsonWorker from 'monaco-editor/esm/vs/language/json/json.worker?worker';

	type MonacoModule = typeof import('monaco-editor');
	type IStandaloneCodeEditor = import('monaco-editor').editor.IStandaloneCodeEditor;
	type IDisposable = import('monaco-editor').IDisposable;

	/** User-tunable editor options, loaded from preferences by the host.
	 *  Every field optional — absent fields keep the built-in default. */
	import { routeEditorLinks, type EditorOptions } from './monaco-options';
	import { openExternal } from '#lib/page-guard.ts';
	import { isMacPlatform, displayKeys } from '#lib/stores/shortcuts.svelte.ts';
	import { dialogStore } from '#lib/stores/dialog.svelte.ts';
	import { ASK_ABOVE_BYTES, mayExceed, mayLoadPastedText, pasteCopies, utf8Length } from '#lib/large-content.ts';
	import { TextHandoff, handoffDelay } from './handoff';
	import { editorOptions, isLargeText } from './monaco-options';

	interface Props {
		content?: string;
		language?: string;
		theme?: string;
		readonly?: boolean;
		/** Preference-driven options; changes apply live via updateOptions. */
		options?: EditorOptions;
		/** The FULL text of document `docKey` (folded runs expanded). A small
		 *  text comes at every change; a large one after a pause in typing,
		 *  `waited` ms after its last change, or when `flushContent` is
		 *  called (see handoff.ts). */
		onContentChange?: (value: string, docKey: string, waited: number) => void;
		/** Document `docKey`, a large text, was edited; its text follows with
		 *  onContentChange. `changed`: the edit changes the text for sure
		 *  (an undo or redo may only take back a fold). */
		onEdit?: (docKey: string, changed: boolean) => void;
		onCursorChange?: (line: number, column: number) => void;
		/** Show Segment in Tree: the caret's line and full-text column. */
		onNavigateToSegment?: (lineNumber: number, column: number) => void;
		/** Runs longer than this many characters are shown folded (0 = never). */
		foldThreshold?: number;
		/** How many folded runs the editor currently shows. */
		onFoldCountChange?: (count: number) => void;
		onCopyFullMessage?: () => void;
		onCopyTruncatedMessage?: () => void;
		/** External navigation request (e.g., from tree). Stamp forces re-trigger on identical targets.
		 *  `focus: false` leaves the keyboard where it is (a list the user
		 *  moves through with the arrow keys). */
		navigation?: { line: number; column: number; selectionLength: number; stamp: number; focus?: boolean } | null;
		/** Identifies the document (the tab): a new one gets its own caret back. */
		docKey?: string;
		/** Where the caret goes when a document is shown (full-text column). */
		cursorLine?: number;
		cursorColumn?: number;
		/** The documents still open (tab ids): the editor keeps a model for
		 *  each, with its own undo history, and drops the model of one that
		 *  is no longer listed. */
		openDocs?: string[];
		/** Lines (from 1, both included) of the message the tree and the
		 *  panels describe, in a text read one message at a time: marked in
		 *  the margin. Null for none. */
		messageRange?: { start: number; end: number } | null;
	}

	let {
		content = '',
		language = 'hl7v2',
		theme = 'bridgelab-dark',
		readonly = false,
		options = {},
		onContentChange,
		onEdit,
		onCursorChange,
		onNavigateToSegment,
		foldThreshold = 100,
		onFoldCountChange,
		onCopyFullMessage,
		onCopyTruncatedMessage,
		navigation = null,
		docKey = '',
		cursorLine = 1,
		cursorColumn = 1,
		openDocs,
		messageRange = null,
	}: Props = $props();

	let containerEl = $state<HTMLDivElement | undefined>(undefined);
	let editor = $state<IStandaloneCodeEditor | undefined>(undefined);
	let monacoMod = $state<MonacoModule | undefined>(undefined);
	let initError = $state('');
	let isUpdatingFromProp = false;
	let initializing = false;
	let actionDisposables: IDisposable[] = [];

	// ---- Folded long runs ---------------------------------------------------
	// The model holds a *display* text where long runs are fold tokens (see
	// fold.ts); everything the editor reports outward is the full text.

	const foldMode = $derived<FoldMode>(language === 'json' ? 'json' : language === 'xml' ? 'xml' : language === 'hl7v2' ? 'hl7v2' : 'none');

	// Monaco knows only LF and CRLF line ends: a bare CR (the HL7 segment
	// terminator) comes back as CRLF. Remember what the document used and
	// give the text back that way, so saving never rewrites terminators
	// (see eol.ts). `docEol` is null for a document that had no line break
	// when it was loaded: its new lines then end as its text calls for (CR
	// for HL7 v2), never as the tab shown before or the OS default would.
	// `docEnds` holds every line's own ending when the document mixes them,
	// for each version of the model so that undo and redo restore them.
	let docEol: Eol | null = null;
	let docEnds: LineEndings | null = null;

	/** Take `val` as the document's text: its line endings, and the display
	 *  text (long runs folded) to show for it. The caller puts the display
	 *  in the model, then records its version (see setDisplay). */
	function loadText(val: string, mode: FoldMode, threshold: number): string {
		const display = collapseText(val, mode, threshold);
		docEol = firstEol(val);
		// From the display: a folded run is one line there, whatever it holds.
		const ends = mixedEols(display);
		docEnds = ends ? new LineEndings(ends) : null;
		return display;
	}

	function outward(modelText: string): string {
		if (docEnds) {
			const joined = joinLines(modelText, docEnds.ends);
			if (joined !== null) return expandText(joined);
		}
		const eol = docEol ?? defaultEol(modelText);
		return expandText(withEol(modelText, eol, editor?.getModel()?.getEOL() ?? '\n'));
	}

	function fullText(): string {
		return outward(editor?.getValue() ?? '');
	}

	// ---- Handing the text to the host ----------------------------------------
	// A large text is handed over after a pause in typing, or when the host
	// asks (flushContent): see handoff.ts.
	const handoff = new TextHandoff<{ text: string; version: number }>((value, key, waited) => {
		const doc = docs.get(key);
		if (doc) doc.known = value;
		onContentChange?.(value.text, key, waited);
	});

	/** The document shown is a large text: the editor runs lighter (see
	 *  editorOptions in monaco-options.ts). */
	let largeText = $state(false);
	function isLarge(model: import('monaco-editor').editor.ITextModel): boolean {
		return isLargeText(model.getValueLength());
	}

	// ---- One model per document ---------------------------------------------
	// Each tab keeps its own Monaco model: switching tabs swaps models instead
	// of replacing the text, so every document keeps its undo/redo history,
	// caret, scroll and highlighting, and a switch costs no re-tokenising.
	interface DocState {
		model: import('monaco-editor').editor.ITextModel;
		view: import('monaco-editor').editor.ICodeEditorViewState | null;
		eol: Eol | null;
		ends: LineEndings | null;
		/** Fold tokens this document has shown: its undo history may bring
		 *  any of them back, so their payloads live as long as the document. */
		used: Set<string>;
		/** The current message's mark in this document's model (decoration
		 *  ids are the model's own), the lines it was set for, and the
		 *  `wholeTextVersion` it was set at. */
		messageMark?: { ids: string[]; start: number; end: number; version: number };
		/** The fold chips' decorations in this model (their ids). Kept with
		 *  the model and moved by it as the text around them changes: a
		 *  document shown again, or edited away from its chips, needs no
		 *  scan of its whole text. */
		folds: Set<string>;
		/** The full text the model held at its version `version`: loaded
		 *  into it, or handed to the host. The host's text coming back as
		 *  this one, the model unchanged since, needs no comparison: on a
		 *  text of tens of MB, expanding the model again to compare took a
		 *  third of a second (at every key, before; at every tab switch). */
		known?: { text: string; version: number };
	}
	const docs = new Map<string, DocState>();

	function currentDoc(): DocState | undefined {
		return appliedDocKey !== undefined ? docs.get(appliedDocKey) : undefined;
	}

	function noteTokens(ids: Iterable<string>) {
		const doc = currentDoc();
		if (doc) for (const id of ids) doc.used.add(id);
	}

	/** Show document `key`: its own model, or a new one holding `val`. */
	function showDoc(key: string, val: string, mode: FoldMode, threshold: number, line: number, col: number) {
		if (!editor || !monacoMod) return;
		// Edits of the document shown that are still waiting are handed
		// over now, as that document's: the model is about to change.
		handoff.flush();
		const prev = currentDoc();
		if (prev) {
			prev.view = editor.saveViewState();
			prev.eol = docEol;
			prev.ends = docEnds;
		}
		let doc = docs.get(key);
		const fresh = !doc;
		if (!doc) {
			doc = { model: monacoMod.editor.createModel('', language), view: null, eol: firstEol(val), ends: null, used: new Set(), folds: new Set() };
			docs.set(key, doc);
		}
		appliedDocKey = key;
		isUpdatingFromProp = true;
		try {
			editor.setModel(doc.model);
		} finally {
			isUpdatingFromProp = false;
		}
		docEol = doc.eol;
		docEnds = doc.ends;
		const refold = appliedThreshold !== undefined && (threshold !== appliedThreshold || mode !== appliedMode);
		if (fresh || refold || (!holdsText(val) && fullText() !== val)) {
			setDisplay(loadText(val, mode, threshold), val);
			placeCaret(line, col);
		} else {
			if (doc.view) editor.restoreViewState(doc.view);
			else placeCaret(line, col);
			// Its chips are still marked in its model.
			onFoldCountChange?.(doc.folds.size);
		}
		largeText = isLarge(doc.model);
	}

	/** Drop the models of documents no longer open, and the fold payloads
	 *  only they used. */
	function pruneDocs(open: string[]) {
		const keep = new Set(open);
		let dropped = false;
		for (const [key, doc] of docs) {
			if (keep.has(key) || key === appliedDocKey) continue;
			doc.model.dispose();
			docs.delete(key);
			dropped = true;
		}
		if (dropped) {
			const live = new Set<string>();
			for (const doc of docs.values()) for (const id of doc.used) live.add(id);
			retainIds(live);
		}
	}

	$effect(() => {
		const open = openDocs;
		if (open && editor) untrack(() => pruneDocs(open));
	});

	/** Removes the window's listener for large pastes into this editor. */
	let removeLargePaste: (() => void) | null = null;

	onDestroy(() => {
		// The host gets the last keys of a large text before the editor goes.
		handoff.flush();
		removeLargePaste?.();
		for (const doc of docs.values()) doc.model.dispose();
		docs.clear();
	});

	/** Bumped when the whole text of the model is replaced at once, which
	 *  collapses the decorations on it: the current message's mark is set
	 *  again. */
	let wholeTextVersion = $state(0);

	/** Replace the model text without it counting as a user edit. Resets the
	 *  document's undo history (a new or reloaded document). `full`: the
	 *  full text `display` shows. */
	function setDisplay(display: string, full: string) {
		if (!editor) return;
		// The text is replaced as a whole: edits waiting to be handed over
		// are gone with the model's old text.
		if (appliedDocKey !== undefined) handoff.cancel(appliedDocKey);
		wholeTextVersion++;
		isUpdatingFromProp = true;
		try {
			editor.setValue(display);
		} finally {
			isUpdatingFromProp = false;
		}
		// The version the loaded line endings belong to: undoing back to it
		// brings them back.
		const version = editor.getModel()?.getAlternativeVersionId();
		if (version !== undefined) docEnds?.at(version);
		const doc = currentDoc();
		if (doc && version !== undefined) doc.known = { text: full, version };
		refreshFolds();
		const model = editor.getModel();
		if (model) largeText = isLarge(model);
	}

	/** Put the caret at a full-text position, clamped to the document. */
	function placeCaret(line: number, column: number) {
		const model = editor?.getModel();
		if (!editor || !model) return;
		const ln = Math.min(Math.max(1, line), model.getLineCount());
		const col = fullToDisplayCol(model.getLineContent(ln), Math.max(1, column));
		editor.setPosition({ lineNumber: ln, column: col });
		editor.revealPositionInCenterIfOutsideViewport({ lineNumber: ln, column: col });
	}

	/** Replace the whole text as one undoable edit (expand/collapse all). */
	function replaceAllUndoable(display: string) {
		const model = editor?.getModel();
		if (!editor || !model || model.getValue() === display) return;
		const pos = editor.getPosition();
		const fullCol = pos ? displayToFullCol(model.getLineContent(pos.lineNumber), pos.column) : 1;
		wholeTextVersion++;
		foldOnly(() => {
			model.pushEditOperations(editor!.getSelections() ?? [], [{ range: model.getFullModelRange(), text: display }], () => null);
			model.pushStackElement();
		});
		if (pos) {
			const line = Math.min(pos.lineNumber, model.getLineCount());
			editor.setPosition({ lineNumber: line, column: fullToDisplayCol(model.getLineContent(line), fullCol) });
		}
	}

	/** A fold chip's decoration: the token at model offsets `index` to
	 *  `index + length`, standing for `payload`. */
	function foldDecoration(model: import('monaco-editor').editor.ITextModel, index: number, length: number, payload: string): import('monaco-editor').editor.IModelDeltaDecoration {
		const start = model.getPositionAt(index);
		const end = model.getPositionAt(index + length);
		const preview = payload.slice(0, 120).replace(/`/g, "'");
		return {
			range: new monacoMod!.Range(start.lineNumber, start.column, end.lineNumber, end.column),
			options: {
				inlineClassName: 'bl-fold',
				hoverMessage: { value: `**${describe(payload)}** — ${t('fold.hint', { alt: displayKeys('Alt') })}

\`${preview}${payload.length > 120 ? '…' : ''}\`` },
				stickiness: monacoMod!.editor.TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges,
			},
		};
	}

	/** Mark every chip of the document shown (a document loaded, or its
	 *  text replaced as a whole). */
	function refreshFolds() {
		const model = editor?.getModel();
		const doc = currentDoc();
		if (!editor || !model || !monacoMod || !doc) return;
		const found = tokensIn(model.getValue());
		noteTokens(found.map((f) => f.id));
		const ids = model.deltaDecorations([...doc.folds], found.map((f) => foldDecoration(model, f.index, f.length, f.payload)));
		doc.folds = new Set(ids);
		onFoldCountChange?.(ids.length);
	}

	/** Lines `from`..`to` (from 1) changed: mark again the chips on them,
	 *  and only them. An edit costs what it touched, not the size of the
	 *  document: reading the whole text after each key took a third of a
	 *  second on a text of 64 MB. Typing away from any chip finds none
	 *  there and does nothing more. */
	function refreshFoldLines(from: number, to: number) {
		const model = editor?.getModel();
		const doc = currentDoc();
		if (!editor || !model || !monacoMod || !doc) return;
		const last = Math.min(Math.max(1, to), model.getLineCount());
		const first = Math.min(Math.max(1, from), last);
		const range = new monacoMod.Range(first, 1, last, model.getLineMaxColumn(last));
		// A chip deleted whole leaves an empty decoration where it was,
		// which is on these lines too.
		const old = doc.folds.size ? model.getDecorationsInRange(range).filter((d) => doc.folds.has(d.id)).map((d) => d.id) : [];
		const text = model.getValueInRange(range);
		if (old.length === 0 && !text.includes('⟨')) return;
		const base = model.getOffsetAt({ lineNumber: first, column: 1 });
		const found = tokensIn(text);
		noteTokens(found.map((f) => f.id));
		const ids = model.deltaDecorations(old, found.map((f) => foldDecoration(model, base + f.index, f.length, f.payload)));
		for (const id of old) doc.folds.delete(id);
		for (const id of ids) doc.folds.add(id);
		if (ids.length !== old.length) onFoldCountChange?.(doc.folds.size);
	}

	/** The chips on line `line` of the model shown, as model offsets, from
	 *  their decorations: no text is read. */
	function chipsOnLine(model: import('monaco-editor').editor.ITextModel, line: number): Array<{ index: number; length: number }> {
		const doc = currentDoc();
		if (!doc?.folds.size || !monacoMod) return [];
		const out: Array<{ index: number; length: number }> = [];
		const range = new monacoMod.Range(line, 1, line, model.getLineMaxColumn(line));
		for (const d of model.getDecorationsInRange(range)) {
			if (!doc.folds.has(d.id) || d.range.isEmpty()) continue;
			const index = model.getOffsetAt(d.range.getStartPosition());
			out.push({ index, length: model.getOffsetAt(d.range.getEndPosition()) - index });
		}
		return out;
	}

	/** The tokens on line `line`, with what they stand for, at model
	 *  offsets: read from that line alone. */
	function tokensOnLine(model: import('monaco-editor').editor.ITextModel, line: number) {
		const base = model.getOffsetAt({ lineNumber: line, column: 1 });
		return tokensIn(model.getLineContent(line)).map((f) => ({ ...f, index: base + f.index }));
	}

	/** Set while an edit only folds or expands runs: the full text stays
	 *  the same, so it is no edit of the document (see the change
	 *  listener). */
	let foldingOnly = false;
	function foldOnly(edit: () => void) {
		foldingOnly = true;
		try {
			edit();
		} finally {
			foldingOnly = false;
		}
	}

	function expandToken(tok: { index: number; length: number; payload: string }) {
		const model = editor?.getModel();
		if (!editor || !model || !monacoMod) return;
		const s = model.getPositionAt(tok.index);
		const e = model.getPositionAt(tok.index + tok.length);
		const range = new monacoMod.Range(s.lineNumber, s.column, e.lineNumber, e.column);
		foldOnly(() => {
			model.pushEditOperations(editor!.getSelections() ?? [], [{ range, text: tok.payload }], () => null);
			model.pushStackElement();
		});
		editor.setPosition(s);
	}

	/** Expand every folded run (one undo step). */
	export function expandAllFolds() {
		const model = editor?.getModel();
		if (model) replaceAllUndoable(expandText(model.getValue()));
	}

	/** Fold every run longer than the threshold (one undo step). */
	export function collapseAllFolds() {
		const model = editor?.getModel();
		if (model) replaceAllUndoable(collapseText(expandText(model.getValue()), foldMode, foldThreshold));
	}

	/** Where the primary caret last rested, to tell which way it moved. */
	let lastCaret = 0;

	/**
	 * A folded run behaves as one unit for every cursor, not only the
	 * primary one: a caret never rests inside a token (it jumps over it in
	 * the direction it was moving; an added cursor goes past it) and a
	 * selection never cuts one (it grows to the whole token). A cursor left
	 * inside a token let typing turn `#2` into `#12`, which then expanded
	 * to another field's content or to nothing on save.
	 */
	function guardSelections() {
		const model = editor?.getModel();
		const sels = editor?.getSelections();
		if (!editor || !model || !sels?.length || !monacoMod) return;
		const folded = (currentDoc()?.folds.size ?? 0) > 0;
		// The chips on a cursor's line, from their decorations: a key in a
		// text of tens of MB used to read the whole text here, twice.
		const inside = (line: number, off: number) => folded
			? chipsOnLine(model, line).find((f) => off > f.index && off < f.index + f.length)
			: undefined;
		let changed = false;
		const out = sels.map((sel, i) => {
			if (sel.isEmpty()) {
				const off = model.getOffsetAt(sel.getPosition());
				const tok = inside(sel.positionLineNumber, off);
				if (!tok) {
					if (i === 0) lastCaret = off;
					return sel;
				}
				const target = i > 0 || off >= lastCaret ? tok.index + tok.length : tok.index;
				if (i === 0) lastCaret = target;
				changed = true;
				const p = model.getPositionAt(target);
				return new monacoMod!.Selection(p.lineNumber, p.column, p.lineNumber, p.column);
			}
			if (!folded) return sel;
			let a = model.getOffsetAt(sel.getStartPosition());
			let b = model.getOffsetAt(sel.getEndPosition());
			const ta = inside(sel.startLineNumber, a);
			const tb = inside(sel.endLineNumber, b);
			if (ta) a = ta.index;
			if (tb) b = tb.index + tb.length;
			if (!ta && !tb) return sel;
			changed = true;
			const s = model.getPositionAt(a);
			const e = model.getPositionAt(b);
			// Keep the selection's direction (Shift+arrows extend from its anchor).
			return sel.getDirection() === monacoMod!.SelectionDirection.RTL
				? new monacoMod!.Selection(e.lineNumber, e.column, s.lineNumber, s.column)
				: new monacoMod!.Selection(s.lineNumber, s.column, e.lineNumber, e.column);
		});
		if (changed) editor.setSelections(out);
	}

	/** The find widget's state (Monaco's FindReplaceState, not in its public types). */
	interface FindState {
		searchString: string;
		isRegex: boolean;
		matchCase: boolean;
		isRevealed: boolean;
		onFindReplaceStateChange(cb: (e: { searchString?: boolean; isRegex?: boolean; matchCase?: boolean; isRevealed?: boolean }) => void): IDisposable;
	}

	/**
	 * Find and Replace work on the model, which holds fold chips: a match
	 * inside a folded field was not counted, Replace All left it (and could
	 * rewrite a chip's own text, which then no longer expanded). While the
	 * find widget searches, every chip whose content (or label) matches is
	 * expanded, so the widget counts, shows and replaces the real text.
	 */
	function hookFindWidget(ed: IStandaloneCodeEditor) {
		const ctrl = ed.getContribution('editor.contrib.findController') as unknown as { getState?: () => FindState } | null;
		const state = ctrl?.getState?.();
		if (!state) return;
		state.onFindReplaceStateChange((e) => {
			if (!(e.searchString || e.isRegex || e.matchCase || e.isRevealed)) return;
			if (!state.isRevealed) return;
			expandFoldsMatching(searchMatcher(state.searchString, state));
		});
	}

	function expandFoldsMatching(matches: ((s: string) => boolean) | null) {
		const model = editor?.getModel();
		if (!editor || !model || !monacoMod || !matches) return;
		const found = tokensMatching(model.getValue(), matches);
		if (!found.length) return;
		const mod = monacoMod;
		const edits = found.map((tok) => {
			const s = model.getPositionAt(tok.index);
			const e = model.getPositionAt(tok.index + tok.length);
			return { range: new mod.Range(s.lineNumber, s.column, e.lineNumber, e.column), text: tok.payload };
		});
		foldOnly(() => {
			model.pushStackElement();
			model.pushEditOperations(editor!.getSelections() ?? [], edits, () => null);
			model.pushStackElement();
		});
	}

	// Initialize Monaco when container element becomes available
	$effect(() => {
		if (containerEl && !editor && !initializing && typeof window !== 'undefined') {
			initializing = true;
			initMonaco();
		}
	});

	function retryInit() {
		initError = '';
		initializing = true;
		initMonaco();
	}

	async function initMonaco() {
		try {
			const mod = await import('monaco-editor');
			monacoMod = mod;

			self.MonacoEnvironment = {
				getWorker(_: string, label: string) {
					return label === 'json' ? new JsonWorker() : new EditorWorker();
				}
			};

			registerHL7Language(mod);
			registerHL7AutoComplete(mod);
			// Ctrl+click on a URL and the hover's "Follow link" open the
			// browser or mail client, as links elsewhere in the app do.
			routeEditorLinks(mod, openExternal);
			// F1 is BridgeLab's manual everywhere, editor included. Monaco's own
			// command palette moves to Ctrl/Cmd+Shift+P (as in VS Code) and stays
			// in the editor's context menu.
			mod.editor.addKeybindingRules([
				{ keybinding: mod.KeyCode.F1, command: '-editor.action.quickCommand' },
				{ keybinding: mod.KeyMod.CtrlCmd | mod.KeyMod.Shift | mod.KeyCode.KeyP, command: 'editor.action.quickCommand' },
			]);

			// The first model is ours, like every later one: a model the editor
			// creates itself (the `value` option) is disposed by Monaco as soon
			// as the editor shows another, and switching back would fail.
			const initial = content || '';
			const firstModel = mod.editor.createModel(loadText(initial, foldMode, foldThreshold), language);
			docEnds?.at(firstModel.getAlternativeVersionId());
			const ed = mod.editor.create(containerEl!, {
				// The first document is folded like every later one.
				model: firstModel,
				theme,
				readOnly: readonly,
				minimap: { enabled: true },
				fontSize: 13,
				fontFamily: "'JetBrains Mono', 'Fira Code', 'Consolas', monospace",
				lineNumbers: 'on',
				wordWrap: 'on',
				scrollBeyondLastLine: false,
				automaticLayout: true,
				renderLineHighlight: 'line',
				bracketPairColorization: { enabled: false },
				// Render hover/suggest widgets outside the editor bounds to avoid clipping
				fixedOverflowWidgets: true,
				hover: {
					enabled: true,
					above: false,  // Prefer showing below cursor to avoid top clipping
					delay: 300,
					sticky: true,
				},
				tabSize: 4,
				smoothScrolling: true,
				cursorBlinking: 'smooth',
				padding: { top: 8 },
				contextmenu: true,
				// Word suggestions from the document being edited only: with a
				// model per tab, the default scans every open document (each
				// copied into a worker), megabytes for large messages.
				wordBasedSuggestions: 'currentDocument',
				// Preference overrides win over the defaults above, and the
				// lighter settings of a large text over both.
				...editorOptions(options, isLarge(firstModel)),
			});
			largeText = isLarge(firstModel);

			ed.onDidChangeModelContent((e) => {
				// A document that mixes line endings keeps each line's own
				// through every edit, undo and redo; new lines get the
				// document's first ending, and an undo or redo gets back the
				// endings of the version it returns to. A setValue (flush)
				// sets them anew (setDisplay).
				const model = ed.getModel();
				if (!model) return;
				if (docEnds && !e.isFlush) {
					const edits = e.changes.map((c) => ({ startLine: c.range.startLineNumber, endLine: c.range.endLineNumber, text: c.text }));
					docEnds.edit(model.getAlternativeVersionId(), edits, docEol ?? '\n', e.isUndoing || e.isRedoing);
				}
				// The chips on the lines the edit touched; a text replaced as a
				// whole is marked anew by setDisplay.
				if (!e.isFlush) for (const { from, to } of touchedLines(e.changes)) refreshFoldLines(from, to);
				if (isUpdatingFromProp) return;
				const key = appliedDocKey;
				if (key === undefined) return;
				const length = model.getValueLength();
				largeText = isLarge(model);
				// Folding or expanding a run leaves the full text as it was:
				// a large one has nothing new to hand over. (A small one is
				// handed over at every change, as always; the host takes the
				// same text again as no edit.)
				if (foldingOnly && handoffDelay(length) > 0) return;
				const read = () => ({ text: outward(model.getValue()), version: model.getAlternativeVersionId() });
				if (handoff.changed(key, length, read) === 'later') {
					onEdit?.(key, !(e.isUndoing || e.isRedoing));
				}
			});

			// Leaving the editor (another panel, a dialog, the menu by
			// keyboard) hands a large text's waiting edits over: whatever
			// comes next may need them.
			ed.onDidBlurEditorWidget(() => handoff.flush());

			// A folded run behaves as one unit, for every cursor.
			ed.onDidChangeCursorSelection(() => guardSelections());

			ed.onDidChangeCursorPosition((e) => {
				// setValue moves the caret to 1:1: that is not where the user
				// was, and reporting it would overwrite the tab's position.
				if (isUpdatingFromProp) return;
				const model = ed.getModel();
				const col = model ? displayToFullCol(model.getLineContent(e.position.lineNumber), e.position.column) : e.position.column;
				onCursorChange?.(e.position.lineNumber, col);
			});

			// Clicking a chip expands it; Enter on a chip too. Backspace/Delete
			// next to a chip select it first, so it is never half-deleted.
			ed.onMouseDown((e) => {
				const model = ed.getModel();
				const pos = e.target.position;
				if (!model || !pos || !e.event.leftButton || e.event.detail > 1) return;
				const off = model.getOffsetAt(pos);
				const onLine = tokensOnLine(model, pos.lineNumber);
				const tok = onLine.find((f) => off > f.index && off < f.index + f.length) ?? onLine.find((f) => off === f.index + 1);
				if (tok && (e.target.element?.classList.contains('bl-fold') || e.target.element?.closest?.('.bl-fold'))) {
					e.event.preventDefault();
					expandToken(tok);
				}
			});
			ed.onKeyDown((e) => {
				const model = ed.getModel();
				const sels = ed.getSelections();
				if (!model || !sels?.length) return;
				guardSelections();
				const K = mod.KeyCode;
				const back = e.keyCode === K.Backspace;
				const del = e.keyCode === K.Delete;
				const expand = e.keyCode === K.Enter && e.altKey && !e.shiftKey;
				if (!back && !del && !expand) return;
				// Nothing folded in this document: no chip to keep whole.
				if (!currentDoc()?.folds.size) return;
				const caretOf = (sel: { isEmpty(): boolean; getPosition(): { lineNumber: number; column: number } }) =>
					sel.isEmpty() ? model.getOffsetAt(sel.getPosition()) : -1;
				if (expand) {
					const sel = ed.getSelection()!;
					const off = caretOf(sel);
					const tok = tokensOnLine(model, sel.positionLineNumber).find((f) => off === f.index || off === f.index + f.length);
					if (tok) { expandToken(tok); e.preventDefault(); e.stopPropagation(); }
					return;
				}
				// Every cursor against a chip (not only the primary one) selects
				// it instead of deleting its last or first character; the next
				// key press deletes the whole chip. The chips of each cursor's
				// line only: never the whole text, at every Backspace.
				let hit = false;
				const out = (ed.getSelections() ?? []).map((sel) => {
					const off = caretOf(sel);
					const tok = off < 0 ? undefined : chipsOnLine(model, sel.positionLineNumber).find((f) => back ? off === f.index + f.length : off === f.index);
					if (!tok) return sel;
					hit = true;
					const s = model.getPositionAt(tok.index);
					const en = model.getPositionAt(tok.index + tok.length);
					return new mod.Selection(s.lineNumber, s.column, en.lineNumber, en.column);
				});
				if (hit) { ed.setSelections(out); e.preventDefault(); e.stopPropagation(); }
			});

			// Pasted long runs fold like opened ones.
			ed.onDidPaste((e) => {
				const model = ed.getModel();
				if (!model || foldMode === 'none' || foldThreshold <= 0) return;
				const range = new mod.Range(e.range.startLineNumber, 1, e.range.endLineNumber, model.getLineMaxColumn(e.range.endLineNumber));
				const text = model.getValueInRange(range);
				const folded = collapseText(text, foldMode, foldThreshold);
				if (folded !== text) {
					foldOnly(() => {
						model.pushEditOperations(ed.getSelections() ?? [], [{ range, text: folded }], () => null);
						model.pushStackElement();
					});
				}
			});

			// Copy/cut put the FULL text on the clipboard, never a token.
			const onClipboard = (ev: ClipboardEvent) => {
				const model = ed.getModel();
				const sel = ed.getSelection();
				if (!model || !sel || !ed.hasTextFocus()) return;
				const text = sel.isEmpty()
					? model.getLineContent(sel.startLineNumber) + model.getEOL()
					: model.getValueInRange(sel);
				if (!tokensIn(text).length) return;
				ev.clipboardData?.setData('text/plain', expandText(text));
				ev.preventDefault();
			};
			containerEl!.addEventListener('copy', onClipboard);
			containerEl!.addEventListener('cut', onClipboard);

			// Tens of MB pasted take the window seconds and GB of memory:
			// asked first, as for a large file, counting the text once per
			// cursor as Monaco writes it. Monaco's own paste is stopped before
			// it starts and, once the user agrees, run with the same text. The
			// window's capture phase, because Monaco's paste controller listens
			// in the capture phase on the editor's container and stops the
			// event there.
			const pasteCount = (text: string) => pasteCopies(text, ed.getSelections()?.length ?? 1);
			const isLargePaste = (text: string, copies: number) =>
				mayExceed(text, ASK_ABOVE_BYTES, copies) && utf8Length(text) * copies > ASK_ABOVE_BYTES;
			// Ask, then run Monaco's own paste with the same text. The document
			// pasted into is kept: a tab the listener opens during the question
			// switches the editor to another one, and then nothing is pasted
			// (the user can paste again).
			const runTrigger = ed.trigger.bind(ed);
			const askThenPaste = (text: string, copies: number, paste: () => void) => {
				const target = ed.getModel();
				void mayLoadPastedText(text, copies).then((ok) => {
					if (!ok || ed.getModel() !== target) return;
					ed.focus();
					paste();
				});
			};
			const onLargePaste = (ev: ClipboardEvent) => {
				if (readonly || !(ev.target instanceof Node) || !containerEl?.contains(ev.target)) return;
				const text = ev.clipboardData?.getData('text/plain');
				if (!text) return;
				const copies = pasteCount(text);
				if (!isLargePaste(text, copies)) return;
				ev.preventDefault();
				ev.stopImmediatePropagation();
				askThenPaste(text, copies, () => runTrigger('keyboard', 'paste', { text }));
			};
			// Monaco's own Paste (its context menu) reads the clipboard and runs
			// the paste command with no DOM paste event: asked there too.
			ed.trigger = (source, handlerId, payload) => {
				const text = handlerId === 'paste' && typeof payload?.text === 'string' ? (payload.text as string) : '';
				if (text && !readonly) {
					const copies = pasteCount(text);
					if (isLargePaste(text, copies)) {
						askThenPaste(text, copies, () => runTrigger(source, handlerId, payload));
						return;
					}
				}
				runTrigger(source, handlerId, payload);
			};
			removeLargePaste?.();
			window.addEventListener('paste', onLargePaste, true);
			removeLargePaste = () => window.removeEventListener('paste', onLargePaste, true);

			// Add custom context menu actions
			addContextMenuActions(ed, mod);
			hookFindWidget(ed);

			editor = ed;
			appliedThreshold = foldThreshold;
			appliedMode = foldMode;
			appliedDocKey = docKey;
			docs.set(docKey, {
				model: firstModel, view: null, eol: docEol, ends: docEnds, used: new Set(), folds: new Set(),
				known: { text: initial, version: firstModel.getAlternativeVersionId() },
			});
			refreshFolds();
			placeCaret(cursorLine, cursorColumn);
			initError = '';
			// App shortcuts (Ctrl+L, Ctrl+K...) are taken in the capture phase
			// by the shell, before Monaco sees them; Monaco keeps every other key.

			ed.focus();
		} catch (err) {
			console.error('[Monaco] Init failed:', err);
			initError = String(err);
			initializing = false;
		}
	}

	// Re-register context-menu actions when the locale changes so the
	// right-click menu doesn't stay in the previous language until restart.
	if (typeof window !== 'undefined') {
		subscribeLocale(() => {
			if (editor && monacoMod) {
				actionDisposables.forEach((d) => d.dispose());
				actionDisposables = [];
				addContextMenuActions(editor, monacoMod);
			}
		});
	}

	function addContextMenuActions(ed: IStandaloneCodeEditor, mod: MonacoModule) {
		// Alt+letter for Show in Tree and Copy Segment; ⌘⌥letter on macOS,
		// where Option with a letter types a character (Option+T is †,
		// Option+C is ç) and the action took it. Settings lists them so
		// (SHORTCUTS: editor.showInTree, editor.copySegment).
		const segmentKey = (key: number) => (isMacPlatform() ? mod.KeyMod.CtrlCmd | mod.KeyMod.Alt : mod.KeyMod.Alt) | key;

		// "Show in Tree" action
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.showInTree',
			label: t('ctx.showInTree'),
			contextMenuGroupId: 'navigation',
			contextMenuOrder: 1,
			keybindings: [segmentKey(mod.KeyCode.KeyT)],
			run: (editor) => {
				const pos = editor.getPosition();
				const model = editor.getModel();
				if (!pos || !model) return;
				// The host works out segment, field, repetition and component
				// from the full text (a folded run is one chip here).
				const col = displayToFullCol(model.getLineContent(pos.lineNumber), pos.column);
				onNavigateToSegment?.(pos.lineNumber, col);
			}
		}));

		// "Expand Truncated Field" action
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.expandTruncated',
			label: t('ctx.expandField'),
			contextMenuGroupId: 'navigation',
			contextMenuOrder: 2,
			precondition: undefined,
			run: (editor) => {
				// Expand the folded run nearest the caret on its line.
				const pos = editor.getPosition();
				const model = editor.getModel();
				if (!pos || !model) return;
				const caret = model.getOffsetAt(pos);
				const onLine = tokensOnLine(model, pos.lineNumber);
				const i = tokenNearCaret(onLine, caret);
				if (i >= 0) expandToken(onLine[i]);
			}
		}));

		// "Expand All Truncated Fields" action
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.expandAll',
			label: t('ctx.expandAll'),
			contextMenuGroupId: 'navigation',
			contextMenuOrder: 3,
			run: () => expandAllFolds(),
		}));

		// "Collapse All" action - re-truncate expanded fields
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.collapseAll',
			label: t('ctx.collapseAll'),
			contextMenuGroupId: 'navigation',
			contextMenuOrder: 4,
			run: () => collapseAllFolds(),
		}));

		// "Fold this field": fold the run under the caret, whatever its length.
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.foldField',
			label: t('ctx.foldField'),
			contextMenuGroupId: 'navigation',
			contextMenuOrder: 5,
			run: (editor) => {
				const model = editor.getModel();
				const pos = editor.getPosition();
				if (!model || !pos) return;
				const line = model.getLineContent(pos.lineNumber);
				const seps = foldMode === 'hl7v2' ? /[|^~&\r\n]/ : /["<>=\s]/;
				let a = pos.column - 1;
				let b = pos.column - 1;
				while (a > 0 && !seps.test(line[a - 1])) a--;
				while (b < line.length && !seps.test(line[b])) b++;
				const run = line.slice(a, b);
				if (run.length < 16 || run.includes('⟨')) return;
				foldOnly(() => {
					model.pushEditOperations(editor.getSelections() ?? [], [{
						range: new mod.Range(pos.lineNumber, a + 1, pos.lineNumber, b + 1),
						text: tokenForRunOf(line, run),
					}], () => null);
					model.pushStackElement();
				});
			},
		}));

		// "Copy Full Message" action
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.copyFullMessage',
			label: t('ctx.copyFull'),
			contextMenuGroupId: '9_cutcopypaste',
			contextMenuOrder: 8,
			run: () => {
				onCopyFullMessage?.();
			}
		}));

		// "Copy Truncated Message" action
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.copyTruncatedMessage',
			label: t('ctx.copyTruncated'),
			contextMenuGroupId: '9_cutcopypaste',
			contextMenuOrder: 9,
			run: () => {
				onCopyTruncatedMessage?.();
			}
		}));

		// "Copy Line as Segment" action
		actionDisposables.push(ed.addAction({
			id: 'bridgelab.copySegment',
			label: t('ctx.copySegment'),
			contextMenuGroupId: '9_cutcopypaste',
			contextMenuOrder: 10,
			keybindings: [segmentKey(mod.KeyCode.KeyC)],
			run: (editor) => {
				const line = editor.getPosition()?.lineNumber;
				if (!line) return;
				// The full segment, never a fold chip.
				const lineContent = expandText(editor.getModel()?.getLineContent(line) ?? '');
				// Said, not swallowed: the clipboard would still hold
				// whatever was there before, and the next paste would show it.
				navigator.clipboard.writeText(lineContent).catch(() => dialogStore.warning(t('dialog.copyFailed')));
			}
		}));
	}

	// No click handler - expand only via context menu to avoid accidental triggers

	// Sync content prop (FULL text) -> editor (display text with folds).
	// Only an outside change re-folds: the prop echoing our own edit is equal
	// to the expanded model and leaves the view alone.
	let appliedThreshold: number | undefined;
	let appliedMode: FoldMode | undefined;
	let appliedDocKey: string | undefined;
	/** Whether the document shown is known to hold `val` (see
	 *  DocState.known): the host's text coming back as the editor handed
	 *  it over, or as it was loaded. */
	function holdsText(val: string): boolean {
		const model = editor?.getModel();
		const doc = currentDoc();
		return !!model && !!doc && doc.model === model && doc.known?.text === val
			&& doc.known.version === model.getAlternativeVersionId();
	}
	$effect(() => {
		const val = content ?? '';
		const mode = foldMode;
		const threshold = foldThreshold;
		const key = docKey;
		if (editor && !isUpdatingFromProp) {
			// A new threshold or language re-folds the open document too.
			const refold = appliedThreshold !== undefined && (threshold !== appliedThreshold || mode !== appliedMode);
			const newDoc = key !== appliedDocKey;
			if (newDoc) {
				const [line, col] = untrack(() => [cursorLine, cursorColumn]);
				showDoc(key, val, mode, threshold, line, col);
			} else if (refold && handoff.pendingKey === key) {
				// Folded anew while edits wait: from the text as it is now,
				// not the one the host had before them.
				handoff.flush();
				const [line, col] = untrack(() => [cursorLine, cursorColumn]);
				const now = currentDoc()?.known?.text ?? val;
				setDisplay(loadText(now, mode, threshold), now);
				placeCaret(line, col);
			} else if (refold || (!holdsText(val) && val !== fullText())) {
				// setValue sends the caret to 1:1: put back the document's own
				// (tab switch, reload), read without making every caret move
				// re-run this.
				const [line, col] = untrack(() => [cursorLine, cursorColumn]);
				setDisplay(loadText(val, mode, threshold), val);
				placeCaret(line, col);
			}
			appliedThreshold = threshold;
			appliedMode = mode;
			appliedDocKey = key;
		}
	});

	// Theme sync
	$effect(() => {
		if (monacoMod && editor) {
			try { monacoMod.editor.setTheme(theme); } catch { /* ignore */ }
		}
	});

	// Preference-driven options sync (font, wrap, minimap, ...): apply live
	// so Settings changes take effect without reopening the tab.
	$effect(() => {
		const monacoOpts = editorOptions(options, largeText);
		if (editor) {
			try { editor.updateOptions(monacoOpts); } catch { /* ignore */ }
		}
	});

	// Language sync: FHIR tabs need JSON/XML highlighting, not hl7v2.
	$effect(() => {
		const lang = language;
		if (editor && monacoMod) {
			const model = editor.getModel();
			if (model && model.getLanguageId() !== lang) {
				try { monacoMod.editor.setModelLanguage(model, lang); } catch { /* ignore */ }
			}
		}
	});

	// Readonly sync
	$effect(() => {
		const ro = readonly;
		if (editor) {
			try { editor.updateOptions({ readOnly: ro }); } catch { /* ignore */ }
		}
	});

	// The current message's mark: a bar in the margin beside its lines. Set
	// in the model of the document shown, which keeps it in place while the
	// user types; set again when the lines change (a new parse, another
	// message) or another document is shown.
	$effect(() => {
		const range = messageRange;
		const key = docKey;
		const ed = editor;
		const version = wholeTextVersion;
		if (!ed || !monacoMod) return;
		untrack(() => {
			const model = ed.getModel();
			const doc = docs.get(key);
			if (!model || !doc || appliedDocKey !== key) return;
			const mark = doc.messageMark;
			if (range && mark && mark.start === range.start && mark.end === range.end && mark.version === version) return;
			if (!range && !mark) return;
			const last = model.getLineCount();
			const decos = range
				? [{
					range: new monacoMod!.Range(Math.min(range.start, last), 1, Math.min(range.end, last), 1),
					options: {
						isWholeLine: true,
						linesDecorationsClassName: 'bl-current-message',
						stickiness: monacoMod!.editor.TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges,
					},
				}]
				: [];
			const ids = model.deltaDecorations(mark?.ids ?? [], decos);
			doc.messageMark = range ? { ids, start: range.start, end: range.end, version } : undefined;
		});
	});

	// External navigation sync: scroll + select the requested range
	let lastNavStamp = 0;
	$effect(() => {
		if (!navigation || !editor || !monacoMod) return;
		if (navigation.stamp === lastNavStamp) return;
		lastNavStamp = navigation.stamp;
		const { line, column, selectionLength } = navigation;
		try {
			// Navigation targets are full-text columns: map them onto the
			// display line, where a folded run is a single chip.
			const lineText = editor.getModel()?.getLineContent(line) ?? '';
			const startCol = fullToDisplayCol(lineText, column);
			const endCol = Math.max(startCol, fullToDisplayCol(lineText, column + selectionLength));
			editor.revealLineInCenter(line);
			editor.setPosition({ lineNumber: line, column: startCol });
			if (endCol > startCol) {
				editor.setSelection({
					startLineNumber: line,
					startColumn: startCol,
					endLineNumber: line,
					endColumn: endCol,
				});
			}
			if (navigation.focus !== false) editor.focus();
		} catch { /* ignore */ }
	});

	export function setValue(value: string) {
		setDisplay(loadText(value, foldMode, foldThreshold), value);
	}

	/** The full text (folded runs expanded). */
	export function getValue(): string {
		return fullText();
	}

	/** Hand the edits of a large text that are waiting (see handoff.ts)
	 *  over to the host now, through onContentChange. True when there were
	 *  some. */
	export function flushContent(): boolean {
		return handoff.flush();
	}

	export function focus() {
		editor?.focus();
	}

	/**
	 * Line `n` (from 1) of document `key` as the full text has it (folded
	 * runs expanded); null when another document is shown or the line is
	 * past the end. Read from the model: a text of tens of MB is not split
	 * into lines to find one.
	 */
	export function lineText(n: number, key: string): string | null {
		const model = editor?.getModel();
		if (!model || appliedDocKey !== key || n < 1 || n > model.getLineCount()) return null;
		return expandText(model.getLineContent(n));
	}

	/** How many lines document `key` has; null when another is shown. */
	export function lineCount(key: string): number | null {
		const model = editor?.getModel();
		return model && appliedDocKey === key ? model.getLineCount() : null;
	}

	/**
	 * Insert `text` as a new line at line index `lineIdx` (0-based; the line
	 * count appends it), as one undoable edit that keeps the rest of the
	 * undo history. False when there is no editor to do it.
	 */
	export function insertLine(lineIdx: number, text: string): boolean {
		const model = editor?.getModel();
		if (!editor || !model || !monacoMod || readonly) return false;
		const eol = model.getEOL();
		const count = model.getLineCount();
		const append = lineIdx >= count;
		const line = append ? count : lineIdx + 1;
		const col = append ? model.getLineMaxColumn(count) : 1;
		model.pushStackElement();
		model.pushEditOperations(editor.getSelections() ?? [], [{
			range: new monacoMod.Range(line, col, line, col),
			text: append ? eol + text : text + eol,
		}], () => null);
		model.pushStackElement();
		const at = append ? count + 1 : line;
		editor.setPosition({ lineNumber: at, column: 1 });
		editor.revealLineInCenterIfOutsideViewport(at);
		// The caller reads the tab's text next: a large one too.
		handoff.flush();
		return true;
	}

	/** True while the editor's text area has the keyboard focus. */
	export function hasTextFocus(): boolean {
		return editor?.hasTextFocus() ?? false;
	}

	/**
	 * Edit menu commands. document.execCommand cannot reach the editor from
	 * a menu click (and 'paste' is blocked for scripts), so they go through
	 * the editor and the async clipboard. Resolves false when the clipboard
	 * refused (the caller points the user to the keyboard shortcut).
	 */
	export async function runEditCommand(cmd: 'undo' | 'redo' | 'cut' | 'copy' | 'paste'): Promise<boolean> {
		const model = editor?.getModel();
		if (!editor || !model || !monacoMod) return true;
		editor.focus();
		if (cmd === 'undo' || cmd === 'redo') {
			editor.trigger('menu', cmd, null);
			return true;
		}
		const sel = editor.getSelection();
		if (!sel) return true;
		if (cmd === 'copy' || cmd === 'cut') {
			// Like Ctrl+C: no selection copies the whole line.
			const range = sel.isEmpty()
				? new monacoMod.Range(sel.startLineNumber, 1, sel.startLineNumber + 1, 1)
				: sel;
			const text = sel.isEmpty() && sel.startLineNumber === model.getLineCount()
				? model.getLineContent(sel.startLineNumber) + model.getEOL()
				: model.getValueInRange(range);
			try {
				await navigator.clipboard.writeText(expandText(text));
			} catch {
				return false;
			}
			if (cmd === 'cut' && !readonly) {
				editor.executeEdits('menu', [{ range, text: '' }]);
				editor.pushUndoStop();
			}
			return true;
		}
		let text: string;
		try {
			text = await navigator.clipboard.readText();
		} catch {
			return false;
		}
		if (readonly || !text) return true;
		if (!(await mayLoadPastedText(text)) || editor.getModel() !== model) return true;
		insertPasted(text);
		return true;
	}

	/** Put `text` in place of the selection, as a paste: one undo step, and
	 *  long runs folded like a Ctrl+V paste. */
	function insertPasted(text: string): void {
		const model = editor?.getModel();
		const sel = editor?.getSelection();
		if (!editor || !model || !sel || !monacoMod || readonly) return;
		editor.focus();
		const start = sel.getStartPosition();
		editor.executeEdits('menu', [{ range: sel, text }]);
		editor.pushUndoStop();
		const end = editor.getPosition() ?? start;
		if (foldMode !== 'none' && foldThreshold > 0) {
			const range = new monacoMod.Range(start.lineNumber, 1, end.lineNumber, model.getLineMaxColumn(end.lineNumber));
			const inserted = model.getValueInRange(range);
			const folded = collapseText(inserted, foldMode, foldThreshold);
			if (folded !== inserted) {
				foldOnly(() => {
					model.pushEditOperations(editor!.getSelections() ?? [], [{ range, text: folded }], () => null);
					model.pushStackElement();
				});
			}
		}
	}

	export function revealLine(line: number) {
		editor?.revealLineInCenter(line);
		editor?.setPosition({ lineNumber: line, column: 1 });
	}
</script>

<div class="editor-container" bind:this={containerEl}>
	{#if initError}
		<div class="editor-error">
			<div class="error-text">{t('editor.initFailed')}</div>
			<div class="error-detail">{initError}</div>
			<button class="retry-btn" onclick={retryInit}>{t('editor.retry')}</button>
		</div>
	{/if}
</div>

<style>
	.editor-container {
		width: 100%;
		height: 100%;
		min-height: 200px;
		position: relative;
	}

	.editor-error {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 8px;
		background: var(--color-bg-secondary);
		z-index: 5;
		padding: 20px;
		text-align: center;
	}

	.error-text { color: var(--color-error); font-weight: 600; }
	.error-detail { color: var(--color-text-secondary); font-size: 11px; max-width: 480px; word-break: break-word; }
	.retry-btn {
		padding: 5px 14px;
		border: 1px solid var(--color-border);
		border-radius: 4px;
		background: var(--color-bg-tertiary);
		color: var(--color-text-primary);
		cursor: pointer;
		font-family: inherit;
	}
	.retry-btn:hover { background: var(--color-border); }

	/* A folded run: a chip in the text flow. Only colours and a box-shadow
	   outline, no padding or border width, so Monaco's column measurements
	   stay exact. */
	:global(.monaco-editor .bl-fold) {
		background: var(--color-fold-bg, rgba(86, 156, 214, 0.18));
		color: var(--color-fold-fg, #6cb6ff) !important;
		box-shadow: inset 0 0 0 1px var(--color-fold-border, rgba(86, 156, 214, 0.45));
		border-radius: 3px;
		cursor: pointer;
		font-style: normal;
	}
	:global(.monaco-editor .bl-fold:hover) {
		background: var(--color-fold-bg-hover, rgba(86, 156, 214, 0.32));
	}
	/* The current message of a text read one message at a time: a bar in
	   the margin, between the line numbers and the text. */
	:global(.monaco-editor .bl-current-message) {
		background: var(--color-accent, #569cd6);
		width: 3px !important;
		margin-left: 3px;
	}
</style>
