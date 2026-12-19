import { describe, it, expect, afterEach } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import type { ConversionReport } from '#lib/ipc/convert.ts';
import { t, setLocale } from '#lib/i18n/index.ts';
import en from '#lib/i18n/en.json';
import it_ from '#lib/i18n/it.json';
import de from '#lib/i18n/de.json';
import fr from '#lib/i18n/fr.json';
import es from '#lib/i18n/es.json';
import {
	DEFAULT_FILTER, groupRows, locationLabel, mapLine, noteText, reasonText, reportCounts, reportJson, reportRows, reportText, resourceSummary, valuePreview,
	fallbackText,
} from './report';

afterEach(() => setLocale('en'));

const loc = (segment_index: number, segment: string, field = 0, repetition = 0, component = 0, subcomponent = 0) =>
	({ segment_index, segment, field, repetition, component, subcomponent });

/** A report shaped as the converter makes it for an ADT^A03 (converted
 *  with A01's map) with a few values left out. */
function report(): ConversionReport {
	return {
		message_type: 'ADT^A03',
		map: 'ADT_A01',
		version: '2.5',
		notes: [
			{ code: 'map_fallback', severity: 'info', params: { map: 'ADT_A01', message_type: 'ADT^A03' }, message: 'ADT^A03 has no map of its own', location: loc(0, 'MSH') },
			{ code: 'timezone_assumed', severity: 'info', params: { zone: "the computer's local time zone" }, message: 'Times without a time zone…', location: loc(0, 'MSH', 7, 1) },
			{ code: 'resource_dropped', severity: 'warning', params: { resource: 'Coverage', element: 'payor', why: 'Coverage needs payor' }, message: 'Coverage not created', location: loc(3, 'PV1') },
			{ code: 'brand_new_code', severity: 'warning', params: {}, message: 'Something a newer converter says' },
		],
		not_converted: [
			{ location: loc(0, 'MSH', 1, 1), name: 'Field Separator', reason: 'field_not_mapped_by_ig', detail: 'the guide maps nothing from it', value: '|', technical: true },
			{ location: loc(1, 'EVN', 1, 1), name: 'Event Type Code', reason: 'field_not_mapped_by_ig', detail: 'the guide maps nothing from it', value: 'A03', technical: false },
			{ location: loc(2, 'PID', 1, 1), name: 'Set ID - PID', reason: 'field_not_mapped_by_ig', value: '1', technical: true },
			{ location: loc(2, 'PID', 7, 1), name: 'Date/Time of Birth', reason: 'invalid_value', detail: "PID[Patient]:7: '19800230' is not a date", value: '19800230', technical: false },
			{ location: loc(3, 'PV1', 20, 1), name: 'Financial Class', reason: 'required_missing', detail: 'Coverage not created: Coverage needs payor', value: 'SELF', technical: false },
			{ location: loc(4, 'ZPI'), reason: 'segment_not_in_map', value: 'ZPI|1|Secret\nName', technical: false },
		],
		stats: { resources: { Patient: 1, Encounter: 1, Provenance: 2, MessageHeader: 1 }, entries: 5, segments: 5, deduplicated: 0 },
		message: { index: 2, count: 5, line: 10, seg_ordinal: 12, col: 0, prefixed: false, own_delimiters: false },
		guide: { package: 'hl7.fhir.uv.v2mappings', version: '1.0.0' },
	};
}

