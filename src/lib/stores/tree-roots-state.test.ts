import { afterAll, describe, expect, it } from 'vitest';
import { compileModule } from 'svelte/compiler';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { leanResult } from './messages.svelte';
import type { ParseResult } from '#lib/types/hl7.ts';

/*
 * The tabs are deep $state in the window. Under vitest the stores are
 * compiled for the server, where $state is a plain value, so this compiles
 * a module holding tabs the way the store does, for the window's runtime,
 * and puts a parse result in it as the store does.
 */
const dir = mkdtempSync(join(tmpdir(), 'bl-tabs-state-'));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

async function windowTabs(): Promise<{ tabs: { parseResult: ParseResult | null }[] }> {
	const { js } = compileModule(
		'export class Tabs { tabs = $state([{ parseResult: null }]); }',
		{ generate: 'client', dev: false, filename: 'tabs.svelte.js' },
	);
	const require = createRequire(import.meta.url);
	// The compiled module names the runtime by package; from the temporary
	// folder it is found by its file.
	const code = js.code.replace(/(['"])(svelte\/internal\/[a-z-]+)\1/g, (_, q, spec) => q + pathToFileURL(require.resolve(spec)).href + q);
	const file = join(dir, `tabs-${Math.random().toString(36).slice(2)}.mjs`);
	writeFileSync(file, code);
	const { Tabs } = await import(/* @vite-ignore */ pathToFileURL(file).href);
	return new Tabs();
}

/** The roots of a message of `n` segments, as parse_message gives them. */
function parsed(n: number): ParseResult {
	const tree_roots = Array.from({ length: n }, (_, i) => ({
		id: `seg${i}`, label: `OBX (${i})`, value_preview: `OBX|${i}|NM|GLU^Glucose||5.${i % 10}`,
		node_type: 'segment' as const, depth: 1, has_children: true, is_truncated: false, child_count: 5,
	}));
	return { message_id: 'm1', message_type: 'ORU^R01', format: 'HL7v2', version: '2.5', truncated_text: 'MSH|…', tree_roots, truncation_count: 0, file_size_bytes: 0, segment_count: n } as ParseResult;
}

describe("a parse result's tree roots in a tab", () => {
	// Read through the tab, each root became a proxy with a signal per
	// field: a message of 200,000 segments held the window 2-3 s after
	// every parse, when the tree first read them.
	it('are kept as they came, not proxied one by one', async () => {
		const state = await windowTabs();
		const result = parsed(1000);
		const roots = result.tree_roots;
		state.tabs[0].parseResult = leanResult(result);
		const kept = state.tabs[0].parseResult!.tree_roots;
		expect(kept[0]).toBe(roots[0]);
		expect(kept[999]).toBe(roots[999]);
		expect(Array.isArray(kept)).toBe(true);
		expect(kept.map((r) => r.id).slice(0, 2)).toEqual(['seg0', 'seg1']);
		expect(JSON.parse(JSON.stringify(kept))).toHaveLength(1000);
		// The rest of the result is the tab's state as before.
		expect(state.tabs[0].parseResult!.message_id).toBe('m1');
		expect(state.tabs[0].parseResult!.truncated_text).toBe('');
	});

	it('this runtime does proxy a plain array of them', async () => {
		// The check above means something only if the runtime proxies what
		// it is given as a plain array.
		const state = await windowTabs();
		const result = parsed(2);
		state.tabs[0].parseResult = { ...result };
		expect(state.tabs[0].parseResult!.tree_roots[0]).not.toBe(result.tree_roots[0]);
	});
});
