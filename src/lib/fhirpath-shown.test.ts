import { describe, it, expect } from 'vitest';
import { indentJson } from './fhirpath-shown';

describe('FHIRPath panel values', () => {
	it('lays out a value as JSON.stringify does', () => {
		const values: unknown[] = [
			'a',
			true,
			7,
			null,
			{},
			[],
			{ a: {}, b: [], c: [[]], d: [{}] },
			[1, [2, [3, { x: 'y' }]], { z: [] }],
			{ resourceType: 'Patient', name: [{ family: 'Smith', given: ['Jane', 'A'] }], active: true },
			// Punctuation, quotes and escapes inside strings are left alone.
			{ 'k{,}': 'v: [1, 2], {"q": "\\\\"}', e: 'tab\there\nnew "line"', u: 'àé€😀' },
			['\\', '\\"', '"\\'],
		];
		for (const v of values) {
			const compact = JSON.stringify(v);
			expect(indentJson(compact)).toBe(JSON.stringify(v, null, 2));
		}
	});

	it('keeps every digit the engine wrote', () => {
		// JSON.parse would make these 7.3, 12345678901234567000 and 6.3.
		expect(indentJson('7.30')).toBe('7.30');
		expect(indentJson('12345678901234567890.5')).toBe('12345678901234567890.5');
		expect(indentJson('{"unit":"mg","value":6.30}')).toBe('{\n  "unit": "mg",\n  "value": 6.30\n}');
		expect(indentJson('[6.30,1.5e-3]')).toBe('[\n  6.30,\n  1.5e-3\n]');
	});
});
