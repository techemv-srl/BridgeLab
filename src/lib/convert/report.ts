// The Conversion panel's report: which rows it shows, in which groups, in
// what words, and the report as text and JSON for Copy and Export.
//
// The report holds the message's own values (patient data): fine in the
// app, which is local, and in a file the user chooses to write. It is never
// logged or sent anywhere.

import type { ConversionNote, ConversionReport, NotConverted, NotConvertedReason, ReportLocation } from '#lib/ipc/convert.ts';

type Translate = (key: string, params?: Record<string, string | number>) => string;

/** Rows drawn at a time: an ORU of thousands of results has thousands of
 *  rows, drawn as the end of the list comes into view. */
export const REPORT_PAGE = 200;

/** The longest value shown in a row; the rest is in its tooltip. */
const PREVIEW_MAX = 80;

/** Which rows show: values not converted, warnings (and errors), notes,
 *  and the technical values (Set IDs, MSH-1, MSH-2) nobody expects in FHIR. */
export interface ReportFilter {
	notConverted: boolean;
	warnings: boolean;
	info: boolean;
	technical: boolean;
}

export const DEFAULT_FILTER: ReportFilter = { notConverted: true, warnings: true, info: true, technical: false };

export type GroupBy = 'segment' | 'reason';

/** One row of the panel. */
export interface ReportRow {
	key: string;
	kind: 'notConverted' | 'warning' | 'info' | 'error';
	location: ReportLocation | null;
	/** `PID-18`, `OBX-5[2].1`; empty for a note about the whole message. */
	label: string;
	/** The field's name, when the catalogue has it. */
	name: string;
	/** What happened, in the user's language. */
	text: string;
	/** More, in English, from the converter (the guide's condition, the
	 *  value refused): only when it says more than `text`. */
	detail: string;
	/** The value as the message has it, shortened; `value` whole. */
	preview: string;
	value: string;
	/** The group it goes in (see groupRows). */
	group: string;
}

/** A group of rows: its title and the rows of it that are drawn. */
export interface ReportGroup {
	key: string;
	title: string;
	rows: ReportRow[];
}

/** `PID-3[2].4.1`, as HL7 names a place (and as the converter does). */
export function locationLabel(loc: ReportLocation | null | undefined): string {
	if (!loc) return '';
	let s = loc.segment;
	if (loc.field) {
		s += `-${loc.field}`;
		if (loc.repetition > 1) s += `[${loc.repetition}]`;
		if (loc.component) {
			s += `.${loc.component}`;
			if (loc.subcomponent) s += `.${loc.subcomponent}`;
		}
	}
	return s;
}

/** A note in the user's language: conv.note.<code> with its parameters,
 *  or the converter's English when a newer converter has a code this
 *  frontend does not know. */
export function noteText(note: ConversionNote, tr: Translate): string {
	const key = `conv.note.${note.code}`;
	// The converter names a fixed zone `UTC+01:00`, the computer's in words.
	const params = note.code === 'timezone_assumed' && !/^UTC[+-]/.test(note.params.zone ?? '')
		? { ...note.params, zone: tr('conv.localZone') }
		: note.params;
	const text = tr(key, params);
	return text === key ? note.message : text;
}

/** Why a value is not in the Bundle, in the user's language. */
export function reasonText(reason: NotConvertedReason | string, tr: Translate): string {
	const key = `conv.reason.${reason}`;
	const text = tr(key);
	return text === key ? reason : text;
}

/** The converter's details that only repeat what the reason says. */
const PLAIN_DETAILS = ['the guide maps nothing from it', 'the HL7 null "": nothing to convert'];

/** A value on one line, shortened to `max` characters. */
export function valuePreview(value: string, max = PREVIEW_MAX): string {
	const flat = value.replace(/[\r\n\t]+/g, ' ');
	return flat.length > max ? `${flat.slice(0, max - 1)}…` : flat;
}