describe('report rows', () => {
	it('names places as HL7 does', () => {
		expect(locationLabel(loc(2, 'PID', 18, 1))).toBe('PID-18');
		expect(locationLabel(loc(5, 'OBX', 5, 2, 1, 3))).toBe('OBX-5[2].1.3');
		expect(locationLabel(loc(4, 'ZPI'))).toBe('ZPI');
		expect(locationLabel(undefined)).toBe('');
	});

	it('says why in the user\'s language, the converter\'s English for a code it does not know', () => {
		const r = report();
		expect(noteText(r.notes[2], t)).toBe('Coverage was not created: FHIR R4 requires payor in it, and the message gives none.');
		expect(noteText(r.notes[1], t)).toBe(`Times without a time zone (MSH-7 has none either) were read in ${en['conv.localZone']}.`);
		expect(noteText({ ...r.notes[1], params: { zone: 'UTC+01:00' } }, t)).toContain('read in UTC+01:00.');
		expect(noteText(r.notes[3], t)).toBe('Something a newer converter says');
		expect(reasonText('invalid_value', t)).toBe(en['conv.reason.invalid_value']);
		setLocale('it');
		expect(noteText(r.notes[0], t)).toBe('ADT^A03 non ha una mappa propria nella guida: è stato convertito con la mappa ADT_A01.');
	});

	it('hides the technical values unless asked, and filters by kind', () => {
		const r = report();
		const all = reportRows(r, DEFAULT_FILTER, 'segment', t);
		expect(all.some((x) => x.label === 'MSH-1' || x.label === 'PID-1')).toBe(false);
		expect(all).toHaveLength(4 + 4);
		const technical = reportRows(r, { ...DEFAULT_FILTER, technical: true }, 'segment', t);
		expect(technical.map((x) => x.label)).toContain('PID-1');
		const onlyValues = reportRows(r, { notConverted: true, warnings: false, info: false, technical: false }, 'segment', t);
		expect(onlyValues.every((x) => x.kind === 'notConverted')).toBe(true);
		const onlyWarnings = reportRows(r, { notConverted: false, warnings: true, info: false, technical: true }, 'segment', t);
		expect(onlyWarnings.map((x) => x.kind)).toEqual(['warning', 'warning']);
		expect(reportCounts(r)).toEqual({ notConverted: 4, technical: 2, warnings: 2, info: 2 });
	});

	it('groups by segment in the message\'s order, notes about the whole message first', () => {
		const r = report();
		const rows = reportRows(r, DEFAULT_FILTER, 'segment', t);
		const groups = groupRows(rows, 100, r, t);
		expect(groups.map((g) => g.title)).toEqual([
			en['conv.panel.wholeMessage'], 'MSH (segment 1)', 'EVN (segment 2)', 'PID (segment 3)', 'PV1 (segment 4)', 'ZPI (segment 5)',
		]);
		// Within a segment, the note comes before the values.
		expect(groups[4].rows.map((x) => x.kind)).toEqual(['warning', 'notConverted']);
	});

	it('groups by reason: values refused first, unmapped last, then the notes', () => {
		const r = report();
		const groups = groupRows(reportRows(r, DEFAULT_FILTER, 'reason', t), 100, r, t);
		expect(groups.map((g) => g.key)).toEqual([
			'reason:invalid_value', 'reason:required_missing', 'reason:segment_not_in_map', 'reason:field_not_mapped_by_ig', 'notes:warning', 'notes:info',
		]);
		expect(groups[0].title).toBe(en['conv.reason.invalid_value']);
	});

	it('draws a page of rows at a time', () => {
		const r = report();
		r.not_converted = Array.from({ length: 8000 }, (_, i) => ({
			location: loc(i + 1, 'OBX', 3, 1), name: 'Observation Identifier', reason: 'vocab_miss' as const, value: `X${i}`, technical: false,
		}));
		const rows = reportRows(r, DEFAULT_FILTER, 'segment', t);
		expect(rows.length).toBe(8000 + 4);
		const groups = groupRows(rows, 200, r, t);
		expect(groups.reduce((n, g) => n + g.rows.length, 0)).toBe(200);
	});

	it('keeps the message\'s order within a segment, however high a repetition or component', () => {
		const r = report();
		r.notes = [];
		r.not_converted = [
			{ location: loc(2, 'PID', 4, 1), reason: 'field_not_mapped_by_ig', value: 'ALT', technical: false },
			{ location: loc(2, 'PID', 3, 150), reason: 'field_not_mapped_by_ig', value: 'ID150', technical: false },
			{ location: loc(2, 'PID', 3, 2, 120), reason: 'field_not_mapped_by_ig', value: 'C120', technical: false },
			{ location: loc(2, 'PID', 3, 2, 3, 101), reason: 'field_not_mapped_by_ig', value: 'S101', technical: false },
			{ location: loc(2, 'PID', 3, 2, 4), reason: 'field_not_mapped_by_ig', value: 'C4', technical: false },
		];
		for (const by of ['segment', 'reason'] as const) {
			expect(reportRows(r, DEFAULT_FILTER, by, t).map((x) => x.label), by).toEqual(['PID-3[2].3.101', 'PID-3[2].4', 'PID-3[2].120', 'PID-3[150]', 'PID-4']);
		}
	});

	it('titles the groups of thousands of results at once', () => {
		// An ORU of 8,000 OBX, each with OBX-4 and OBX-18 valued and an NTE,
		// and the OBX-1 Set IDs: 16,002 groups, every page titled again.
		const r = report();
		r.notes = [];
		r.not_converted = [];
		for (let i = 0; i < 8000; i++) {
			const obx = 2 + 2 * i;
			r.not_converted.push(
				{ location: loc(obx, 'OBX', 1, 1), reason: 'field_not_mapped_by_ig', value: String(i + 1), technical: true },
				{ location: loc(obx, 'OBX', 4, 1), reason: 'field_not_mapped_by_ig', value: '1', technical: false },
				{ location: loc(obx, 'OBX', 18, 1), reason: 'field_not_mapped_by_ig', value: 'ANALYZER', technical: false },
				{ location: loc(obx + 1, 'NTE', 3, 1), reason: 'field_not_mapped_by_ig', value: 'note', technical: false },
			);
		}
		const rows = reportRows(r, DEFAULT_FILTER, 'segment', t);
		const started = performance.now();
		// Every page the panel draws while scrolling to the end.
		let groups: ReturnType<typeof groupRows> = [];
		for (let limit = 200; limit < rows.length + 200; limit += 200 * 20) groups = groupRows(rows, limit, r, t);
		groups = groupRows(rows, rows.length, r, t);
		expect(performance.now() - started).toBeLessThan(1500);
		expect(groups).toHaveLength(16000);
		expect(groups[groups.length - 1].title).toBe('NTE (segment 16002)');
		expect(groups[groups.length - 2].title).toBe('OBX (segment 16001)');
	});

	it('never sends the user to Settings for a reason no setting decides', () => {
		// The converter gives narrative_policy_off to every row of a case the
		// guide states in words that does not apply, most of them decided
		// by BridgeLab whatever the options (ORC-2 valued, "If system"…).
		for (const [lang, strings] of Object.entries({ en, it: it_, de, fr, es }) as Array<[string, Record<string, string>]>) {
			for (const [key, text] of Object.entries(strings)) {
				if (!key.startsWith('conv.reason.')) continue;
				expect(text, `${lang} ${key}`).not.toContain(strings['settings.title']);
				expect(text, `${lang} ${key}`).not.toContain(strings['settings.conv.title']);
			}
		}
	});

	it('shows a value on one line, shortened, with the detail only when it says more', () => {
		const rows = reportRows(report(), DEFAULT_FILTER, 'segment', t);
		const zpi = rows.find((x) => x.label === 'ZPI')!;
		expect(zpi.preview).toBe('ZPI|1|Secret Name');
		expect(zpi.value).toBe('ZPI|1|Secret\nName');
		expect(rows.find((x) => x.label === 'EVN-1')!.detail).toBe('');
		expect(rows.find((x) => x.label === 'PID-7')!.detail).toContain('19800230');
		expect(valuePreview('x'.repeat(100), 10)).toBe(`${'x'.repeat(9)}…`);
	});
});

