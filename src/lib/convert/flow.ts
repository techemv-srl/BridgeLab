// Tools → Convert to FHIR R4: which message of a tab is converted, what the
// new tab keeps of the conversion, and whether its source can still be
// shown.

import type { ParseResult } from '#lib/types/hl7.ts';
import type { ConversionReport, ConvertOptions, ConvertRefusal, ReportLocation, SupportedMessage } from '#lib/ipc/convert.ts';
import { messageAtLine } from '#lib/hl7/message-list.ts';
import { frameFieldRange, frameLineOfSegment, frameSeparators, type FieldTarget, type MessageFrame } from '#lib/hl7/segment-lines.ts';

type Translate = (key: string, params?: Record<string, string | number>) => string;

/**
 * The report as a tab keeps it: in a class instance, which Svelte's state
 * leaves as it is (it makes plain objects and arrays deeply reactive, not
 * instances). A report is only ever replaced, never edited, and the rows
 * of an ORU of thousands of results read through proxies slowed every
 * filter and redraw of the panel.
 */
export class ReportRef {
	constructor(readonly value: ConversionReport) {}
}

/**
 * What a converted tab keeps of its conversion, in memory only: after a
 * restart it is an ordinary FHIR tab. The report holds the message's
 * values (patient data).
 */
export interface ConversionMeta {
	/** The tab the message was converted from. */
	sourceTabId: string;
	/** Its text then (see hashText): a source changed since cannot be
	 *  navigated, its positions would point elsewhere. */
	sourceHash: string;
	report: ReportRef;
	/** Which message of the source text (from 0), of how many, as the
	 *  message list numbers them. */
	messageIndex: number;
	messageCount: number;
	/** The source text is read one message at a time: navigating makes
	 *  `messageIndex` the current message. Otherwise the text is read
	 *  whole, and the message's segments follow `segmentBase`, its MSH's
	 *  segment number. */
	oneAtATime: boolean;
	segmentBase: number;
	/** Read whole: where the `M` of the message's MSH is on its line (past
	 *  a log prefix or an MLLP byte), and where the text read whole reads
	 *  the message otherwise than alone: its MSH line starts with a log
	 *  prefix, or it declares delimiters of its own (see readsOtherwise). */
	messageCol: number;
	prefixed: boolean;
	ownDelimiters: boolean;
	/** The options it was converted with. */
	options: ConvertOptions;
}

/** The message a conversion works on: `index` of the text the tool parsed
 *  (the stored message), and the one the user sees, `shown` of `count`. */
export interface MessagePick {
	index: number;
	shown: number;
	count: number;
	oneAtATime: boolean;
}

/**
 * The message of a tab to convert, from the tool's fresh parse of its
 * text (`result`) and the editor's caret (`caretLine`, from 1):
 * - a text read one message at a time: the parse is of its current
 *   message alone (the one at the caret, made current first);
 * - a text of several messages read whole: the message the caret is in,
 *   found with the line map of the parse's list (`map`), as the status bar
 *   finds it. Before the first message (a batch's header lines) it is
 *   the first, after the last (the empty line a paste leaves) the last:
 *   the only one on that side. Null when the caret is on a line between
 *   two messages (or the map could not be read), and nothing is
 *   converted;
 * - one message: that one.
 */
export function messageToConvert(
	result: Pick<ParseResult, 'focus' | 'list'>,
	caretLine: number,
	map: { starts: ArrayLike<number>; ends: ArrayLike<number> } | null,
): MessagePick | null {
	if (result.focus) {
		return { index: 0, shown: result.focus.index, count: result.list?.count ?? 1, oneAtATime: true };
	}
	if (result.list && result.list.count > 1) {
		if (!map || map.starts.length === 0) return null;
		const line = caretLine - 1;
		const last = map.starts.length - 1;
		const at = line < map.starts[0] ? 0 : line > map.ends[last] ? last : messageAtLine(map.starts, map.ends, line);
		return at === null ? null : { index: at, shown: at, count: result.list.count, oneAtATime: false };
	}
	return { index: 0, shown: 0, count: 1, oneAtATime: false };
}

/** A hash of a text, to tell later whether it changed (53 bits, cyrb53,
 *  with the length): never sent or stored anywhere. */
export function hashText(text: string): string {
	let h1 = 0xdeadbeef;
	let h2 = 0x41c6ce57;
	for (let i = 0; i < text.length; i++) {
		const c = text.charCodeAt(i);
		h1 = Math.imul(h1 ^ c, 2654435761);
		h2 = Math.imul(h2 ^ c, 1597334677);
	}
	h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
	h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
	return `${text.length}:${(4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(36)}`;
}

/** Each source tab's text last hashed, and its hash: the panel asks again
 *  at every redraw, and a source of megabytes is hashed once per version.
 *  Kept with the tab: a closed tab's text goes with it, never held here. */
