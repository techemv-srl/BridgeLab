import { describe, it, expect, afterEach } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { setLocale, getLocales, t } from '#lib/i18n/index.ts';
import {
	delimiterHint, fhirUnparsedReport, firstLineStart, headerTypoHint, jsonErrorDetail, parseFailureReason, unparsedMessage,
	xmlNotFhirHint,
} from './unparsed';

afterEach(() => setLocale('en'));

describe('jsonErrorDetail', () => {
	/** The reasons the FHIR parser's test pins, as the parser gives them. */
	function pinnedReasons(): string[] {
		const rs = fs.readFileSync(path.resolve(__dirname, '../../src-tauri/src/parser/fhir/mod.rs'), 'utf8');
		const table = rs.slice(rs.indexOf('fn invalid_json_reasons_keep_the_wording_the_app_translates'));
		return [...table.matchAll(/, "(.+? at line \d+ column \d+)"\),/g)].map((m) => `Invalid JSON: ${m[1].replaceAll('\\\\', '\\')}`);
	}

	it('has words for every reason the parser gives, in every language', () => {
		const reasons = pinnedReasons();
		expect(reasons.length).toBeGreaterThan(10);
		for (const { code } of getLocales()) {
			setLocale(code);
			for (const reason of reasons) {
				const detail = jsonErrorDetail(reason);
				expect(detail, `${code}: ${reason}`).not.toBeNull();
				expect(detail, `${code}: ${reason}`).not.toMatch(/file\.json\.|Invalid JSON|\{/);
				expect(detail, `${code}: ${reason}`).toMatch(/\d+\D+\d+/);
			}
		}
	});

	it('reads a reason without a place, and nothing else', () => {
		expect(jsonErrorDetail('Invalid JSON: trailing comma')).toBe(`${t('file.json.trailing_comma').replace(/^./, (c) => c.toUpperCase())}.`);
		expect(jsonErrorDetail('Not a FHIR resource: the JSON document has no "resourceType"')).toBeNull();
	});
});

