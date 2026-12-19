import { t } from '#lib/i18n/index.ts';
import type { ValidationReport } from '#lib/ipc/validation.ts';
import { holdsReadableMsh } from '#lib/fhir-detect.ts';

/** Kinds open_file gives a file that does not parse (see
 *  `fileio::unparsed_kind`); each has an `file.unparsed.<kind>` string. */
const KINDS = new Set([
	'empty', 'missing_m', 'lowercase_header', 'short_header', 'bad_delimiters', 'no_header',
	'xml_not_fhir', 'invalid_json', 'json_not_fhir', 'fhir_invalid',
]);

/** Kinds whose English detail (a line and column, a parser message) is
 *  worth showing under the translated reason: which delimiter is wrong is
 *  said only there. */
const WITH_DETAIL = new Set(['invalid_json', 'fhir_invalid', 'bad_delimiters']);

/** The start of the first line the HL7 lexer looks at: after blanks, a
 *  byte-order mark and MLLP framing; control characters shown as `·`. */
export function firstLineStart(text: string, max = 24): string {
	// The same set the lexer skips (Hl7Lexer::message_start).
	const start = text.replace(/^\uFEFF/, '').replace(/^[ \t\u000B\u000C\u001C\r\n]+/, '');
	const line = start.split(/\r\n|\r|\n/, 1)[0] ?? '';
	const shown = line.length > max ? `${line.slice(0, max)}…` : line;
	return shown.replace(/[\u0000-\u001F\u007F]/g, '·');
}

/** Parameters of the `file.unparsed.*` strings: the start of the first
 *  line, and the header it names as written and upper-cased (`msh` and
 *  `MSH`, or `FHS`/`BHS` for a batch file). */
function headerParams(text: string): Record<string, string> {
	const start = firstLineStart(text);
	const found = start.slice(0, 3);
	return { start, found, header: found.toUpperCase() };
}

/** The JSON parser's reasons, as the FHIR parser passes them on
 *  ("Invalid JSON: expected `,` or `}` at line 3 column 5"), each with the
 *  `file.json.<key>` string that says it in the user's language. The
 *  parser's wording is pinned by a test in src-tauri/src/parser/fhir. */
const JSON_REASONS: [RegExp, string][] = [
	[/^EOF while parsing/, 'eof'],
	[/^expected `:`$/, 'expected_colon'],
	[/^expected `,` or `\]`$/, 'expected_comma_or_bracket'],
	[/^expected `,` or `\}`$/, 'expected_comma_or_brace'],
	[/^expected (value|ident)$/, 'expected_value'],
	[/^(expected `"`|key must be a string)$/, 'expected_name'],
	[/^trailing comma$/, 'trailing_comma'],
	[/^trailing characters$/, 'trailing_characters'],
	[/^(invalid number|number out of range)$/, 'invalid_number'],
	[/^(invalid escape|invalid unicode code point|lone leading surrogate in hex escape|unexpected end of hex escape)$/, 'invalid_escape'],
	[/^control character /, 'control_character'],
	[/^recursion limit exceeded$/, 'too_deep'],
];

/** What is wrong with a file that is not valid JSON, and where, in the
 *  user's language; null for a reason the app has no words for, which is
 *  then shown as it came. */
export function jsonErrorDetail(reason: string): string | null {
	const m = /^Invalid JSON: (.+?)(?: at line (\d+) column (\d+))?$/s.exec(reason.trim());
	const found = m && JSON_REASONS.find(([re]) => re.test(m[1]));
	if (!m || !found) return null;
	const what = t(`file.json.${found[1]}`);
	const s = m[2] ? t('file.json.at', { what, line: m[2], column: m[3] }) : `${what}.`;
	return s.charAt(0).toLocaleUpperCase() + s.slice(1);
}

/** The FHIR parser's reason for JSON that is no FHIR resource (an object
 *  without resourceType, an array), as its test pins it. */
const NOT_FHIR = 'Not a FHIR resource: the JSON document has no "resourceType"';

