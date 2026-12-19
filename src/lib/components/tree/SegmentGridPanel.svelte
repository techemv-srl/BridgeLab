<script lang="ts">
	// Segment grid: every occurrence of one segment type in the open HL7 v2
	// message as a table — one row per occurrence, the populated fields as
	// columns. Clicking a cell selects that field in the editor. Only the
	// rows and columns in view are drawn (see grid-window.ts).
	import {
		getSegmentCounts, getSegmentGrid,
		type SegmentCount, type SegmentGrid,
	} from '#lib/ipc/parser.ts';
	import { untrack } from 'svelte';
	import { t, subscribeLocale } from '#lib/i18n/index.ts';
	import {
		numberedRows, rowHeight, columnWidths, columnOffsets, visibleColumns, visibleRows, GRID_INDEX_WIDTH,
	} from './grid-window';
	import { GridSegmentChoice } from './grid-segment';
	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }

	interface Props {
		messageId: string;
		/** The panel's tab is the one shown. While another bottom panel is
		 *  in front the grid is not reloaded: it used to be made and drawn
		 *  anew after every edit, behind the other panel. */
		active?: boolean;
		/** A request to show a segment (the tree's context menu); a new stamp
		 *  re-applies it even when it names the same segment again. */
		request?: { segment: string; stamp: number } | null;
		onNavigate: (segmentIdx: number, fieldPosition: number) => void;
	}

	let { messageId, active = true, request = null, onNavigate }: Props = $props();

	let counts = $state<SegmentCount[]>([]);
	let segment = $state<string | null>(null);
	// Raw: replaced whole, never changed in place, and its thousands of rows
	// need no deep proxy.
	let grid = $state.raw<SegmentGrid | null>(null);
	let error = $state('');
	let filter = $state('');

	// Reload the picker when the message changes (a re-parse gives a new id),
	// keeping the chosen segment when the new message still has it; while
	// the panel is behind another one, when it comes to the front.
	const choice = new GridSegmentChoice();
	let countsFor: string | null = null;
	$effect(() => {
		const id = messageId;
		if (!active || id === countsFor) return;
		countsFor = id;
		error = '';
		void (async () => {
			try {
				const c = await getSegmentCounts(id);
				if (id !== messageId) return;
				counts = c;
				segment = choice.loaded(id, c, untrack(() => segment ?? request?.segment));
			} catch (e) {
				error = String(e);
			}
		})();
	});

	// An explicit request selects its segment once; the picker stays free.
	// Made before the counts of this message are in, it waits for them.
	$effect(() => {
		const r = request;
		if (!r) return;
		const shown = choice.request(r.segment, untrack(() => messageId));
		if (shown) segment = shown;
	});

	let gridFor: string | null = null;
	$effect(() => {
		const id = messageId;
		const seg = segment;
		if (!active) return;
		if (!seg) { grid = null; gridFor = null; return; }
		const key = `${id}\u0000${seg}`;
		if (key === gridFor) return;
		gridFor = key;
		void (async () => {
			try {
				const g = await getSegmentGrid(id, seg);
				if (id === messageId && seg === segment) grid = g;
			} catch (e) {
				error = String(e);
			}
		})();
	});

	let rows = $derived(numberedRows(grid, filter));
	let rowH = $derived(rowHeight(grid));
	let widths = $derived(columnWidths(grid));
	let offsets = $derived(columnOffsets(widths));

	// --- What is in view ---
	let scrollEl: HTMLDivElement | undefined = $state();
	let bodyEl: HTMLDivElement | undefined = $state();
	let scrollTop = $state(0);
	let scrollLeft = $state(0);
	let viewportHeight = $state(0);
	let viewportWidth = $state(0);
	/** Offset of the first row in the scroller (the header above it). */
	let bodyTop = $state(36);

	$effect(() => {
		const el = scrollEl;
		if (!el || typeof ResizeObserver === 'undefined') return;
		const ro = new ResizeObserver(() => {
			viewportHeight = el.clientHeight;
			viewportWidth = el.clientWidth;
			bodyTop = bodyEl?.offsetTop ?? bodyTop;
		});
		ro.observe(el);
		return () => ro.disconnect();
	});

	function onScroll() {
		if (!scrollEl) return;
		scrollTop = scrollEl.scrollTop;
		scrollLeft = scrollEl.scrollLeft;
	}

	let rowRange = $derived(visibleRows(rows.length, rowH, scrollTop - bodyTop, viewportHeight));
	let shownRows = $derived(rows.slice(rowRange.start, rowRange.end));
	let colRange = $derived(visibleColumns(offsets, scrollLeft, viewportWidth - GRID_INDEX_WIDTH));
	let shownCols = $derived(Array.from({ length: colRange.end - colRange.start }, (_, k) => colRange.start + k));
	let totalWidth = $derived(offsets[offsets.length - 1] ?? 0);
	/** The number column, the width of the columns left of the ones drawn,
	 *  those drawn, and the width right of them. */
	let template = $derived.by(() => {
		const left = offsets[colRange.start] ?? 0;
		const right = totalWidth - (offsets[colRange.end] ?? totalWidth);
		return [GRID_INDEX_WIDTH, left, ...shownCols.map((c) => widths[c]), right].map((w) => `${w}px`).join(' ');
	});
</script>

