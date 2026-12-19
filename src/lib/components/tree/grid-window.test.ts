import { describe, it, expect } from 'vitest';
import type { SegmentGrid } from '#lib/ipc/parser.ts';
import {
	numberedRows, rowHeight, columnWidths, columnOffsets, visibleColumns, visibleRows,
	GRID_ROW, GRID_ROW_CODED, GRID_MIN_COLUMN, GRID_MAX_COLUMN,
} from './grid-window';

/** A grid of `rows` OBX with `cols` columns, values `r<row>c<col>`. */
function grid(rows: number, cols: number): SegmentGrid {
	return {
		segment_type: 'OBX',
		segment_name: 'Observation/Result',
		version: '2.5',
		columns: Array.from({ length: cols }, (_, c) => ({ position: c + 1, name: c === 0 ? 'Set ID - OBX' : '', data_type: '' })),
		rows: Array.from({ length: rows }, (_, r) => ({
			segment_idx: r + 3,
			cells: Array.from({ length: cols }, (_, c) => ({ value: `r${r + 1}c${c + 1}`, truncated: false, code_desc: null })),
		})),
	};
}

describe('numberedRows', () => {
	it('numbers rows by their place in the whole grid, also when filtered', () => {
		const g = grid(30, 3);
		expect(numberedRows(g, '').map((r) => r.n)).toEqual(Array.from({ length: 30 }, (_, i) => i + 1));
		const kept = numberedRows(g, 'R2');
		expect(kept.map((r) => r.n)).toEqual([2, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29]);
		expect(kept[0].row).toBe(g.rows[1]);
		expect(numberedRows(null, '')).toEqual([]);
	});

	it('matches code meanings too', () => {
		const g = grid(3, 2);
		g.rows[2].cells[1].code_desc = 'Low';
		expect(numberedRows(g, 'low').map((r) => r.n)).toEqual([3]);
	});

	it('numbers 20,000 rows at once (a lookup per row took seconds)', () => {
		const g = grid(20_000, 2);
		const started = performance.now();
		const rows = numberedRows(g, 'c2');
		expect(performance.now() - started).toBeLessThan(500);
		expect(rows).toHaveLength(20_000);
		expect(rows[19_999].n).toBe(20_000);
	});
});

describe('rowHeight', () => {
	it('is two lines only when a cell shows a code meaning', () => {
		const g = grid(2, 2);
		expect(rowHeight(g)).toBe(GRID_ROW);
		g.rows[1].cells[0].code_desc = 'Normal';
		expect(rowHeight(g)).toBe(GRID_ROW_CODED);
	});
});

describe('columnWidths', () => {
	it('fits the longest value or header, within the limits', () => {
		const g = grid(2, 3);
		g.rows[1].cells[1].value = 'x'.repeat(200);
		const w = columnWidths(g);
		expect(w).toHaveLength(3);
		expect(w[1]).toBe(GRID_MAX_COLUMN);
		expect(w[2]).toBeGreaterThanOrEqual(GRID_MIN_COLUMN);
		// The first column's header names the field: wider than its values.
		expect(w[0]).toBeGreaterThan(w[2]);
	});
});

describe('visibleColumns', () => {
	const offsets = columnOffsets(Array.from({ length: 100_000 }, () => 100));

	it('gives the columns in the strip and a margin around it', () => {
		expect(offsets[100_000]).toBe(10_000_000);
		expect(visibleColumns(offsets, 0, 800, 0)).toEqual({ start: 0, end: 8 });
		expect(visibleColumns(offsets, 150, 800, 0)).toEqual({ start: 1, end: 10 });
		expect(visibleColumns(offsets, 5_000_000, 1000, 200)).toEqual({ start: 49_998, end: 50_012 });
		const last = visibleColumns(offsets, 9_999_500, 1000, 0);
		expect(last).toEqual({ start: 99_995, end: 100_000 });
	});

	it('draws a few dozen of 100,000 columns, not all of them', () => {
		const { start, end } = visibleColumns(offsets, 1_234_567, 1600);
		expect(end - start).toBeLessThan(30);
		expect(start).toBeLessThanOrEqual(12_345);
		expect(end).toBeGreaterThan(12_345 + 16);
	});

	it('copes with no columns and a hidden panel', () => {
		expect(visibleColumns([0], 0, 800)).toEqual({ start: 0, end: 0 });
		const r = visibleColumns(offsets, 0, 0, 0);
		expect(r.end - r.start).toBeLessThanOrEqual(1);
	});
});

describe('visibleRows', () => {
	it('gives the rows in view and the overscan around them', () => {
		expect(visibleRows(20_000, 22, 0, 220, 5)).toEqual({ start: 0, end: 15 });
		expect(visibleRows(20_000, 22, 22 * 1000, 220, 5)).toEqual({ start: 995, end: 1015 });
		expect(visibleRows(20_000, 22, 22 * 19_995, 220, 5)).toEqual({ start: 19_990, end: 20_000 });
	});

	it('stays within the rows when the filter left fewer than the scroll offset', () => {
		expect(visibleRows(3, 22, 22 * 500, 220, 5)).toEqual({ start: 3, end: 3 });
		expect(visibleRows(0, 34, 0, 300)).toEqual({ start: 0, end: 0 });
	});
});
