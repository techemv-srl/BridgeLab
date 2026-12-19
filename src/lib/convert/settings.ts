// Settings → FHIR conversion: the preferences the user chose, read and
// written like the other preferences, and the options the conversion is
// asked with.

import type { BundleType, ConvertOptions, Dg1Context } from '#lib/ipc/convert.ts';

/** The choices as the Settings dialog shows them. */
export interface ConvertSettings {
	bundleType: BundleType;
	/** `local`, or a fixed offset written `+01:00`. */
	timezone: string;
	deterministicIds: boolean;
	provenance: boolean;
	serviceRequest: boolean;
	dg1Context: Dg1Context;
	embedSource: boolean;
}

/** The converter's defaults: a message Bundle, the same ids for the same
 *  message, times without an offset in the computer's time zone, the
 *  guide's Provenance, no ServiceRequest for a result, a diagnosis about
 *  the patient, the original message left out. */
export const DEFAULT_CONVERT_SETTINGS: ConvertSettings = {
	bundleType: 'message',
	timezone: 'local',
	deterministicIds: true,
	provenance: true,
	serviceRequest: false,
	dg1Context: 'patient',
	embedSource: false,
};

/** The preference each choice is kept in. */
export const CONVERT_PREFS: Record<keyof ConvertSettings, string> = {
	bundleType: 'convert_bundle_type',
	timezone: 'convert_timezone',
	deterministicIds: 'convert_deterministic_ids',
	provenance: 'convert_provenance',
	serviceRequest: 'convert_service_request',
	dg1Context: 'convert_dg1_context',
	embedSource: 'convert_embed_source',
};

const BUNDLE_TYPES: BundleType[] = ['message', 'collection', 'transaction'];
const DG1_CONTEXTS: Dg1Context[] = ['patient', 'encounter', 'episode_of_care'];

/**
 * A fixed offset in minutes east of UTC, from `+01:00`, `-0530`, `Z` or
 * `UTC`; null for anything else. The converter reads the same spellings
 * (TimeZone::parse): from -14:00 to +14:00.
 */
export function parseOffset(text: string): number | null {
	const t = text.trim();
	if (t === 'Z' || t.toUpperCase() === 'UTC') return 0;
	const m = /^([+-])(\d{2}):?(\d{2})$/.exec(t);
	if (!m) return null;
	const h = Number(m[2]);
	const min = Number(m[3]);
	if (h > 14 || min > 59 || (h === 14 && min > 0)) return null;
	return (m[1] === '-' ? -1 : 1) * (h * 60 + min);
}

/** `+01:00` for 60, `-05:30` for -330. */
export function formatOffset(minutes: number): string {
	const sign = minutes < 0 ? '-' : '+';
	const abs = Math.abs(minutes);
	return `${sign}${String(Math.floor(abs / 60)).padStart(2, '0')}:${String(abs % 60).padStart(2, '0')}`;
}

/** The computer's time zone as Settings shows it: its name when the
 *  system gives one, and its offset now ("Europe/Rome, UTC+01:00"). */
export function localZone(now = new Date()): { name: string; offset: string } {
	let name = '';
	try {
		name = Intl.DateTimeFormat().resolvedOptions().timeZone ?? '';
	} catch { /* no Intl time zones: the offset alone */ }
	return { name, offset: `UTC${formatOffset(-now.getTimezoneOffset())}` };
}

/** Whether `text` is a time zone the converter takes: `local` or an offset. */
export function validTimezone(text: string): boolean {
	return text.trim() === 'local' || parseOffset(text) !== null;
}

/** The settings stored as preferences (`get` reads one, null when unset):
 *  an unset or unreadable preference keeps its default. */
export async function loadConvertSettings(get: (key: string) => Promise<string | null>): Promise<ConvertSettings> {
	const s = { ...DEFAULT_CONVERT_SETTINGS };
	const read = async (key: keyof ConvertSettings): Promise<string | null> => {
		try { return await get(CONVERT_PREFS[key]); } catch { return null; }
	};
	const bool = (v: string | null, fallback: boolean) => (v === 'true' ? true : v === 'false' ? false : fallback);
	const bundleType = await read('bundleType');
	if (bundleType && (BUNDLE_TYPES as string[]).includes(bundleType)) s.bundleType = bundleType as BundleType;
	const timezone = await read('timezone');
	if (timezone && validTimezone(timezone)) s.timezone = timezone.trim();
	s.deterministicIds = bool(await read('deterministicIds'), s.deterministicIds);
	s.provenance = bool(await read('provenance'), s.provenance);
	s.serviceRequest = bool(await read('serviceRequest'), s.serviceRequest);
	const dg1 = await read('dg1Context');
	if (dg1 && (DG1_CONTEXTS as string[]).includes(dg1)) s.dg1Context = dg1 as Dg1Context;
	s.embedSource = bool(await read('embedSource'), s.embedSource);
	return s;
}

/** The preferences to write for `s`; a time zone that is neither `local`
 *  nor an offset is left as it was stored. */
export function convertPreferences(s: ConvertSettings): Array<[string, string]> {
	const out: Array<[string, string]> = [
		[CONVERT_PREFS.bundleType, s.bundleType],
		[CONVERT_PREFS.deterministicIds, String(s.deterministicIds)],
		[CONVERT_PREFS.provenance, String(s.provenance)],
		[CONVERT_PREFS.serviceRequest, String(s.serviceRequest)],
		[CONVERT_PREFS.dg1Context, s.dg1Context],
		[CONVERT_PREFS.embedSource, String(s.embedSource)],
	];
	if (validTimezone(s.timezone)) out.splice(1, 0, [CONVERT_PREFS.timezone, s.timezone.trim()]);
	return out;
}

/** The options the conversion is asked with. The original message is
 *  embedded as a document the Provenance points at: without Provenance it
 *  is not, and the options say so. */
export function toConvertOptions(s: ConvertSettings): ConvertOptions {
	const offset = s.timezone.trim() === 'local' ? null : parseOffset(s.timezone);
	return {
		bundle_type: s.bundleType,
		ids: s.deterministicIds ? 'deterministic' : 'random',
		timezone: offset === null ? 'local' : { offset },
		include_provenance: s.provenance,
		create_service_request: s.serviceRequest,
		dg1_context: s.dg1Context,
		embed_source: s.provenance && s.embedSource,
	};
}