<div class="grid-panel">
	<div class="grid-toolbar">
		<label for="grid-seg">{tr('grid.segment')}</label>
		<select id="grid-seg" bind:value={segment}>
			{#each counts as c (c.segment_type)}
				<option value={c.segment_type}>{c.segment_type} ({c.count})</option>
			{/each}
		</select>
		{#if grid}
			<span class="grid-meta">{grid.segment_name}{grid.segment_name ? ' · ' : ''}v{grid.version}</span>
		{/if}
		<input class="grid-filter" bind:value={filter} placeholder={tr('grid.filter')} />
		{#if grid}
			<span class="grid-meta grid-count">{tr('grid.rows', { shown: rows.length, total: grid.rows.length })}</span>
		{/if}
	</div>
	{#if error}
		<div class="grid-empty error">{error}</div>
	{:else if !grid}
		<div class="grid-empty">{tr('xsd.loading')}</div>
	{:else if grid.rows.length === 0}
		<div class="grid-empty">{tr('grid.none')}</div>
	{:else}
		{@const g = grid}
		<div class="grid-scroll" bind:this={scrollEl} onscroll={onScroll}>
			<div class="grid-table" role="grid" aria-rowcount={rows.length + 1} aria-colcount={g.columns.length + 1} style="width: {GRID_INDEX_WIDTH + totalWidth}px">
				<div class="grid-head" role="row" style="grid-template-columns: {template}">
					<div class="grid-th idx" role="columnheader">#</div>
					<div class="grid-pad"></div>
					{#each shownCols as c (c)}
						{@const col = g.columns[c]}
						<div class="grid-th" role="columnheader" aria-colindex={c + 2} title={col.data_type ? `${col.name} (${col.data_type})` : col.name}>
							<div class="col-pos">{g.segment_type}-{col.position}</div>
							{#if col.name}<div class="col-name">{col.name}</div>{/if}
						</div>
					{/each}
					<div class="grid-pad"></div>
				</div>
				<div class="grid-body" bind:this={bodyEl} style="height: {rows.length * rowH}px; padding-top: {rowRange.start * rowH}px">
					{#each shownRows as { row, n } (row.segment_idx)}
						<div class="grid-row" role="row" aria-rowindex={n + 1} style="grid-template-columns: {template}; height: {rowH}px">
							<div class="grid-td idx" role="rowheader">{n}</div>
							<div class="grid-pad"></div>
							{#each shownCols as c (c)}
								{@const cell = row.cells[c]}
								<!-- svelte-ignore a11y_click_events_have_key_events -->
								<!-- svelte-ignore a11y_interactive_supports_focus -->
								<div
									class="grid-td"
									role="gridcell"
									aria-colindex={c + 2}
									title={cell.code_desc ? `${cell.value} — ${cell.code_desc}` : cell.value}
									onclick={() => onNavigate(row.segment_idx, g.columns[c].position)}
								>
									<span class="val">{cell.value}{#if cell.truncated}<span class="more">…</span>{/if}</span>
									{#if cell.code_desc}<span class="desc">{cell.code_desc}</span>{/if}
								</div>
							{/each}
							<div class="grid-pad"></div>
						</div>
					{/each}
				</div>
			</div>
		</div>
	{/if}
</div>

<style>
	.grid-panel { display: flex; flex-direction: column; height: 100%; min-height: 0; }
	.grid-toolbar { display: flex; align-items: center; gap: 8px; padding: 6px 10px; border-bottom: 1px solid var(--color-border); font-size: 12px; flex-wrap: wrap; }
	.grid-toolbar label { color: var(--color-text-secondary); }
	.grid-toolbar select, .grid-filter { padding: 3px 6px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 12px; font-family: inherit; }
	.grid-filter { width: 180px; }
	.grid-meta { color: var(--color-text-secondary); font-size: 11px; }
	.grid-empty { padding: 16px; text-align: center; color: var(--color-text-secondary); font-style: italic; font-size: 12px; }
	.grid-empty.error { color: var(--color-error); font-style: normal; }
	.grid-scroll { flex: 1; overflow: auto; min-height: 0; position: relative; }
	.grid-table { font-size: 11px; font-family: 'JetBrains Mono', monospace; }
	/* Rows and the header are grids of the same columns; every row has one
	   height, which the drawing of the rows in view relies on. */
	.grid-head, .grid-row { display: grid; }
	.grid-head { position: sticky; top: 0; z-index: 2; background: var(--color-bg-tertiary); }
	.grid-body { box-sizing: border-box; }
	.grid-th { text-align: left; padding: 4px 8px; border-bottom: 1px solid var(--color-border); border-right: 1px solid var(--color-border); font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; background: var(--color-bg-tertiary); }
	.col-pos { color: var(--color-accent); }
	.col-name { font-family: sans-serif; font-size: 10px; font-weight: 500; color: var(--color-text-secondary); overflow: hidden; text-overflow: ellipsis; }
	.grid-td { box-sizing: border-box; padding: 3px 8px; border-bottom: 1px solid var(--color-border); border-right: 1px solid var(--color-border); white-space: nowrap; overflow: hidden; cursor: pointer; }
	.grid-row:hover .grid-td { background: var(--color-bg-tertiary); }
	.grid-pad { min-width: 0; }
	.idx { color: var(--color-text-secondary); text-align: right; cursor: default; position: sticky; left: 0; z-index: 1; background: var(--color-bg-secondary); }
	.grid-th.idx { z-index: 3; background: var(--color-bg-tertiary); }
	.val, .desc { display: block; overflow: hidden; text-overflow: ellipsis; }
	.val { color: var(--color-text-primary); }
	.more { color: var(--color-text-secondary); }
	.desc { font-family: sans-serif; font-size: 10px; color: var(--color-text-secondary); }
</style>
