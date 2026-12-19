<script lang="ts">
	// The message list: one row per message of a text that holds many (a
	// log, a batch file, an MLLP capture), with batch envelopes and the text
	// between messages in their place. Only the rows in view are drawn, and
	// only the pages in view are asked of the backend: a log of 50,000
	// messages must neither fill the DOM nor cross the IPC bridge at once.
	// A click selects the message in the editor and the tree. Above the
	// rows: the search, the conditions (field, operator, value), the
	// columns, and Export (the messages shown to a new file, the rows as
	// CSV); a click on a header sorts.
	import { tick } from 'svelte';
	import { t, subscribeLocale } from '#lib/i18n/index.ts';
	import { messageListStore as store } from '#lib/stores/message-list.svelte.ts';
	import { eventToKeys } from '#lib/stores/shortcuts.svelte.ts';
	import {
		FIELD_SUGGESTIONS, FOLLOW_MS, MAX_COLUMN_WIDTH, MIN_COLUMN_WIDTH, OPS, conditionProblem, dateCell, filterText,
		filterableColumn, isSummaryColumn, keyTarget, hidesOtherRows, isFiltered, opTakesValue, rangeComparesText,
	} from '#lib/hl7/message-list.ts';
	import { LIST_FLAGS, type ListColumn, type ListMessageRow, type ListOp, type ListRow, type SummaryColumn } from '#lib/ipc/message-list.ts';
	import type { ListInfo } from '#lib/types/hl7.ts';

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }

	interface Props {
		info: ListInfo;
		/** The text changed after the list was made. */
		stale: boolean;
		/** Select a message in the editor (and the tree); `focus` gives the
		 *  editor the keyboard. */
		onGoTo: (row: ListMessageRow, focus: boolean) => void;
		/** Put the editor's caret on a line (0-based): text between messages. */
		onGoToLine: (line: number, focus: boolean) => void;
		onOpenInTab: (row: ListMessageRow) => void;
		onCopy: (row: ListMessageRow) => void;
		/** Put a text on the clipboard (Copy filter). */
		onCopyText: (text: string) => void;
		onRefresh: () => void;
		onFocusEditor: () => void;
		/** Save the messages shown to a new file. */
		onSaveShown: () => void;
		/** Export the rows shown as CSV. */
		onExportCsv: () => void;
		/** The text is read one message at a time: the message the tree and
		 *  the panels show, marked in its row. */
		currentIndex?: number | null;
	}

	let {
		info, stale, onGoTo, onGoToLine, onOpenInTab, onCopy, onCopyText, onRefresh, onFocusEditor, onSaveShown, onExportCsv, currentIndex = null,
	}: Props = $props();

	// --- Virtual list (as the tree's) ---
	const ROW = 22;
	const OVERSCAN = 20;
	let panelEl: HTMLDivElement | undefined = $state();
	let scrollEl: HTMLDivElement | undefined = $state();
	let bodyEl: HTMLDivElement | undefined = $state();
	let searchEl: HTMLInputElement | undefined = $state();
	let scrollTop = $state(0);
	let viewportHeight = $state(200);
	/** Offset of the first row in the scroller (the header above it). */
	let bodyTop = $state(24);

	$effect(() => {
		const el = scrollEl;
		if (!el || typeof ResizeObserver === 'undefined') return;
		const ro = new ResizeObserver(() => {
			viewportHeight = el.clientHeight;
			bodyTop = bodyEl?.offsetTop ?? bodyTop;
		});
		ro.observe(el);
		return () => ro.disconnect();
	});

	let total = $derived(store.total ?? 0);
	let range = $derived.by(() => {
		const first = Math.floor(Math.max(0, scrollTop - bodyTop) / ROW);
		const count = Math.ceil(viewportHeight / ROW);
		return { start: Math.max(0, first - OVERSCAN), end: Math.min(total, first + count + OVERSCAN) };
	});
	let shown = $derived(Array.from({ length: Math.max(0, range.end - range.start) }, (_, k) => range.start + k));

	// The pages in view, for the list, query and columns on screen.
	$effect(() => {
		void store.version;
		void store.columnsKey;
		store.need(range.start, range.end);
	});

	function onScroll() {
		if (!scrollEl) return;
		scrollTop = scrollEl.scrollTop;
	}

	/** Scroll row `row` into view (centred on request, else just enough). */
	async function scrollToRow(row: number, center = false) {
		await tick();
		const el = scrollEl;
		if (!el || row < 0) return;
		bodyTop = bodyEl?.offsetTop ?? bodyTop;
		const top = bodyTop + row * ROW;
		const covered = bodyTop; // the sticky header
		if (center) {
			el.scrollTop = Math.max(0, top - (el.clientHeight - covered) / 2 - covered);
		} else if (top < el.scrollTop + covered) {
			el.scrollTop = top - covered;
		} else if (top + ROW > el.scrollTop + el.clientHeight) {
			el.scrollTop = top + ROW - el.clientHeight;
		}
		scrollTop = el.scrollTop;
	}

	$effect(() => {
		const r = store.scrollRequest;
		if (r) void scrollToRow(r.row, r.center);
	});

	// --- Columns ---
	let columns = $derived(store.columns);
	/** The column being dragged wider or narrower, and its width so far. */
	let resizing = $state<{ id: ListColumn; width: number } | null>(null);
	function widthOf(c: ListColumn): number {
		return resizing?.id === c ? resizing.width : store.widthOf(c);
	}
	// The last column takes the room left.
	let template = $derived(columns.map((c, i) => (i === columns.length - 1 ? `minmax(${widthOf(c)}px, 1fr)` : `${widthOf(c)}px`)).join(' '));

	function isNumeric(c: ListColumn): boolean {
		return c === 'number' || c === 'line' || c === 'segments';
	}

	/** A column's name: a summary column's own; a field column's path. */
	function columnLabel(c: ListColumn): string {
		return isSummaryColumn(c) ? tr(`list.col.${c}`) : c;
	}

	function headerTitle(c: ListColumn): string {
		const name = isSummaryColumn(c) ? tr(`list.col.${c}`) : [c, store.names.get(c)].filter(Boolean).join(' — ');
		return `${name}\n${tr('list.sortHint')}`;
	}

	function cellText(row: ListMessageRow, c: ListColumn): string {
		const cell = store.cellOf(row, c);
		if (!cell) return '';
		const value = c === 'date' ? dateCell(cell.value) : cell.value;
		return cell.cut ? `${value}…` : value;
	}

	function cellTitle(row: ListMessageRow, c: ListColumn): string {
		const cell = store.cellOf(row, c);
		if (c === 'patient') return row.name ?? cell?.value ?? '';
		if (c === 'problems') return problems(row);
		if (cell?.more) return `${cell.value}\n${tr('list.moreValues', { count: cell.more })}`;
		return cell?.value ?? '';
	}

	function problems(row: ListMessageRow): string {
		const out: string[] = [];
		if (row.flags & LIST_FLAGS.badHeader) out.push(tr('list.badHeader', { reason: row.bad_header ?? '' }));
		if (row.flags & LIST_FLAGS.otherCharset) out.push(tr('list.otherCharset', { charset: row.charset ?? '' }));
		return out.join('\n');
	}

	function envelopeText(row: Extract<ListRow, { kind: 'envelope' }>): string {
		const parts = [tr(`list.envelope.${row.envelope}`)];
		if (row.date) parts.push(dateCell(row.date));
		if (row.batch_id) parts.push(tr('list.batchId', { id: row.batch_id }));
		if (row.count) parts.push(tr('list.declared', { count: row.count }));
		return parts.join(' · ');
	}

	/** Drag a header's right edge: the column follows the pointer, and keeps
	 *  its width once let go. */
	function startResize(e: PointerEvent, c: ListColumn) {
		e.preventDefault();
		e.stopPropagation();
		const handle = e.currentTarget as HTMLElement;
		const startX = e.clientX;
		const startWidth = store.widthOf(c);
		resizing = { id: c, width: startWidth };
		handle.setPointerCapture?.(e.pointerId);
		const move = (ev: PointerEvent) => {
			resizing = { id: c, width: Math.min(MAX_COLUMN_WIDTH, Math.max(MIN_COLUMN_WIDTH, startWidth + ev.clientX - startX)) };
		};
		const up = () => {
			handle.removeEventListener('pointermove', move);
			handle.removeEventListener('pointerup', up);
			handle.removeEventListener('pointercancel', up);
			if (resizing && resizing.width !== startWidth) store.setColumnWidth(c, resizing.width);
			resizing = null;
		};
		handle.addEventListener('pointermove', move);
		handle.addEventListener('pointerup', up);
		handle.addEventListener('pointercancel', up);
	}

	function sortMark(c: ListColumn): string {
		const s = store.sort;
		if (!s || s.column !== c) return '';
		return s.descending ? '▼' : '▲';
	}

	function ariaSort(c: ListColumn): 'ascending' | 'descending' | 'none' {
		const s = store.sort;
		if (!s || s.column !== c) return c === 'number' && !s ? 'ascending' : 'none';
		return s.descending ? 'descending' : 'ascending';
	}

	// --- The Columns menu ---
	let columnsOpen = $state(false);
	let newColumn = $state('');
	let columnProblem = $state<'path' | 'exists' | null>(null);
	/** Where the menu opens: below its button, or above it when the panel
	 *  sits low in the window (it usually does), in the window's frame so
	 *  that the panel does not scroll to show it. */
	let columnsAt = $state<{ left: number; top: number | null; bottom: number | null; maxHeight: number }>({ left: 0, top: 0, bottom: null, maxHeight: 340 });

	/** Where a menu `width` wide opens under `button`: below it, or above
	 *  it when there is more room there and not `room` below. */
	function menuPlace(button: HTMLElement, width: number, room: number) {
		const r = button.getBoundingClientRect();
		const below = window.innerHeight - r.bottom - 8;
		const above = r.top - 8;
		const left = Math.max(4, Math.min(r.left, window.innerWidth - width - 8));
		return below >= room || below >= above
			? { left, top: r.bottom + 4, bottom: null, maxHeight: Math.min(420, below) }
			: { left, top: null, bottom: window.innerHeight - r.top + 4, maxHeight: Math.min(420, above) };
	}

	function toggleColumns(e: MouseEvent) {
		columnProblem = null;
		if (columnsOpen) {
			columnsOpen = false;
			return;
		}
		columnsAt = menuPlace(e.currentTarget as HTMLElement, 300, 300);
		columnsOpen = true;
	}

	function addColumn() {
		columnProblem = store.addColumn(newColumn);
		if (!columnProblem) newColumn = '';
	}

	function onColumnKeydown(e: KeyboardEvent) {
		if (e.key === 'Enter') {
			e.preventDefault();
			addColumn();
		} else if (e.key === 'Escape') {
			e.preventDefault();
			columnsOpen = false;
		}
	}

	// Closes the Columns menu on a click outside it, or Esc.
	$effect(() => {
		if (!columnsOpen) return;
		const close = (e: Event) => {
			const el = e.target as Element | null;
			if (el?.closest?.('.list-columns-menu, .list-columns-button')) return;
			columnsOpen = false;
		};
		const key = (e: KeyboardEvent) => { if (e.key === 'Escape') columnsOpen = false; };
		document.addEventListener('mousedown', close, true);
		document.addEventListener('keydown', key, true);
		return () => {
			document.removeEventListener('mousedown', close, true);
			document.removeEventListener('keydown', key, true);
		};
	});

	// --- Export: the messages shown to a new file, the rows as CSV ---
	let outputOpen = $state(false);
	let outputAt = $state<{ left: number; top: number | null; bottom: number | null; maxHeight: number }>({ left: 0, top: 0, bottom: null, maxHeight: 200 });
	/** Nothing to write while no row is shown, or while a write runs. A
	 *  list made of an earlier text can be: it is made again first. */
	let canWrite = $derived(store.total !== 0 && store.writing === null);

	function toggleOutput(e: MouseEvent) {
		if (outputOpen) {
			outputOpen = false;
			return;
		}
		outputAt = menuPlace(e.currentTarget as HTMLElement, 320, 80);
		outputOpen = true;
	}

	/** An item of the Export menu or of a row's menu. */
	function output(run: () => void) {
		outputOpen = false;
		menu = null;
		if (canWrite) run();
	}

	// Closes the Export menu on a click outside it, or Esc.
	$effect(() => {
		if (!outputOpen) return;
		const close = (e: Event) => {
			const el = e.target as Element | null;
			if (el?.closest?.('.list-output-menu, .list-output-button')) return;
			outputOpen = false;
		};
		const key = (e: KeyboardEvent) => { if (e.key === 'Escape') outputOpen = false; };
		document.addEventListener('mousedown', close, true);
		document.addEventListener('keydown', key, true);
		return () => {
			document.removeEventListener('mousedown', close, true);
			document.removeEventListener('keydown', key, true);
		};
	});

	// --- Conditions ---
	/** Conditions whose field or value has been left (or Enter pressed in
	 *  it): what is wrong with them shows then, not while they are typed. */
	let touched = $state<number[]>([]);
	function touch(id: number) {
		if (!touched.includes(id)) touched = [...touched, id];
	}
	let suggestions = $derived([...new Set([...store.fieldColumns, ...FIELD_SUGGESTIONS])]);
	let filterShown = $derived(filterText(store.query.conditions, store.query.any));

	async function addCondition() {
		const id = store.addCondition();
		await tick();
		panelEl?.querySelector<HTMLInputElement>(`[data-condition="${id}"] .list-cond-path`)?.focus();
	}

	/** What a condition's note says: why it cannot filter, or how its value
	 *  compares; null when there is nothing to say. */
	function conditionNote(c: { path: string; op: ListOp; value: string }): { text: string; error: boolean } | null {
		const problem = conditionProblem({ ...c, case_sensitive: false });
		if (problem === 'path') return { text: tr('list.badPath'), error: true };
		if (problem === 'values') return { text: tr('list.badValues'), error: true };
		if (problem === null && rangeComparesText(c.op, c.value)) return { text: tr('list.asText'), error: false };
		return null;
	}

	function onConditionKeydown(e: KeyboardEvent, id: number) {
		if (e.key === 'Enter') {
			e.preventDefault();
			touch(id);
			store.applySearch();
		}
	}

	// --- Selection and actions ---
	let followTimer: ReturnType<typeof setTimeout> | null = null;

	/** The rows cannot be acted on: the text changed since the list was
	 *  made, or the rows on screen are still an earlier list's. */
	let inert = $derived(stale || !store.current);

	function act(row: ListRow | undefined, focus: boolean) {
		if (!row || inert || !store.owns(row)) return;
		if (row.kind === 'message') onGoTo(row, focus);
		else onGoToLine(row.line, focus);
	}

	function click(i: number) {
		if (inert) return;
		store.selectRow(i);
		bodyEl?.focus({ preventScroll: true });
		act(store.rowAt(i), false);
	}

	function openInTab(row: ListRow | undefined) {
		if (row?.kind === 'message' && !inert && store.owns(row)) onOpenInTab(row);
	}

	async function onKeydown(e: KeyboardEvent) {
		if (eventToKeys(e) === 'Ctrl+F') {
			e.preventDefault();
			searchEl?.focus();
			searchEl?.select();
			return;
		}
		if (inert) return;
		const current = store.selected;
		if (e.key === 'Enter' && current !== null) {
			e.preventDefault();
			const row = await store.loadRow(current);
			if (e.altKey) openInTab(row);
			else act(row, true);
			return;
		}
		const page = Math.max(1, Math.floor((viewportHeight - bodyTop) / ROW));
		const next = keyTarget(e.key, current, total, page);
		if (next === null) return;
		e.preventDefault();
		store.selectRow(next);
		await scrollToRow(next);
		// The editor follows once the keys pause.
		if (followTimer) clearTimeout(followTimer);
		followTimer = setTimeout(async () => {
			followTimer = null;
			const row = await store.loadRow(next);
			if (store.selected !== next) return;
			store.noteSelected(row);
			act(row, false);
		}, FOLLOW_MS);
	}

	function onSearchKeydown(e: KeyboardEvent) {
		if (e.key === 'Enter') {
			e.preventDefault();
			store.applySearch();
		} else if (e.key === 'Escape') {
			e.preventDefault();
			// Esc empties the box; on an empty box it goes back to the editor.
			if (store.search) {
				store.setSearch('');
				store.applySearch();
			} else {
				onFocusEditor();
			}
		} else if (e.key === 'ArrowDown' && total > 0) {
			e.preventDefault();
			if (store.selected === null) store.selectRow(0);
			bodyEl?.focus();
		}
	}

	// --- Context menu ---
	let menu = $state<{ x: number; y: number; filter: boolean } | null>(null);
	/** The row and the column the menu was opened on. Not reactive: an item
	 *  runs after the click that chose it has closed the menu, and must
	 *  still find them. */
	let menuOn: { row: ListMessageRow; column: ListColumn | null } | null = null;

	function openMenu(e: MouseEvent, i: number) {
		const row = store.rowAt(i);
		if (row?.kind !== 'message' || inert || !store.owns(row)) return;
		e.preventDefault();
		// The cell under the pointer: its column, for "Filter by this value".
		const cell = (e.target as Element | null)?.closest?.('[data-column]') as HTMLElement | null;
		const column = cell?.dataset.column ?? null;
		store.selectRow(i);
		menuOn = { row, column };
		const filter = canFilterBy(row, column);
		// Kept inside the window: the panel sits at its bottom.
		const height = filter ? 220 : 180;
		menu = { x: Math.min(e.clientX, window.innerWidth - 200), y: Math.max(0, Math.min(e.clientY, window.innerHeight - height)), filter };
		const close = () => {
			menu = null;
			document.removeEventListener('click', close, true);
			document.removeEventListener('contextmenu', close, true);
		};
		setTimeout(() => {
			document.addEventListener('click', close, true);
			document.addEventListener('contextmenu', close, true);
		}, 0);
	}

	/** A menu item, on the row (and cell) the menu was opened on. */
	function menuAction(e: MouseEvent, run: (row: ListMessageRow, column: ListColumn | null) => void) {
		e.stopPropagation();
		menu = null;
		const on = menuOn;
		// The list may have been made again since the menu opened.
		if (on && store.owns(on.row)) run(on.row, on.column);
	}

	function canFilterBy(row: ListMessageRow, column: ListColumn | null): column is ListColumn {
		return column !== null && filterableColumn(column) && !(row.flags & LIST_FLAGS.badHeader);
	}

	// --- Counts ---
	let filtered = $derived(isFiltered(store.query));
	let summary = $derived.by(() => {
		void localeVersion;
		if (filtered && store.total !== null) return tr('list.shown', { shown: store.messages, total: info.count });
		return tr(info.count === 1 ? 'list.count.one' : 'list.count', { count: info.count });
	});
	let hidden = $derived(hidesOtherRows(store.query) ? info.text_rows + info.envelopes : 0);
	let activeId = $derived(store.selected !== null && store.selected >= range.start && store.selected < range.end ? `list-row-${store.selected}` : undefined);
