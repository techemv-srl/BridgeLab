import { invoke } from '@tauri-apps/api/core';

/** `Bundle.type` of a converted message. */
export type BundleType = 'message' | 'collection' | 'transaction';
/** Where a DG1 (diagnosis) goes: a Condition about the patient, a
 *  diagnosis of the Encounter, or of an EpisodeOfCare. */
export type Dg1Context = 'patient' | 'encounter' | 'episode_of_care';
/** The time zone of times without an offset (when MSH-7 has none either):
 *  the computer's, or a fixed offset in minutes east of UTC. */
export type ConvertTimeZone = 'local' | { offset: number };

/** What `convert_v2_to_fhir` is asked to do differently (Settings → FHIR
 *  conversion). Anything left out takes the converter's default. */
export interface ConvertOptions {
	bundle_type: BundleType;
	ids: 'deterministic' | 'random';
	timezone: ConvertTimeZone;
	include_provenance: boolean;
	create_service_request: boolean;
	dg1_context: Dg1Context;
	embed_source: boolean;
}

/** A place in the HL7 v2 message: numbers from 1 as HL7 writes them (0 =
 *  the whole level), except `segment_index`, from 0. */
export interface ReportLocation {
	segment_index: number;
	segment: string;
	field: number;
	repetition: number;
	component: number;
	subcomponent: number;
}

export type NoteSeverity = 'info' | 'warning' | 'error';

/** Something the user should know about the conversion. `code` names the
 *  sentence (conv.note.<code>), `params` fill it; `message` is English. */
export interface ConversionNote {
	code: string;
	severity: NoteSeverity;
	params: Record<string, string>;
	message: string;
	location?: ReportLocation;
}

export type NotConvertedReason =
	| 'segment_not_in_map' | 'field_not_mapped_by_ig' | 'ig_extension_undefined' | 'dropped_by_quality'
	| 'condition_false' | 'narrative_policy_off' | 'vocab_miss' | 'invalid_value' | 'required_missing'
	| 'hl7_null' | 'single_value_taken';

/** A valued element of the message that is not in the Bundle. `value` is
 *  the message's own: patient data, shown in the app only. */
export interface NotConverted {
	location: ReportLocation;
	/** The field's name in the catalogue of the message's version. */
	name?: string;
	reason: NotConvertedReason;
	/** Why, in English: the guide's condition, the value refused. */
	detail?: string;
	value: string;
	/** Set IDs and the delimiter fields, hidden unless asked for. */
	technical: boolean;
}

export interface ConversionStats {
	resources: Record<string, number>;
	entries: number;
	segments: number;
	deduplicated: number;
}

/** A structure the converter has a map for, and the events that use it. */
export interface SupportedMessage {
	structure: string;
	events: string[];
}

/** The report of a conversion: everything but the Bundle. */
export interface ConversionReport {
	message_type: string;
	map: string;
	version: string;
	notes: ConversionNote[];
	not_converted: NotConverted[];
	stats: ConversionStats;
	/** Which message of the text: from 0, of `count`, as the message list
	 *  numbers them; its MSH's line, the column of its `M` there (past a
	 *  log prefix or an MLLP byte), and its segment number in the text
	 *  parsed whole. Where that parse reads it otherwise than alone:
	 *  `prefixed`, its MSH line starts with a log prefix (a segment of
	 *  another type there); `own_delimiters`, it declares other delimiters
	 *  than the text's first header, which split every line there. */
	message: { index: number; count: number; line: number; seg_ordinal: number; col: number; prefixed: boolean; own_delimiters: boolean };
	guide: { package: string; version: string };
}

export interface ConversionResult extends ConversionReport {
	/** The Bundle, pretty-printed. */
	bundle_json: string;
}

/** Why a message was not converted (see convert.rs). `upgrade_required`
 *  carries the usual UPGRADE_REQUIRED text in `message`. */
export interface ConvertRefusal {
	code: 'upgrade_required' | 'not_found' | 'not_hl7' | 'no_such_message' | 'unsupported' | 'charset' | 'failed' | string;
	params: Record<string, string>;
	supported?: SupportedMessage[];
	message: string;
}

/**
 * Convert message `messageIndex` (from 0, as the message list counts the
 * messages of the text) of the HL7 v2 text parsed as `messageId` into a
 * FHIR R4 Bundle (Pro). `charset` is the one the tab's file was decoded
 * with, when known (see decodedAs): a file read through a UTF-16
 * byte-order mark holds its message exactly, whatever MSH-18 declares.
 * Rejects with a ConvertRefusal.
 */
export async function convertV2ToFhir(messageId: string, messageIndex: number, options: ConvertOptions, charset: string | null): Promise<ConversionResult> {
	return invoke('convert_v2_to_fhir', { messageId, messageIndex, options, charset });
}

/** The refusal an IPC error carries, or null for any other error. */
export function asConvertRefusal(e: unknown): ConvertRefusal | null {
	if (e && typeof e === 'object' && typeof (e as ConvertRefusal).code === 'string' && typeof (e as ConvertRefusal).message === 'string') {
		const r = e as ConvertRefusal;
		return { ...r, params: r.params ?? {} };
	}
	return null;
}
