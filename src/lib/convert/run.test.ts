import { describe, it, expect, vi } from 'vitest';
import type { ParseResult } from '#lib/types/hl7.ts';
import type { ConversionResult } from '#lib/ipc/convert.ts';
import { t } from '#lib/i18n/index.ts';
import { convertToFhir, convertedLabel, reportOf, type ConvertDeps } from './run';
import { hashText, type ConversionMeta } from './flow';
import { DEFAULT_CONVERT_SETTINGS } from './settings';

function parse(over: Partial<ParseResult> = {}): ParseResult {
	return {
		message_id: 'm-fresh', message_type: 'ORU^R01', format: 'HL7v2', version: '2.5.1', truncated_text: '', tree_roots: [],
		truncation_count: 0, file_size_bytes: 0, segment_count: 4, ...over,
	} as ParseResult;
}

function converted(over: Partial<ConversionResult> = {}): ConversionResult {
	return {
		bundle_json: '{\n  "resourceType": "Bundle"\n}\n',
		message_type: 'ORU^R01', map: 'ORU_R01', version: '2.5.1', notes: [],
		not_converted: [{ location: { segment_index: 1, segment: 'PID', field: 18, repetition: 1, component: 0, subcomponent: 0 }, name: 'Patient Account Number', reason: 'field_not_mapped_by_ig', value: 'ACC1', technical: false }],
		stats: { resources: { Patient: 1 }, entries: 1, segments: 4, deduplicated: 0 },
		message: { index: 0, count: 1, line: 0, seg_ordinal: 0, col: 0, prefixed: false, own_delimiters: false },
		guide: { package: 'hl7.fhir.uv.v2mappings', version: '1.0.0' },
		...over,
	};
}

/** The app around the flow, recording what it is asked, in order. */
function app(opts: {
	content?: string; cursorLine?: number; result?: ParseResult | null; map?: { starts: number[]; ends: number[] };
	convert?: ConvertDeps['convert']; upgrade?: boolean; charset?: string | null; message?: Partial<ConversionResult['message']>;
} = {}) {
	const calls: string[] = [];
	const opened: Array<{ bundle: string; label: string; meta: ConversionMeta }> = [];
	const warned: Array<{ message: string; details?: string }> = [];
	const content = opts.content ?? 'MSH|^~\\&|LAB\rPID|1\r';
	const deps: ConvertDeps = {
		flush: () => { calls.push('flush'); },
		target: async () => {
			calls.push('target');
			return opts.result === null ? null : { tabId: 'tab-1', result: opts.result ?? parse() };
		},
		tab: (id) => (id === 'tab-1' ? { id, content, cursorLine: opts.cursorLine ?? 1, charset: opts.charset ?? null } : undefined),
		lineMap: vi.fn(async (listId: string) => {
			calls.push(`lineMap:${listId}`);
			return opts.map ?? { starts: [0], ends: [0] };
		}),
		settings: async () => ({ ...DEFAULT_CONVERT_SETTINGS, serviceRequest: true, timezone: '+01:00' }),
		convert: vi.fn(opts.convert ?? (async (messageId: string, index: number) => {
			calls.push(`convert:${messageId}:${index}`);
			return converted({ message: { index, count: 3, line: 5, seg_ordinal: 6, col: 0, prefixed: false, own_delimiters: false, ...opts.message } });
		})),
		upgrade: vi.fn(async (err: unknown) => opts.upgrade ?? /UPGRADE_REQUIRED:/.test(String(err))),
		warn: async (message, details) => { warned.push({ message, details }); },
		open: async (bundle, label, meta) => { calls.push('open'); opened.push({ bundle, label, meta }); },
		tr: t,
	};
	return { deps, calls, opened, warned, content };
}

const list = (count: number, mode: 'whole' | 'current') => ({ id: 'L-new', count, envelopes: 0, text_rows: 0, has_log: false, mode });