/** Why the editor's text does not parse, from the parser's error: without
 *  the "Parse error: " it starts with, and in the user's language when it
 *  is the JSON parser's, or JSON that is no FHIR resource (with a capital
 *  and no full stop, as it is shown in brackets, in a tooltip and after
 *  "Parse error:"). Any other reason is the parser's own words. */
export function parseFailureReason(error: unknown): string {
	const reason = String(error).replace(/^Parse error: /, '').trim();
	if (reason === NOT_FHIR) {
		const s = t('file.json.not_fhir');
		return s.charAt(0).toLocaleUpperCase() + s.slice(1);
	}
	return jsonErrorDetail(reason)?.replace(/\.$/, '') ?? reason;
}

/** The F6 report of a FHIR resource that does not parse, or of JSON that
 *  is no FHIR resource: why, as above. Not the findings of an HL7 message
 *  whose header is wrong: a first line `{` is not an MSH segment that is
 *  too short. */
export function fhirUnparsedReport(error: unknown): ValidationReport {
	return {
		issues: [{
			severity: 'error', rule_id: 'PARSE-001',
			segment_idx: null, segment_type: null, field_position: null,
			message: t('val.genericParseError', { error: parseFailureReason(error) }),
		}],
		error_count: 1, warning_count: 0, info_count: 0,
	};
}

/** The "Opened as text" dialog text for a file that did not parse: the
 *  reason in the user's language with a hint when open_file classified it,
 *  else the English reason as it came. */
export function unparsedMessage(name: string, text: string, reason: string, kind?: string): string {
	if (!kind || !KINDS.has(kind)) {
		return t('file.openedUnparsed', { name, error: reason });
	}
	const explained = t(`file.unparsed.${kind}`, headerParams(text));
	const detail = (kind === 'invalid_json' && jsonErrorDetail(reason)) || reason;
	return WITH_DETAIL.has(kind)
		? t('file.openedUnparsedDetail', { name, reason: explained, error: detail })
		: t('file.openedUnparsedKind', { name, reason: explained });
}

/** For the F6 report of a message whose header declares delimiters that
 *  cannot be used (a tab, a non-ASCII character, one character twice):
 *  the dialog's explanation as a sentence; null for any other error. */
export function delimiterHint(firstLine: string, parseError: string): string | null {
	if (!/^(MSH|FHS|BHS)/.test(firstLine) || !parseError.includes(' declares ')) return null;
	const s = t('file.unparsed.bad_delimiters', headerParams(firstLine));
	return s.charAt(0).toLocaleUpperCase() + s.slice(1);
}

/** For the F6 report of a message that does not parse: the dialog's hint
 *  when the first line is a mistyped header (`SH|…`, `msh|…`), as a
 *  sentence; null otherwise. */
export function headerTypoHint(firstLine: string): string | null {
	let kind: string | null = null;
	if (/^(msh|fhs|bhs)/i.test(firstLine) && !/^(MSH|FHS|BHS)/.test(firstLine)) {
		kind = 'lowercase_header';
	} else if (/^SH[^A-Za-z0-9]/.test(firstLine)) {
		kind = 'missing_m';
	}
	if (!kind) return null;
	const s = t(`file.unparsed.${kind}`, headerParams(firstLine));
	return s.charAt(0).toLocaleUpperCase() + s.slice(1);
}

/** For the F6 report of a text that does not parse: the dialog's
 *  explanation when it is XML but no FHIR resource (a CDA document), as a
 *  sentence; null otherwise, a log whose lines start with "<" included
 *  (it holds a message header), as `fileio::unparsed_kind` decides. */
export function xmlNotFhirHint(content: string): string | null {
	const start = content.replace(/^[\uFEFF \t\u000B\u000C\u001C\r\n]+/, '');
	if (!start.startsWith('<') || holdsReadableMsh(start)) return null;
	const s = t('file.unparsed.xml_not_fhir');
	return s.charAt(0).toLocaleUpperCase() + s.slice(1);
}