describe('report header and output', () => {
	it('says which map, which guide, the fallback and the resources', () => {
		const r = report();
		expect(mapLine(r, t)).toBe('ADT_A01 · IG v2-to-FHIR 1.0.0');
		expect(fallbackText(r, t)).toBe('ADT^A03 has no map of its own in the guide: it was converted with the ADT_A01 map.');
		expect(fallbackText({ ...r, notes: [] }, t)).toBeNull();
		expect(resourceSummary(r)[0]).toEqual({ type: 'Provenance', count: 2 });
	});

	it('exports the report without the Bundle, with what was converted and how', () => {
		const json = JSON.parse(reportJson(report(), { source: 'adt.hl7', options: { bundle_type: 'message' }, validation: { errors: 0, warnings: 1 } }));
		expect(json.bundle_json).toBeUndefined();
		expect(json.message).toEqual({ number: 3, count: 5 });
		expect(json.map).toBe('ADT_A01');
		expect(json.not_converted).toHaveLength(6);
		expect(json.validation).toEqual({ errors: 0, warnings: 1 });
		expect(json.source).toBe('adt.hl7');
	});

	it('copies every row as text, the technical ones too', () => {
		const text = reportText(report(), t, ['ADT_A01 · IG v2-to-FHIR 1.0.0']);
		expect(text.split('\n')[0]).toBe('ADT_A01 · IG v2-to-FHIR 1.0.0');
		expect(text).toContain('- MSH-1 · Field Separator · the guide does not map it = |');
		expect(text).toContain('- PID-7 · Date/Time of Birth · the value is not valid for its FHIR type = 19800230 (PID[Patient]:7');
		expect(text).toContain('! PV1 · Coverage was not created');
	});
});

describe('note codes', () => {
	/** Every note code the converter can give (note("…") and note_at("…")
	 *  calls in src-tauri/src/convert/v2fhir). */
	function converterNoteCodes(): string[] {
		const dir = path.resolve(__dirname, '../../../src-tauri/src/convert/v2fhir');
		const codes = new Set<string>();
		for (const file of fs.readdirSync(dir).filter((f) => f.endsWith('.rs'))) {
			const rs = fs.readFileSync(path.join(dir, file), 'utf8');
			for (const m of rs.matchAll(/\bnote(?:_at)?\(\s*"([a-z_]+)"/g)) codes.add(m[1]);
		}
		return [...codes].sort();
	}

	it('has a sentence for every note the converter gives, in every language', () => {
		const codes = converterNoteCodes();
		expect(codes).toContain('timezone_assumed');
		for (const [lang, table] of Object.entries({ en, it: it_, de, fr, es }) as [string, Record<string, string>][]) {
			for (const code of codes) expect(table[`conv.note.${code}`], `${lang} conv.note.${code}`).toBeTruthy();
		}
	});
});