describe('Tools → Convert to FHIR R4', () => {
	it('hands the waiting keys over and parses the text afresh before anything is read', async () => {
		const a = app();
		expect(await convertToFhir(a.deps)).toBe('done');
		expect(a.calls).toEqual(['flush', 'target', 'convert:m-fresh:0', 'open']);
	});

	it('a text read whole: the message at the caret, found in the fresh parse\'s list', async () => {
		// Three messages: lines 0-3, 5-8, 10-12; the caret on line 7 (from 1).
		const a = app({ cursorLine: 7, result: parse({ list: list(3, 'whole') }), map: { starts: [0, 5, 10], ends: [3, 8, 12] } });
		expect(await convertToFhir(a.deps)).toBe('done');
		// The list of the parse just made, never the tab's older one.
		expect(a.calls).toEqual(['flush', 'target', 'lineMap:L-new', 'convert:m-fresh:1', 'open']);
		const { meta } = a.opened[0];
		expect(meta.messageIndex).toBe(1);
		expect(meta.messageCount).toBe(3);
		expect(meta.oneAtATime).toBe(false);
		// The message's MSH is segment 6 of the text parsed whole.
		expect(meta.segmentBase).toBe(6);
	});

	it('a text read whole: a message its whole reading reads otherwise is found in the editor as it reads alone', async () => {
		const a = app({
			cursorLine: 7, result: parse({ list: list(3, 'whole') }), map: { starts: [0, 5, 10], ends: [3, 8, 12] },
			message: { col: 23, prefixed: true, own_delimiters: true },
		});
		await convertToFhir(a.deps);
		expect(a.opened[0].meta).toMatchObject({ segmentBase: 6, messageCol: 23, prefixed: true, ownDelimiters: true });
	});

	it('gives the converter the charset the tab\'s file was decoded with', async () => {
		const a = app({ charset: 'UTF-16LE' });
		await convertToFhir(a.deps);
		expect(a.deps.convert).toHaveBeenCalledWith('m-fresh', 0, expect.anything(), 'UTF-16LE');
		const pasted = app();
		await convertToFhir(pasted.deps);
		expect(pasted.deps.convert).toHaveBeenCalledWith('m-fresh', 0, expect.anything(), null);
	});

	it('a text read whole with the caret between messages converts nothing, and says so', async () => {
		const a = app({ cursorLine: 5, result: parse({ list: list(3, 'whole') }), map: { starts: [0, 5, 10], ends: [3, 8, 12] } });
		expect(await convertToFhir(a.deps)).toBe('refused');
		expect(a.deps.convert).not.toHaveBeenCalled();
		expect(a.warned[0].message).toBe(t('conv.caretBetween'));
	});

	it('a text read one message at a time: its current message, alone', async () => {
		const focus = { index: 41, line: 400, last_line: 404, col: 0, segment_lines: [0, 1, 2, 3, 4] };
		const a = app({ cursorLine: 402, result: parse({ list: list(120, 'current'), focus }) });
		expect(await convertToFhir(a.deps)).toBe('done');
		expect(a.calls).toEqual(['flush', 'target', 'convert:m-fresh:0', 'open']);
		const { meta } = a.opened[0];
		expect([meta.messageIndex, meta.messageCount, meta.oneAtATime, meta.segmentBase]).toEqual([41, 120, true, 0]);
		// The current message is the tree's: no other reading to follow.
		expect([meta.messageCol, meta.prefixed, meta.ownDelimiters]).toEqual([0, false, false]);
		// The report numbers the message as the user sees it.
		expect(meta.report.value.message).toMatchObject({ index: 41, count: 120 });
	});

	it('opens the Bundle in a new tab named after the message, with the metadata of its conversion', async () => {
		const a = app();
		await convertToFhir(a.deps);
		const { bundle, label, meta } = a.opened[0];
		expect(bundle).toBe(converted().bundle_json);
		expect(label).toBe('ORU^R01 → FHIR');
		expect(meta.sourceTabId).toBe('tab-1');
		expect(meta.sourceHash).toBe(hashText(a.content));
		expect('bundle_json' in meta.report.value).toBe(false);
		expect(meta.report.value.not_converted[0].value).toBe('ACC1');
		expect(meta.options).toMatchObject({ create_service_request: true, timezone: { offset: 60 } });
	});

	it('asks with the options of Settings → FHIR conversion', async () => {
		const a = app();
		await convertToFhir(a.deps);
		expect(a.deps.convert).toHaveBeenCalledWith('m-fresh', 0, expect.objectContaining({
			bundle_type: 'message', ids: 'deterministic', create_service_request: true, timezone: { offset: 60 },
		}), null);
	});

	it('Community: the upgrade dialog, and no tab', async () => {
		const refusal = { code: 'upgrade_required', params: {}, message: 'UPGRADE_REQUIRED:v2_to_fhir:Professional:This feature requires the Professional edition.' };
		const a = app({ convert: async () => { throw refusal; } });
		expect(await convertToFhir(a.deps)).toBe('refused');
		expect(a.deps.upgrade).toHaveBeenCalledWith(refusal.message);
		expect(a.opened).toHaveLength(0);
		expect(a.warned).toHaveLength(0);
	});

	it('an unsupported message: a dialog listing the supported ones', async () => {
		const refusal = {
			code: 'unsupported', params: { type: 'DFT^P03', structure: 'DFT_P03' }, message: 'no map',
			supported: [{ structure: 'ADT_A01', events: ['ADT^A01', 'ADT^A04'] }, { structure: 'ORU_R01', events: ['ORU^R01'] }],
		};
		const a = app({ convert: async () => { throw refusal; } });
		expect(await convertToFhir(a.deps)).toBe('refused');
		expect(a.warned[0].message).toContain('DFT^P03');
		expect(a.warned[0].details).toBe('ADT_A01: ADT^A01, ADT^A04\nORU_R01: ORU^R01');
		expect(a.opened).toHaveLength(0);
	});

	it('nothing to convert (empty, FHIR, not HL7): the tool target has said why', async () => {
		const a = app({ result: null });
		expect(await convertToFhir(a.deps)).toBe('cancelled');
		expect(a.deps.convert).not.toHaveBeenCalled();
		expect(a.warned).toHaveLength(0);
	});

	it('an unexpected error is reported with its text', async () => {
		const a = app({ convert: async () => { throw new Error('IPC down'); } });
		expect(await convertToFhir(a.deps)).toBe('refused');
		expect(a.warned[0]).toEqual({ message: t('conv.failed'), details: 'Error: IPC down' });
	});

	it('keeps the report without the Bundle, and names a tab without a type', () => {
		const r = reportOf(converted(), 2, 5);
		expect('bundle_json' in r).toBe(false);
		expect(r.message).toEqual({ index: 2, count: 5, line: 0, seg_ordinal: 0, col: 0, prefixed: false, own_delimiters: false });
		expect(convertedLabel('  ', t)).toBe('? → FHIR');
	});
});
