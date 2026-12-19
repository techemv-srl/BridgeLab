// Tools → Convert to FHIR R4, from the active tab to the new FHIR tab: the
// steps, with what they need from the app passed in (the app's own parse,
// dialogs and tabs), so that they can be tested without it.

import type { ParseResult } from '#lib/types/hl7.ts';
import { asConvertRefusal, type ConversionReport, type ConversionResult, type ConvertOptions } from '#lib/ipc/convert.ts';
import { hashText, messageToConvert, refusalText, ReportRef, type ConversionMeta } from './flow';
import { toConvertOptions, type ConvertSettings } from './settings';

type Translate = (key: string, params?: Record<string, string | number>) => string;

export interface ConvertDeps {
	/** Hand the editor's waiting keys over (messageStore.flushEdits). */
	flush: () => void;
	/**
	 * The HL7 v2 message the tool works on (AppShell's requireHl7): the
	 * active tab's text parsed now, after the current message of a text
	 * read one at a time was settled (the text parsed again first when its
	 * list was out of date). Null, having said why, when there is none.
	 */
	target: () => Promise<{ tabId: string; result: ParseResult } | null>;
	/** The tab now; `charset`, the one its file was decoded with when
	 *  known (decodedAs). */
	tab: (tabId: string) => { id: string; content: string; cursorLine: number; textPending?: boolean; charset: string | null } | undefined;
	/** The line map of a list (list_line_map). */
	lineMap: (listId: string) => Promise<{ starts: ArrayLike<number>; ends: ArrayLike<number> }>;
	/** Settings → FHIR conversion. */
	settings: () => Promise<ConvertSettings>;
	convert: (messageId: string, messageIndex: number, options: ConvertOptions, charset: string | null) => Promise<ConversionResult>;
	/** The upgrade dialog, when `err` is the licence's refusal (AppShell's
	 *  handleUpgradeError); false for any other error. */
	upgrade: (err: unknown) => Promise<boolean>;
	/** A warning dialog. */
	warn: (message: string, details?: string) => Promise<void>;
	/** Open the Bundle in a new tab, with the conversion's metadata. */
	open: (bundle: string, label: string, meta: ConversionMeta) => Promise<void>;
	tr: Translate;
}

/** The report of a conversion: all of it but the Bundle, with the message
 *  numbered as the user sees it (`shown` of `count` in the source text). */
export function reportOf(result: ConversionResult, shown: number, count: number): ConversionReport {
	const report: ConversionReport & { bundle_json?: string } = { ...result, message: { ...result.message, index: shown, count } };
	delete report.bundle_json;
	return report;
}

/** The new tab's name: "ORU^R01 → FHIR". */
export function convertedLabel(messageType: string, tr: Translate): string {
	return tr('tab.converted', { type: messageType.trim() || '?' });
}

/**
 * Convert the message at the caret of the active tab and open the Bundle
 * in a new tab. What is converted is the text as it is now: the editor's
 * waiting keys are handed over first, and the tool's parse of the text
 * (`target`) is fresh, so is the list it brings. The message is the one
 * the caret is in, as the message list numbers it (see messageToConvert).
 *
 * `done` once the new tab is open; `refused` after saying why (the
 * upgrade dialog for Community); `cancelled` when there was nothing to
 * convert (the target said why) or the tab went away.
 */
export async function convertToFhir(deps: ConvertDeps): Promise<'done' | 'refused' | 'cancelled'> {
	deps.flush();
	const target = await deps.target();
	if (!target) return 'cancelled';
	const tab = deps.tab(target.tabId);
	if (!tab) return 'cancelled';
	// The text the parse was of (the target checks the tab still holds it).
	const content = tab.content;
	const list = target.result.list;
	let map: { starts: ArrayLike<number>; ends: ArrayLike<number> } | null = null;
	if (!target.result.focus && list && list.count > 1) {
		try {
			map = await deps.lineMap(list.id);
		} catch {
			map = null;
		}
	}
	const pick = messageToConvert(target.result, tab.cursorLine, map);
	if (!pick) {
		await deps.warn(deps.tr(map ? 'conv.caretBetween' : 'list.caretUnsettled'));
		return 'refused';
	}
	const options = toConvertOptions(await deps.settings());
	let result: ConversionResult;
	try {
		result = await deps.convert(target.result.message_id, pick.index, options, tab.charset);
	} catch (e) {
		const refusal = asConvertRefusal(e);
		if (await deps.upgrade(refusal ? refusal.message : e)) return 'refused';
		const said = refusal ? refusalText(refusal, deps.tr) : { message: deps.tr('conv.failed'), details: String(e) };
		await deps.warn(said.message, said.details);
		return 'refused';
	}
	const meta: ConversionMeta = {
		sourceTabId: tab.id,
		sourceHash: hashText(content),
		report: new ReportRef(reportOf(result, pick.shown, pick.count)),
		messageIndex: pick.shown,
		messageCount: pick.count,
		oneAtATime: pick.oneAtATime,
		segmentBase: pick.oneAtATime ? 0 : result.message.seg_ordinal,
		messageCol: pick.oneAtATime ? 0 : result.message.col,
		prefixed: !pick.oneAtATime && result.message.prefixed,
		ownDelimiters: !pick.oneAtATime && result.message.own_delimiters,
		options,
	};
	await deps.open(result.bundle_json, convertedLabel(result.message_type, deps.tr), meta);
	return 'done';
}