</script>

<div class="list-panel" bind:this={panelEl}>
	<div class="list-toolbar">
		<input
			class="list-search"
			type="search"
			bind:this={searchEl}
			value={store.search}
			placeholder={tr('list.search')}
			aria-label={tr('list.search')}
			spellcheck="false"
			oninput={(e) => store.setSearch((e.currentTarget as HTMLInputElement).value)}
			onkeydown={onSearchKeydown}
		/>
		<button class="list-tool list-add-condition" onclick={() => void addCondition()}>{tr('list.addCondition')}</button>
		<div>
			<button class="list-tool list-columns-button" aria-expanded={columnsOpen} onclick={toggleColumns}>
				{tr('list.columns')} ▾
			</button>
			{#if columnsOpen}
				<div
					class="list-columns-menu"
					role="group"
					aria-label={tr('list.columns')}
					style="left: {columnsAt.left}px; {columnsAt.top !== null ? `top: ${columnsAt.top}px` : `bottom: ${columnsAt.bottom}px`}; max-height: {columnsAt.maxHeight}px"
				>
					<ul class="list-columns-shown">
						{#each store.layout as c, i (c.id)}
							<li data-layout-column={c.id}>
								<span class="list-columns-name" class:field={!isSummaryColumn(c.id)} title={store.names.get(c.id) ?? ''}>
									{c.id === 'problems' ? `⚠ ${tr('list.col.problems')}` : columnLabel(c.id)}
								</span>
								<button class="list-icon" title={tr('list.moveLeft')} aria-label={tr('list.moveLeft')} disabled={i === 0} onclick={() => store.moveColumn(c.id, -1)}>←</button>
								<button class="list-icon" title={tr('list.moveRight')} aria-label={tr('list.moveRight')} disabled={i === store.layout.length - 1} onclick={() => store.moveColumn(c.id, 1)}>→</button>
								<button class="list-icon list-columns-remove" title={tr('list.removeColumn')} aria-label={tr('list.removeColumn')} disabled={c.id === 'number'} onclick={() => store.removeColumn(c.id)}>×</button>
							</li>
						{/each}
					</ul>
					{#if store.hiddenColumns.length}
						<div class="list-columns-more">
							<span>{tr('list.moreColumns')}</span>
							{#each store.hiddenColumns as id (id)}
								<button class="list-chip" data-show-column={id} onclick={() => store.toggleColumn(id as SummaryColumn)}>+ {tr(`list.col.${id}`)}</button>
							{/each}
						</div>
					{/if}
					<div class="list-columns-add">
						<input
							class="list-column-path"
							list="list-field-suggestions"
							value={newColumn}
							placeholder={tr('list.columnPath')}
							aria-label={tr('list.columnPath')}
							aria-invalid={columnProblem !== null}
							spellcheck="false"
							oninput={(e) => { newColumn = (e.currentTarget as HTMLInputElement).value; columnProblem = null; }}
							onkeydown={onColumnKeydown}
						/>
						<button class="list-tool list-column-add" onclick={addColumn}>{tr('list.addColumn')}</button>
					</div>
					{#if columnProblem}
						<div class="list-note error" role="alert">{tr(columnProblem === 'path' ? 'list.badPath' : 'list.columnExists')}</div>
					{/if}
					<button class="list-link list-columns-reset" onclick={() => store.resetColumns()}>{tr('list.resetColumns')}</button>
				</div>
			{/if}
		</div>
		<div>
			<button
				class="list-tool list-output-button"
				aria-haspopup="menu"
				aria-expanded={outputOpen}
				disabled={!canWrite}
				onclick={toggleOutput}
			>{tr('list.output')} ▾</button>
			{#if outputOpen}
				<div
					class="context-menu list-output-menu"
					role="menu"
					style="left: {outputAt.left}px; {outputAt.top !== null ? `top: ${outputAt.top}px` : `bottom: ${outputAt.bottom}px`}"
				>
					<button class="context-menu-item list-save-shown" role="menuitem" onclick={() => output(onSaveShown)}>{tr('list.saveShown')}</button>
					<button class="context-menu-item list-export-csv" role="menuitem" onclick={() => output(onExportCsv)}>{tr('list.exportCsv')}</button>
				</div>
			{/if}
		</div>
		<span class="list-meta" data-testid="list-summary">{summary}</span>
		{#if stale}
			<span class="list-stale" role="status">
				⚠ {tr('list.stale')}
				<button class="list-refresh" onclick={onRefresh}>{tr('list.refresh')}</button>
			</span>
		{/if}
	</div>
	{#if store.conditions.length > 0}
		<div class="list-filter">
			<div class="list-conditions">
				{#if store.conditions.length > 1}
					<select
						class="list-match"
						aria-label={tr('list.match')}
						value={store.any ? 'any' : 'all'}
						onchange={(e) => store.setAny((e.currentTarget as HTMLSelectElement).value === 'any')}
					>
						<option value="all">{tr('list.matchAll')}</option>
						<option value="any">{tr('list.matchAny')}</option>
					</select>
				{/if}
				{#each store.conditions as c (c.id)}
					{@const note = touched.includes(c.id) || !conditionNote(c)?.error ? conditionNote(c) : null}
					{@const takesValue = opTakesValue(c.op)}
					<div class="list-cond" data-condition={c.id} class:bad={note?.error}>
						<div class="list-cond-row">
							<input
								class="list-cond-path"
								list="list-field-suggestions"
								value={c.path}
								placeholder={tr('list.fieldPlaceholder')}
								aria-label={tr('list.field')}
								aria-invalid={!!note?.error && conditionProblem(c) === 'path'}
								spellcheck="false"
								oninput={(e) => store.updateCondition(c.id, { path: (e.currentTarget as HTMLInputElement).value })}
								onblur={() => touch(c.id)}
								onkeydown={(e) => onConditionKeydown(e, c.id)}
							/>
							<select
								class="list-cond-op"
								aria-label={tr('list.operator')}
								value={c.op}
								onchange={(e) => store.updateCondition(c.id, { op: (e.currentTarget as HTMLSelectElement).value as ListOp })}
							>
								{#each OPS as op (op)}
									<option value={op}>{tr(`list.op.${op}`)}</option>
								{/each}
							</select>
							{#if takesValue}
								<input
									class="list-cond-value"
									value={c.value}
									placeholder={tr(c.op === 'in' ? 'list.valuesPlaceholder' : 'list.valuePlaceholder')}
									aria-label={tr('list.value')}
									aria-invalid={!!note?.error && conditionProblem(c) === 'values'}
									spellcheck="false"
									oninput={(e) => store.updateCondition(c.id, { value: (e.currentTarget as HTMLInputElement).value })}
									onblur={() => touch(c.id)}
									onkeydown={(e) => onConditionKeydown(e, c.id)}
								/>
							{/if}
							<button
								class="list-case"
								class:on={c.case_sensitive && takesValue}
								aria-pressed={c.case_sensitive && takesValue}
								title={tr('list.caseSensitive')}
								aria-label={tr('list.caseSensitive')}
								disabled={!takesValue}
								onclick={() => store.updateCondition(c.id, { case_sensitive: !c.case_sensitive })}
							>Aa</button>
							<button class="list-icon list-cond-remove" title={tr('list.removeCondition')} aria-label={tr('list.removeCondition')} onclick={() => store.removeCondition(c.id)}>×</button>
						</div>
						{#if note}
							<div class="list-note" class:error={note.error} role={note.error ? 'alert' : undefined}>{note.text}</div>
						{/if}
					</div>
				{/each}
			</div>
			<div class="list-filter-foot">
				{#if filterShown}
					<code class="list-filter-text" data-testid="list-filter-text" title={filterShown}>{filterShown}</code>
					<button class="list-link list-copy-filter" onclick={() => onCopyText(filterShown)}>{tr('list.copyFilter')}</button>
				{/if}
				<button class="list-link list-clear-filter" onclick={() => store.clearConditions()}>{tr('list.clearFilter')}</button>
			</div>
		</div>
	{/if}
	<datalist id="list-field-suggestions">
		{#each suggestions as s (s)}<option value={s}></option>{/each}
	</datalist>
	{#if store.error}
		<div class="list-empty error">{store.error}</div>
	{/if}
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div class="list-scroll" bind:this={scrollEl} onscroll={onScroll} onkeydown={onKeydown}>
		<div class="list-head" role="row" style="grid-template-columns: {template}">
			{#each columns as c (c)}
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<div
					class="list-th"
					class:num={isNumeric(c)}
					class:sorted={store.sort?.column === c}
					data-column={c}
					role="columnheader"
					aria-sort={ariaSort(c)}
					tabindex="-1"
					title={headerTitle(c)}
					onclick={() => store.sortBy(c)}
				>
					<span class="list-th-label">
						{#if c === 'problems'}⚠{:else if isSummaryColumn(c)}{tr(`list.col.${c}`)}{:else}<b>{c}</b>{#if store.names.get(c)}<span class="list-th-name">{store.names.get(c)}</span>{/if}{/if}
					</span>
					{#if sortMark(c)}<span class="list-sort">{sortMark(c)}</span>{/if}
					<!-- svelte-ignore a11y_no_static_element_interactions -->
					<!-- svelte-ignore a11y_click_events_have_key_events -->
					<span class="list-resize" onpointerdown={(e) => startResize(e, c)} onclick={(e) => e.stopPropagation()}></span>
				</div>
			{/each}
		</div>
		{#if store.total === 0}
			<div class="list-empty">{tr(filtered ? 'list.empty' : 'list.none')}</div>
		{/if}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div
			class="list-body"
			class:stale={inert}
			role="listbox"
			tabindex="0"
			aria-label={tr('panel.messages')}
			aria-activedescendant={activeId}
			bind:this={bodyEl}
			style="height: {total * ROW}px; padding-top: {range.start * ROW}px"
		>
			{#each shown as i (i)}
				{@const row = store.rowAt(i)}
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<div
					id="list-row-{i}"
					class="list-row"
					class:selected={store.selected === i}
					class:current={row?.kind === 'message' && row.index === currentIndex && store.owns(row)}
					class:other={row !== undefined && row.kind !== 'message'}
					role="option"
					tabindex="-1"
					aria-selected={store.selected === i}
					style="grid-template-columns: {template}"
					onclick={() => click(i)}
					ondblclick={() => openInTab(store.rowAt(i))}
					oncontextmenu={(e) => openMenu(e, i)}
				>
					{#if !row}
						<div class="list-td span pending"></div>
					{:else if row.kind === 'message'}
						{#each columns as c (c)}
							{@const more = store.cellOf(row, c)?.more ?? 0}
							<div
								class="list-td"
								class:num={isNumeric(c)}
								class:problem={c === 'problems'}
								data-column={c}
								title={cellTitle(row, c)}
							>{#if c === 'problems'}{row.flags & (LIST_FLAGS.badHeader | LIST_FLAGS.otherCharset) ? '⚠' : ''}{:else}{cellText(row, c)}{#if more > 0}<span class="list-more">+{more}</span>{/if}{/if}</div>
						{/each}
					{:else if row.kind === 'envelope'}
						<div class="list-td span envelope" title={envelopeText(row)}>
							<span class="tag">{row.envelope.toUpperCase()}</span> {envelopeText(row)}
						</div>
					{:else}
						<div class="list-td span text" title={row.preview.value}>
							{tr(row.lines === 1 ? 'list.textRows.one' : 'list.textRows', { count: row.lines, line: row.line + 1 })}
							<span class="preview">{row.preview.value}{row.preview.cut ? '…' : ''}</span>
						</div>
					{/if}
				</div>
			{/each}
		</div>
	</div>
	{#if hidden > 0}
		<div class="list-foot">{tr('list.unattributed', { count: hidden })}</div>
	{/if}
</div>

{#if menu}
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<!-- svelte-ignore a11y_click_events_have_key_events -->
	<div class="context-menu" style="left: {menu.x}px; top: {menu.y}px" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()}>
		<button class="context-menu-item" onclick={(e) => menuAction(e, (r) => onGoTo(r, true))}>{tr('list.goTo')}</button>
		<button class="context-menu-item" onclick={(e) => menuAction(e, onOpenInTab)}>{tr('list.openInTab')}</button>
		<button class="context-menu-item" onclick={(e) => menuAction(e, onCopy)}>{tr('list.copyMessage')}</button>
		{#if menu.filter}
			<div class="context-menu-separator"></div>
			<button
				class="context-menu-item list-filter-by-value"
				onclick={(e) => menuAction(e, (r, column) => { if (column) void store.filterByValue(r, column); })}
			>{tr('list.filterByValue')}</button>
		{/if}
		<div class="context-menu-separator"></div>
		<button class="context-menu-item" disabled={!canWrite} onclick={(e) => { e.stopPropagation(); output(onSaveShown); }}>{tr('list.saveShown')}</button>
		<button class="context-menu-item" disabled={!canWrite} onclick={(e) => { e.stopPropagation(); output(onExportCsv); }}>{tr('list.exportCsv')}</button>
	</div>
{/if}

<style>
	.list-panel { display: flex; flex-direction: column; height: 100%; min-height: 0; }
	.list-toolbar { display: flex; align-items: center; gap: 8px; padding: 6px 10px; border-bottom: 1px solid var(--color-border); font-size: 12px; flex-wrap: wrap; }
	.list-search { width: 220px; padding: 3px 6px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 12px; font-family: inherit; }
	.list-tool {
		background: none; border: 1px solid var(--color-border); border-radius: 3px; color: var(--color-text-primary);
		font-size: 11px; padding: 2px 8px; cursor: pointer; font-family: inherit; white-space: nowrap;
	}
	.list-tool:hover:not(:disabled) { color: var(--color-accent); border-color: var(--color-accent); }
	.list-tool:disabled { opacity: 0.4; cursor: default; }
	.list-meta { color: var(--color-text-secondary); font-size: 11px; }
	.list-stale { color: var(--color-warning); font-size: 11px; display: inline-flex; align-items: center; gap: 6px; }
	.list-refresh { background: none; border: 1px solid var(--color-border); border-radius: 3px; color: var(--color-text-primary); font-size: 11px; padding: 1px 8px; cursor: pointer; font-family: inherit; }
	.list-refresh:hover { color: var(--color-accent); border-color: var(--color-accent); }
	.list-link { background: none; border: none; color: var(--color-accent); font-size: 11px; padding: 0 2px; cursor: pointer; font-family: inherit; white-space: nowrap; }
	.list-link:hover { text-decoration: underline; }
	.list-icon {
		background: none; border: none; color: var(--color-text-secondary); cursor: pointer; font-size: 12px;
		padding: 0 4px; line-height: 18px; font-family: inherit;
	}
	.list-icon:hover:not(:disabled) { color: var(--color-accent); }
	.list-icon:disabled { opacity: 0.3; cursor: default; }
	.list-note { font-size: 11px; color: var(--color-text-secondary); padding: 1px 2px 0; max-width: 420px; }
	.list-note.error { color: var(--color-error); }

	/* Columns menu */
	.list-columns-menu {
		position: fixed; z-index: 1000; width: 300px; overflow: auto; box-sizing: border-box;
		background: var(--color-bg-primary); border: 1px solid var(--color-border); border-radius: 4px;
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3); padding: 6px 8px; display: flex; flex-direction: column; gap: 6px;
	}
	.list-columns-shown { list-style: none; margin: 0; padding: 0; }
	.list-columns-shown li { display: flex; align-items: center; gap: 2px; padding: 1px 0; }
	.list-columns-name { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.list-columns-name.field { font-family: 'JetBrains Mono', monospace; }
	.list-columns-more { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; color: var(--color-text-secondary); font-size: 11px; }
	.list-chip {
		background: var(--color-bg-secondary); border: 1px solid var(--color-border); border-radius: 10px; color: var(--color-text-primary);
		font-size: 11px; padding: 0 8px; cursor: pointer; font-family: inherit;
	}
	.list-chip:hover { border-color: var(--color-accent); color: var(--color-accent); }
	.list-columns-add { display: flex; gap: 6px; }
	.list-columns-reset { align-self: flex-start; }

	/* Conditions */
	.list-filter { display: flex; flex-direction: column; gap: 4px; padding: 5px 10px; border-bottom: 1px solid var(--color-border); font-size: 12px; }
	.list-conditions { display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: flex-start; }
	.list-cond { display: flex; flex-direction: column; }
	.list-cond-row { display: flex; align-items: center; gap: 3px; }
	.list-cond-path, .list-cond-value, .list-cond-op, .list-match, .list-column-path {
		padding: 2px 5px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary);
		color: var(--color-text-primary); font-size: 11px; font-family: inherit;
	}
	.list-cond-path { width: 96px; font-family: 'JetBrains Mono', monospace; }
	.list-column-path { flex: 1; min-width: 0; font-family: 'JetBrains Mono', monospace; }
	.list-cond-value { width: 130px; }
	.list-cond-path[aria-invalid='true'], .list-cond-value[aria-invalid='true'], .list-column-path[aria-invalid='true'] { border-color: var(--color-error); }
	.list-case {
		background: none; border: 1px solid transparent; border-radius: 3px; color: var(--color-text-secondary);
		font-size: 11px; padding: 1px 4px; cursor: pointer; font-family: inherit;
	}
	.list-case.on { border-color: var(--color-accent); color: var(--color-accent); background: var(--color-bg-secondary); }
	.list-case:disabled { opacity: 0.3; cursor: default; }
	.list-filter-foot { display: flex; align-items: center; gap: 8px; min-width: 0; }
	.list-filter-text {
		font-family: 'JetBrains Mono', monospace; font-size: 11px; color: var(--color-text-secondary);
		white-space: nowrap; overflow: hidden; text-overflow: ellipsis; user-select: text; min-width: 0;
	}

	/* Table */
	.list-scroll { flex: 1; overflow: auto; min-height: 0; position: relative; }
	.list-head {
		display: grid; position: sticky; top: 0; z-index: 1; min-width: max-content;
		background: var(--color-bg-tertiary); border-bottom: 1px solid var(--color-border);
		font-size: 11px; font-weight: 600; color: var(--color-text-secondary);
	}
	.list-th {
		position: relative; display: flex; align-items: center; gap: 3px; padding: 4px 8px; white-space: nowrap; overflow: hidden;
		border-right: 1px solid var(--color-border); cursor: pointer; user-select: none;
	}
	.list-th:hover { color: var(--color-text-primary); }
	.list-th.num { justify-content: flex-end; }
	.list-th.sorted { color: var(--color-accent); }
	.list-th-label { overflow: hidden; text-overflow: ellipsis; min-width: 0; }
	.list-th-name { font-weight: 400; opacity: 0.8; margin-left: 5px; }
	.list-sort { font-size: 9px; flex-shrink: 0; }
	.list-resize { position: absolute; top: 0; right: 0; width: 6px; height: 100%; cursor: col-resize; z-index: 2; touch-action: none; }
	.list-body { box-sizing: border-box; min-width: max-content; outline: none; }
	.list-body:focus-visible .list-row.selected { outline: 1px solid var(--color-accent); outline-offset: -1px; }
	.list-body.stale { opacity: 0.55; pointer-events: none; }
	.list-row {
		display: grid; height: 22px; box-sizing: border-box; cursor: pointer;
		font-family: 'JetBrains Mono', monospace; font-size: 11px; border-bottom: 1px solid var(--color-border);
	}
	.list-row:hover { background: var(--color-bg-tertiary); }
	.list-row.selected { background: var(--color-bg-tertiary); box-shadow: inset 3px 0 0 var(--color-accent); color: var(--color-text-primary); }
	.list-row.other { color: var(--color-text-secondary); }
	/* The message the tree and the panels show (a text read one at a time). */
	.list-row.current .list-td:first-child { color: var(--color-accent); font-weight: 600; }
	.list-td { padding: 3px 8px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; line-height: 15px; }
	.list-td.num, .list-th.num { text-align: right; color: var(--color-text-secondary); }
	.list-td.problem { color: var(--color-warning); text-align: center; padding: 3px 0; }
	.list-td.span { grid-column: 1 / -1; }
	.list-td.pending { background: linear-gradient(90deg, transparent, var(--color-bg-tertiary), transparent); opacity: 0.4; }
	.list-td.text { font-style: italic; }
	.list-td .preview { margin-left: 8px; opacity: 0.8; }
	.list-td .tag { font-weight: 600; font-style: normal; color: var(--color-accent); }
	.list-more {
		margin-left: 4px; padding: 0 4px; border-radius: 6px; font-size: 10px;
		background: var(--color-bg-secondary); color: var(--color-text-secondary);
	}
	.list-empty { padding: 12px; text-align: center; color: var(--color-text-secondary); font-style: italic; font-size: 12px; }
	.list-empty.error { color: var(--color-error); font-style: normal; }
	.list-foot { padding: 3px 10px; border-top: 1px solid var(--color-border); font-size: 11px; color: var(--color-text-secondary); }

	.context-menu {
		position: fixed; z-index: 1000; background-color: var(--color-bg-primary); border: 1px solid var(--color-border);
		border-radius: 4px; padding: 4px 0; box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3); min-width: 180px;
	}
	.context-menu-item {
		display: block; width: 100%; padding: 6px 14px; text-align: left; background: none; border: none;
		color: var(--color-text-primary); cursor: pointer; font-family: inherit; font-size: 12px;
	}
	.context-menu-item:hover:not(:disabled) { background-color: var(--color-bg-tertiary); }
	.context-menu-item:disabled { opacity: 0.4; cursor: default; }
	.list-output-menu { min-width: 260px; }
	.context-menu-separator { height: 1px; margin: 4px 0; background: var(--color-border); }
</style>