describe('a FHIR text being edited that does not parse', () => {
	const eof = 'Parse error: Invalid JSON: EOF while parsing an object at line 3 column 1';

	it('says what is wrong with the JSON in the FHIRPath notice and the status bar, in the user\'s language', () => {
		setLocale('de');
		expect(parseFailureReason(eof)).toBe('Der Text endet, bevor das JSON vollständig ist, in Zeile 3, Spalte 1');
		expect(t('fp.stale', { reason: parseFailureReason(eof) })).toBe(
			'Der Text im Editor lässt sich nicht parsen (Der Text endet, bevor das JSON vollständig ist, in Zeile 3, Spalte 1). '
			+ 'Die Ergebnisse stammen aus der letzten gültigen Fassung.',
		);
		for (const { code } of getLocales()) {
			setLocale(code);
			const notice = t('fp.stale', { reason: parseFailureReason(eof) });
			expect(notice, code).not.toMatch(/Parse error|Invalid JSON|EOF|\.\)/);
			expect(notice, code).toMatch(/\b3\D+1\b/);
		}
	});

	it('keeps the words of any other reason, without the "Parse error:" before them', () => {
		expect(parseFailureReason('Parse error: Content is not a valid FHIR resource'))
			.toBe('Content is not a valid FHIR resource');
		expect(parseFailureReason('Parse error: Invalid JSON: something new at line 2 column 1')).toBe('Invalid JSON: something new at line 2 column 1');
		expect(parseFailureReason('Message not found: 42')).toBe('Message not found: 42');
	});

	it('gives F6 the JSON error, not the findings of an HL7 header', () => {
		setLocale('de');
		for (const text of [eof, 'Parse error: Invalid JSON: expected `:` at line 1 column 6']) {
			const report = fhirUnparsedReport(text);
			expect(report).toMatchObject({ error_count: 1, warning_count: 0, info_count: 0 });
			expect(report.issues).toHaveLength(1);
			expect(report.issues[0]).toMatchObject({ severity: 'error', rule_id: 'PARSE-001' });
			expect(report.issues[0].message).toMatch(/^Analysefehler: [^P]/);
			expect(report.issues[0].message).not.toMatch(/MSH|Parse error|Invalid JSON/);
		}
		expect(fhirUnparsedReport(eof).issues[0].message).toBe('Analysefehler: Der Text endet, bevor das JSON vollständig ist, in Zeile 3, Spalte 1');
	});

	it('says that JSON is no FHIR resource, in the user\'s language, where it reported the checks of an HL7 header', () => {
		// The FHIR parser's reason, as its test pins it (parse_fhir_json).
		const rs = fs.readFileSync(path.resolve(__dirname, '../../src-tauri/src/parser/fhir/mod.rs'), 'utf8');
		const pinned = /fn json_that_is_not_fhir_says_so[\s\S]*?assert_eq!\(err, "(Not a FHIR resource: [^"]*?\\"resourceType\\")"\)/.exec(rs);
		expect(pinned, 'the reason pinned in src-tauri/src/parser/fhir/mod.rs').not.toBeNull();
		const error = `Parse error: ${pinned![1].replaceAll('\\"', '"')}`;
		expect(fhirUnparsedReport(error).issues[0].message).toBe('Parse error: The JSON is not a FHIR resource: it has no "resourceType"');
		for (const { code } of getLocales()) {
			setLocale(code);
			const report = fhirUnparsedReport(error);
			expect(report).toMatchObject({ error_count: 1, warning_count: 0, info_count: 0 });
			expect(report.issues).toHaveLength(1);
			expect(report.issues[0]).toMatchObject({ severity: 'error', rule_id: 'PARSE-001' });
			const message = report.issues[0].message;
			expect(message, code).toContain('"resourceType"');
			expect(message, code).toMatch(/FHIR/);
			expect(message, code).not.toMatch(/Not a FHIR resource|MSH|8 bytes|file\.json\./);
			if (code !== 'en') expect(message, code).not.toMatch(/the JSON document/);
		}
	});

	it('is how the editor, F6 and the test cases say it', () => {
		const read = (f: string) => fs.readFileSync(path.resolve(__dirname, 'components', f), 'utf8');
		const shell = read('layout/AppShell.svelte');
		const calls = [...shell.matchAll(/(markParseStale|buildSyntheticReport)\([^;]*\);/g)].map((m) => m[0]);
		expect(calls.length).toBeGreaterThan(4);
		for (const call of calls) expect(call).not.toMatch(/String\(/);
		const fhirBranch = shell.slice(shell.indexOf('if (looksLikeFhir(trimmed)) {'), shell.indexOf('// HL7 v2 branch'));
		expect(fhirBranch).toContain('done(fhirUnparsedReport(e))');
		expect(fhirBranch).not.toContain('buildSyntheticReport(');
		expect(read('testcases/TestCaseLibrary.svelte')).toMatch(/'tc\.checkParseFailed', \{ error: parseFailureReason\(/);
	});
});

describe('firstLineStart', () => {
	it('skips what the lexer skips and cuts long lines', () => {
		expect(firstLineStart('﻿\r\n\u000BSH|^~\\&|APP\rPID|1')).toBe('SH|^~\\&|APP');
		expect(firstLineStart('X'.repeat(40))).toBe(`${'X'.repeat(24)}…`);
	});

	it('shows control characters instead of passing them on', () => {
		expect(firstLineStart('AB\u0007CD')).toBe('AB·CD');
	});
});

describe('unparsedMessage', () => {
	it('explains a missing M with the start of the file', () => {
		const m = unparsedMessage('a.hl7', 'SH|^~\\&|APP|FAC\rPID|1', 'Message does not start with MSH', 'missing_m');
		expect(m).toContain('a.hl7 is open as text');
		expect(m).toContain('“SH|^~\\&|APP|FAC”');
		expect(m).toContain('Is the M of MSH missing?');
		expect(m).not.toContain('does not start with MSH');
		expect(m).toContain('press F6');
	});

	it('says what is wrong with the JSON and where, in the user\'s language', () => {
		const reason = 'Invalid JSON: EOF while parsing an object at line 1 column 5';
		const m = unparsedMessage('b.json', '{"a":', reason, 'invalid_json');
		expect(m).toContain('the file is not valid JSON:\nThe text ends before the JSON is complete, at line 1, column 5.');
		expect(m).not.toContain('EOF');
		setLocale('de');
		const de = unparsedMessage('b.json', '{"a" 1}', 'Invalid JSON: expected `:` at line 1 column 6', 'invalid_json');
		expect(de).toContain('Nach einem Eigenschaftsnamen fehlt ein Doppelpunkt (:), in Zeile 1, Spalte 6.');
		setLocale('en');
	});

	it('keeps the parser detail it has no words for', () => {
		const m = unparsedMessage('b.json', '{', 'Invalid JSON: something new at line 2 column 1', 'invalid_json');
		expect(m).toContain('Invalid JSON: something new at line 2 column 1');
	});

	it('names the header the file has, a batch header included', () => {
		const m = unparsedMessage('d.hl7', 'FHS|^', 'MSH segment too short', 'short_header');
		expect(m).toContain('the FHS segment is too short');
		expect(m).toContain('as in FHS|^~\\&');
	});

	it('explains delimiters that cannot be used, with the parser detail naming the one', () => {
		const reason = 'MSH-1 declares a tab as the field separator: a delimiter must be a printable ASCII character other than a letter, a digit or a space';
		const m = unparsedMessage('t.hl7', 'MSH\t^~\\&\tAPP', reason, 'bad_delimiters');
		expect(m).toContain('the MSH segment declares delimiters that cannot be used');
		expect(m).toContain('a tab as the field separator');
	});

	it('quotes what the lexer does not skip, such as a non-breaking space', () => {
		expect(firstLineStart('\u00A0MSH|^~\\&')).toBe('\u00A0MSH|^~\\&');
	});

	it('falls back to the reason as it came for an unknown or missing kind', () => {
		expect(unparsedMessage('c.hl7', 'x', 'Something new', 'brand_new')).toContain('Something new');
		expect(unparsedMessage('c.hl7', 'x', 'Something new')).toContain('Something new');
	});
});

describe('delimiterHint', () => {
	it('explains an unusable declaration as a sentence, and only that', () => {
		expect(delimiterHint('MSH|^^\\&|APP', "MSH declares '^' as both the component separator and the repetition separator")).toMatch(
			/^The MSH segment declares delimiters that cannot be used\./,
		);
		expect(delimiterHint('MSH|^~', 'MSH segment too short: MSH-2 holds 2 of the four encoding characters')).toBeNull();
		expect(delimiterHint('PID|1', 'Message does not start with MSH')).toBeNull();
	});
});

describe('headerTypoHint', () => {
	it('names a missing M or a lower-case header as a sentence', () => {
		expect(headerTypoHint('SH|^~\\&|APP')).toMatch(/^The first line starts with “SH\|\^~\\&\|APP”\. Is the M of MSH missing\?/);
		expect(headerTypoHint('msh|^~\\&|APP')).toContain('Segment names are upper case: MSH, not msh.');
		expect(headerTypoHint('bhs|^~\\&|APP')).toContain('upper case: BHS, not bhs.');
	});

	it('says nothing for other first lines', () => {
		expect(headerTypoHint('PID|1||123')).toBeNull();
		expect(headerTypoHint('SHOW|1')).toBeNull();
		expect(headerTypoHint('MSH|^~\\&|APP')).toBeNull();
	});
});

describe('xmlNotFhirHint', () => {
	it('explains XML that is no FHIR resource, as the dialog on opening it does', () => {
		for (const text of ['<ClinicalDocument xmlns="urn:hl7-org:v3"/>', '\uFEFF\r\n  <?xml version="1.0"?>\n<note>hi</note>', '<a/>']) {
			expect(xmlNotFhirHint(text), text).toMatch(/^The file is XML but not a FHIR resource: /);
		}
		setLocale('it');
		expect(xmlNotFhirHint('<a/>')).toMatch(/^Il file è XML ma non è una risorsa FHIR/);
	});

	it('leaves alone a log whose lines start with "<", and anything else', () => {
		expect(xmlNotFhirHint('<134>Mar  2 08:00:07 engine: received\nMSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\n')).toBeNull();
		expect(xmlNotFhirHint('MSH|^~\\&|A')).toBeNull();
		expect(xmlNotFhirHint('{"a":1}')).toBeNull();
	});

	it('is what F6 says instead of the checks of an HL7 header', () => {
		const shell = fs.readFileSync(path.resolve(__dirname, 'components/layout/AppShell.svelte'), 'utf8');
		const synthetic = shell.slice(shell.indexOf('function buildSyntheticReport('));
		expect(synthetic.indexOf('xmlNotFhirHint(content)')).toBeGreaterThan(0);
		expect(synthetic.indexOf('xmlNotFhirHint(content)')).toBeLessThan(synthetic.indexOf("t('val.tooShort')"));
	});
});

describe('t() parameters', () => {
	it('fills every occurrence and keeps `$` sequences from the value', () => {
		const m = unparsedMessage('e.hl7', 'SH|$&$1|x', 'Message does not start with MSH', 'missing_m');
		expect(m).toContain('“SH|$&$1|x”');
	});
});