/** Counts for the filter buttons: the technical values apart. */
export function reportCounts(report: ConversionReport): { notConverted: number; technical: number; warnings: number; info: number } {
	let technical = 0;
	for (const n of report.not_converted) if (n.technical) technical++;
	let warnings = 0;
	let info = 0;
	for (const n of report.notes) {
		if (n.severity === 'info') info++;
		else warnings++;
	}
	return { notConverted: report.not_converted.length - technical, technical, warnings, info };
}

function segmentGroup(loc: ReportLocation | null | undefined): string {
	return loc ? `seg:${loc.segment_index}` : 'seg:none';
}

function notConvertedRow(n: NotConverted, i: number, tr: Translate, by: GroupBy): ReportRow {
	const detail = n.detail && !PLAIN_DETAILS.includes(n.detail) ? n.detail : '';
	return {
		key: `n${i}`,
		kind: 'notConverted',
		location: n.location,
		label: locationLabel(n.location),
		name: n.name ?? '',
		text: reasonText(n.reason, tr),
		detail,
		preview: valuePreview(n.value),
		value: n.value,
		group: by === 'segment' ? segmentGroup(n.location) : `reason:${n.reason}`,
	};
}

function noteRow(n: ConversionNote, i: number, tr: Translate, by: GroupBy): ReportRow {
	const kind = n.severity === 'info' ? 'info' : n.severity === 'error' ? 'error' : 'warning';
	return {
		key: `m${i}`,
		kind,
		location: n.location ?? null,
		label: locationLabel(n.location),
		name: '',
		text: noteText(n, tr),
		detail: '',
		preview: '',
		value: '',
		group: by === 'segment' ? segmentGroup(n.location) : kind === 'info' ? 'notes:info' : 'notes:warning',
	};
}

/**
 * The rows `filter` lets through, grouped: by segment (in the message's
 * order; notes about the whole message first), or by reason (values not
 * converted by why, then warnings, then notes). Within a group the notes
 * come before the values, each in the message's order.
 */
export function reportRows(report: ConversionReport, filter: ReportFilter, by: GroupBy, tr: Translate): ReportRow[] {
	const rows: ReportRow[] = [];
	report.notes.forEach((n, i) => {
		const info = n.severity === 'info';
		if ((info && filter.info) || (!info && filter.warnings)) rows.push(noteRow(n, i, tr, by));
	});
	if (filter.notConverted) {
		report.not_converted.forEach((n, i) => {
			if (!n.technical || filter.technical) rows.push(notConvertedRow(n, i, tr, by));
		});
	}
	// The place within a segment: field, repetition, component and
	// subcomponent, compared in that order (-1 for none).
	const order = (r: ReportRow): number[] => {
		const seg = r.location?.segment_index ?? -1;
		const loc = r.location;
		const pos = loc ? [loc.field, loc.repetition, loc.component, loc.subcomponent] : [-1, -1, -1, -1];
		if (by === 'segment') return [seg, r.kind === 'notConverted' ? 1 : 0, ...pos];
		const groupRank = r.kind === 'notConverted' ? REASON_ORDER.indexOf(r.group.slice('reason:'.length) as NotConvertedReason) : r.kind === 'info' ? 101 : 100;
		return [groupRank, seg, ...pos];
	};
	const keyed = rows.map((r, i) => ({ r, k: order(r), i }));
	keyed.sort((a, b) => {
		for (let j = 0; j < a.k.length; j++) {
			const d = a.k[j] - b.k[j];
			if (d) return d;
		}
		return a.i - b.i;
	});
	return keyed.map((x) => x.r);
}

/** The reasons in the order their groups show: what was tried and
 *  refused first, what the guide simply does not map last. */
const REASON_ORDER: NotConvertedReason[] = [
	'invalid_value', 'vocab_miss', 'required_missing', 'single_value_taken', 'dropped_by_quality', 'ig_extension_undefined',
	'narrative_policy_off', 'condition_false', 'hl7_null', 'segment_not_in_map', 'field_not_mapped_by_ig',
];

/** Each report's segment types by segment number, made once: the panel
 *  titles its groups again with every page it draws, and an ORU of
 *  thousands of results has thousands of groups. */
const segmentTypes = new WeakMap<ConversionReport, Map<number, string>>();