const hashes = new WeakMap<object, { text: string; hash: string }>();

function cachedHash(tab: { content: string }): string {
	const known = hashes.get(tab);
	if (known && known.text === tab.content) return known.hash;
	const hash = hashText(tab.content);
	hashes.set(tab, { text: tab.content, hash });
	return hash;
}

/** Whether the source of a conversion can be shown: `closed`, `changed`
 *  (its text, or edits the editor has not handed over yet), or `ok`. */
export function sourceState(
	meta: Pick<ConversionMeta, 'sourceTabId' | 'sourceHash'>,
	tabs: ReadonlyArray<{ id: string; content: string; textPending?: boolean; contentPending?: boolean }>,
): 'ok' | 'changed' | 'closed' {
	const tab = tabs.find((x) => x.id === meta.sourceTabId);
	if (!tab) return 'closed';
	if (tab.textPending || tab.contentPending) return 'changed';
	return cachedHash(tab) === meta.sourceHash ? 'ok' : 'changed';
}

/** Where a report row points in the source's tree and editor: the segment
 *  of the message as the tab reads it, and the field, repetition and
 *  component (null when the row is about the whole segment or field). */
export function sourceTarget(meta: Pick<ConversionMeta, 'oneAtATime' | 'segmentBase'>, loc: ReportLocation): { segmentIdx: number; target: FieldTarget } {
	return {
		segmentIdx: (meta.oneAtATime ? 0 : meta.segmentBase) + loc.segment_index,
		target: {
			field: loc.field,
			repetition: loc.field && loc.repetition ? loc.repetition : null,
			component: loc.field && loc.component ? loc.component : null,
		},
	};
}

/**
 * Whether the source's tree reads a row's segment otherwise than the
 * message alone does, numbering its fields otherwise: in a text read
 * whole, every segment of a message that declares delimiters of its own,
 * and the MSH of one whose line starts with a log prefix. Such a row is
 * found in the editor with the message's own reading (ownFieldRange).
 */
export function readsOtherwise(meta: Pick<ConversionMeta, 'oneAtATime' | 'prefixed' | 'ownDelimiters'>, loc: ReportLocation): boolean {
	return !meta.oneAtATime && (meta.ownDelimiters || (meta.prefixed && loc.segment_index === 0));
}

/**
 * Where a row is in the source's editor when the tree reads its segment
 * otherwise than the message alone does (see readsOtherwise): its line,
 * found as the tree finds its segment (`frame`: the whole text's, `line`:
 * the editor's line), and the field on it as the message reads alone,
 * past the log prefix on its MSH line and with the delimiters it
 * declares. Null when the line is not in the text.
 */
export function ownFieldRange(
	meta: Pick<ConversionMeta, 'segmentBase' | 'messageCol'>,
	loc: ReportLocation,
	frame: MessageFrame,
	line: (i: number) => string,
): { line: number; column: number; length: number } | null {
	const header = frameLineOfSegment(frame, meta.segmentBase);
	const at = frameLineOfSegment(frame, meta.segmentBase + loc.segment_index);
	if (header === null || at === null) return null;
	const own: MessageFrame = { line: header, col: meta.messageCol, segmentLines: [] };
	const { target } = sourceTarget({ oneAtATime: true, segmentBase: 0 }, loc);
	const range = frameFieldRange(own, loc.segment_index === 0 ? 0 : 1, line(at), target, frameSeparators(own, line(header)));
	return { line: at, ...range };
}

/** The supported messages, one structure per line: "ADT_A01: ADT^A01,
 *  ADT^A04…", for the dialog that refuses another. */
export function supportedList(supported: SupportedMessage[] | undefined): string {
	return (supported ?? []).map((s) => `${s.structure}: ${s.events.join(', ')}`).join('\n');
}

/** What the conversion's refusal says, in the user's language: the
 *  message and, for an unsupported message, the list of supported ones.
 *  `upgrade_required` is the upgrade dialog's, not this. */
export function refusalText(r: ConvertRefusal, tr: Translate): { message: string; details?: string } {
	switch (r.code) {
		case 'unsupported':
			return { message: tr('conv.unsupported', { type: r.params.type || '?' }), details: supportedList(r.supported) };
		case 'charset':
			return { message: tr('conv.charset', { charset: r.params.charset ?? '' }) };
		case 'not_hl7':
			return { message: tr('dialog.notHl7Tool') };
		case 'no_such_message':
			return { message: tr('conv.noSuchMessage', { number: r.params.index ?? '?', count: r.params.count ?? '?' }) };
		case 'not_found':
			return { message: tr('conv.notFound') };
		default:
			return { message: tr('conv.failed'), details: r.message };
	}
}
