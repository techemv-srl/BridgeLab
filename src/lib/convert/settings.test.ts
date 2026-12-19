import { describe, it, expect } from 'vitest';
import {
	CONVERT_PREFS, DEFAULT_CONVERT_SETTINGS, convertPreferences, formatOffset, loadConvertSettings, localZone, parseOffset, toConvertOptions,
} from './settings';

const store = (prefs: Record<string, string>) => async (key: string) => prefs[key] ?? null;

describe('Settings → FHIR conversion', () => {
	it('starts from the converter\'s defaults', async () => {
		const s = await loadConvertSettings(store({}));
		expect(s).toEqual(DEFAULT_CONVERT_SETTINGS);
		expect(toConvertOptions(s)).toEqual({
			bundle_type: 'message',
			ids: 'deterministic',
			timezone: 'local',
			include_provenance: true,
			create_service_request: false,
			dg1_context: 'patient',
			embed_source: false,
		});
	});

	it('maps every choice to the option the conversion is asked with', async () => {
		const s = await loadConvertSettings(store({
			convert_bundle_type: 'transaction',
			convert_timezone: '+05:30',
			convert_deterministic_ids: 'false',
			convert_provenance: 'false',
			convert_service_request: 'true',
			convert_dg1_context: 'encounter',
			convert_embed_source: 'true',
		}));
		expect(toConvertOptions(s)).toEqual({
			bundle_type: 'transaction',
			ids: 'random',
			timezone: { offset: 330 },
			include_provenance: false,
			create_service_request: true,
			dg1_context: 'encounter',
			// The original message goes in a document only the Provenance
			// points at: none without it.
			embed_source: false,
		});
		expect(toConvertOptions({ ...s, provenance: true }).embed_source).toBe(true);
		// The choice is kept for when the Provenance is back.
		expect(new Map(convertPreferences(s)).get(CONVERT_PREFS.embedSource)).toBe('true');
	});

	it('ignores stored values it does not know, and a preference that cannot be read', async () => {
		const s = await loadConvertSettings(store({
			convert_bundle_type: 'searchset',
			convert_timezone: 'Europe/Rome',
			convert_provenance: 'maybe',
			convert_dg1_context: 'household',
		}));
		expect(s).toEqual(DEFAULT_CONVERT_SETTINGS);
		const failing = await loadConvertSettings(async () => { throw new Error('web mode'); });
		expect(failing).toEqual(DEFAULT_CONVERT_SETTINGS);
	});

	it('writes each choice as a preference, and a time zone only when valid', () => {
		const prefs = new Map(convertPreferences({ ...DEFAULT_CONVERT_SETTINGS, timezone: '-0500', serviceRequest: true }));
		expect(prefs.get(CONVERT_PREFS.timezone)).toBe('-0500');
		expect(prefs.get(CONVERT_PREFS.serviceRequest)).toBe('true');
		expect(prefs.size).toBe(7);
		const kept = new Map(convertPreferences({ ...DEFAULT_CONVERT_SETTINGS, timezone: '+25:00' }));
		expect(kept.has(CONVERT_PREFS.timezone)).toBe(false);
		expect(kept.size).toBe(6);
	});

	it('reads offsets as the converter does', () => {
		expect(parseOffset('+01:00')).toBe(60);
		expect(parseOffset('-0530')).toBe(-330);
		expect(parseOffset('Z')).toBe(0);
		expect(parseOffset('UTC')).toBe(0);
		expect(parseOffset('+14:00')).toBe(840);
		for (const bad of ['+15:00', '0100', '+1:00', '+01:60', '+14:30', 'local', '']) expect(parseOffset(bad), bad).toBeNull();
		expect(formatOffset(60)).toBe('+01:00');
		expect(formatOffset(-330)).toBe('-05:30');
		expect(formatOffset(0)).toBe('+00:00');
	});

	it('names the computer\'s zone with its offset now', () => {
		const zone = localZone(new Date());
		expect(zone.offset).toMatch(/^UTC[+-]\d{2}:\d{2}$/);
	});
});