function segmentTypeOf(report: ConversionReport, index: number): string {
	let types = segmentTypes.get(report);
	if (!types) {
		types = new Map();
		for (const n of report.not_converted) if (!types.has(n.location.segment_index)) types.set(n.location.segment_index, n.location.segment);
		for (const n of report.notes) if (n.location && !types.has(n.location.segment_index)) types.set(n.location.segment_index, n.location.segment);
		segmentTypes.set(report, types);
	}
	return types.get(index) ?? '';
}

/** The title of group `key` (see ReportRow.group). */
export function groupTitle(key: string, report: ConversionReport, tr: Translate): string {
	if (key === 'seg:none') return tr('conv.panel.wholeMessage');
	if (key.startsWith('seg:')) {
		const index = Number(key.slice(4));
		return tr('conv.panel.segmentGroup', { segment: segmentTypeOf(report, index), number: index + 1 });
	}
	if (key === 'notes:warning') return tr('conv.panel.warnings');
	if (key === 'notes:info') return tr('conv.panel.info');
	return reasonText(key.slice('reason:'.length), tr);
}

/** The first `limit` rows, in groups (consecutive rows of one group). */
export function groupRows(rows: ReportRow[], limit: number, report: ConversionReport, tr: Translate): ReportGroup[] {
	const groups: ReportGroup[] = [];
	for (const r of rows.slice(0, limit)) {
		const last = groups[groups.length - 1];
		if (last && last.key === r.group) last.rows.push(r);
		else groups.push({ key: r.group, title: groupTitle(r.group, report, tr), rows: [r] });
	}
	return groups;
}

/**
 * The header's resources: "Observation 12 · Patient 1…", by count then
 * name.
 */
export function resourceSummary(report: ConversionReport): Array<{ type: string; count: number }> {
	return Object.entries(report.stats.resources)
		.map(([type, count]) => ({ type, count }))
		.sort((a, b) => b.count - a.count || a.type.localeCompare(b.type));
}

/** The map and the guide: "ORU_R01 · IG v2-to-FHIR 1.0.0". */
export function mapLine(report: ConversionReport, tr: Translate): string {
	return tr('conv.panel.mapLine', { map: report.map, version: report.guide.version });
}

/** The fallback note, when the map is not the message's own (A03 with
 *  A01's): its sentence, or null. */
export function fallbackText(report: ConversionReport, tr: Translate): string | null {
	const note = report.notes.find((n) => n.code === 'map_fallback');
	return note ? noteText(note, tr) : null;
}

/**
 * The report as a JSON file: the conversion's report as the converter made
 * it (codes, parameters, English messages, positions and values), the
 * Bundle left out, with what was converted and how.
 */
export function reportJson(report: ConversionReport, extra: { source: string; options: unknown; validation?: unknown }): string {
	return `${JSON.stringify({
		source: extra.source,
		message_type: report.message_type,
		map: report.map,
		version: report.version,
		guide: report.guide,
		message: { number: report.message.index + 1, count: report.message.count },
		options: extra.options,
		stats: report.stats,
		...(extra.validation ? { validation: extra.validation } : {}),
		notes: report.notes,
		not_converted: report.not_converted,
	}, null, 2)}\n`;
}

/** The report as text, one line per row, in the user's language: what
 *  Copy report puts on the clipboard. Every row, the technical ones too. */
export function reportText(report: ConversionReport, tr: Translate, header: string[]): string {
	const all: ReportFilter = { notConverted: true, warnings: true, info: true, technical: true };
	const lines = [...header, ''];
	for (const r of reportRows(report, all, 'segment', tr)) {
		const parts = [r.label || tr('conv.panel.wholeMessage'), r.name, r.text].filter(Boolean);
		let line = `${r.kind === 'notConverted' ? '-' : r.kind === 'info' ? 'i' : '!'} ${parts.join(' · ')}`;
		if (r.value) line += ` = ${valuePreview(r.value, 200)}`;
		if (r.detail) line += ` (${r.detail})`;
		lines.push(line);
	}
	return `${lines.join('\n')}\n`;
}
