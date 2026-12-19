// The segment grid draws only the rows and columns in view: drawn whole,
// 5,000 OBX took 15 s to open, 20,000 ran the window out of memory, and a
// PID of 100,000 fields froze it for minutes. Rows have one height and
// columns a width each, so what is in view follows from the scroll offsets.

import type { GridRow, SegmentGrid } from '#lib/ipc/parser.ts';

/** Height of a row whose cells hold a value only. */
export const GRID_ROW = 22;
/** Height of a row when some cell of the grid has a code meaning under
 *  its value. */
export const GRID_ROW_CODED = 34;
/** Width of the row-number column. */
export const GRID_INDEX_WIDTH = 56;
export const GRID_MIN_COLUMN = 56;
export const GRID_MAX_COLUMN = 320;
/** Rows drawn above and below the ones in view, so a scroll shows no gap. */
export const GRID_OVERSCAN_ROWS = 20;
/** Width drawn left and right of the columns in view, in pixels. */
export const GRID_OVERSCAN_PX = 400;

/** Approximate widths of a character of the values (monospace, 11 px)
 *  and of the names and meanings (sans-serif, 10 px). */
const VALUE_CHAR = 7;
const NAME_CHAR = 6;
const CELL_PADDING = 18;

export interface NumberedRow {
	row: GridRow;
	/** The row's number in the whole grid, from 1, filtered or not. */
	n: number;
}

/** The rows the filter keeps, each with its number in the whole grid. The
 *  number used to be looked up in the grid row by row while drawing, a scan
 *  of all rows for each one. */
export function numberedRows(grid: SegmentGrid | null, filter: string): NumberedRow[] {
	if (!grid) return [];
	const all = grid.rows.map((row, i) => ({ row, n: i + 1 }));
	const q = filter.trim().toLowerCase();
	if (!q) return all;
	return all.filter(({ row }) =>
		row.cells.some((c) => c.value.toLowerCase().includes(q) || (c.code_desc ?? '').toLowerCase().includes(q)));
}

/** The height of every row of `grid`: two lines when some cell has a code
 *  meaning to show under its value, one otherwise. */
export function rowHeight(grid: SegmentGrid | null): number {
	return grid?.rows.some((r) => r.cells.some((c) => c.code_desc)) ? GRID_ROW_CODED : GRID_ROW;
}

/** Each column's width in pixels, from its longest value or meaning and
 *  its header, within GRID_MIN_COLUMN..GRID_MAX_COLUMN. */
export function columnWidths(grid: SegmentGrid | null): number[] {
	if (!grid) return [];
	const longest = grid.columns.map((c) => Math.max(
		(`${grid.segment_type}-${c.position}`.length) * VALUE_CHAR,
		c.name.length * NAME_CHAR,
	));
	for (const row of grid.rows) {
		row.cells.forEach((cell, i) => {
			const value = (cell.value.length + (cell.truncated ? 1 : 0)) * VALUE_CHAR;
			const desc = (cell.code_desc?.length ?? 0) * NAME_CHAR;
			const w = value > desc ? value : desc;
			if (w > longest[i]) longest[i] = w;
		});
	}
	return longest.map((w) => Math.min(GRID_MAX_COLUMN, Math.max(GRID_MIN_COLUMN, Math.ceil(w) + CELL_PADDING)));
}

/** The left edge of each column, and the total width as the last entry. */
export function columnOffsets(widths: number[]): number[] {
	const out = new Array<number>(widths.length + 1);
	out[0] = 0;
	for (let i = 0; i < widths.length; i++) out[i + 1] = out[i] + widths[i];
	return out;
}

/** The columns `[start, end)` that reach into the strip `left`..`left +
 *  width` of the data area, widened by `margin` on each side. */
export function visibleColumns(offsets: number[], left: number, width: number, margin = GRID_OVERSCAN_PX): { start: number; end: number } {
	const count = offsets.length - 1;
	if (count <= 0) return { start: 0, end: 0 };
	const from = left - margin;
	const to = left + Math.max(0, width) + margin;
	// The first column whose right edge is past `from`.
	let lo = 0;
	let hi = count;
	while (lo < hi) {
		const mid = (lo + hi) >> 1;
		if (offsets[mid + 1] > from) hi = mid;
		else lo = mid + 1;
	}
	const start = lo;
	// The first column whose left edge is at or past `to`.
	hi = count;
	while (lo < hi) {
		const mid = (lo + hi) >> 1;
		if (offsets[mid] >= to) hi = mid;
		else lo = mid + 1;
	}
	return { start, end: Math.max(start, lo) };
}

/** The rows `[start, end)` in view, with GRID_OVERSCAN_ROWS around them.
 *  `top` is the scroll offset into the rows (the header above taken off). */
export function visibleRows(total: number, height: number, top: number, viewport: number, overscan = GRID_OVERSCAN_ROWS): { start: number; end: number } {
	const first = Math.floor(Math.max(0, top) / height);
	const count = Math.ceil(Math.max(0, viewport) / height);
	const start = Math.min(total, Math.max(0, first - overscan));
	return { start, end: Math.min(total, Math.max(start, first + count + overscan)) };
}
