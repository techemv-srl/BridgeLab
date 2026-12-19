import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { detectFhir, holdsHeaderOutsideJsonStrings, holdsReadableMsh } from './fhir-detect';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

describe('detectFhir', () => {
	it("routes each kind of text as the backend does: the backend's test reads the same cases", () => {
		const cases: { name: string; text: string; expect: 'json' | 'xml' | null }[] = JSON.parse(
			read('../../src-tauri/tests/fixtures/fhir-detection.json'),
		);
		expect(cases.length).toBeGreaterThanOrEqual(20);
		for (const { name, text, expect: format } of cases) expect(detectFhir(text), name).toBe(format);
	});

	it('takes an engine log whose first line is a time stamp in brackets for HL7 v2, not for broken JSON', () => {
		const log = [
			'[2026/03/02 08:00:07] [Lab In] Message 0-1 (inbound):',
			'MSH|^~\\&|PAS|OSP|LIS|LAB|20260302080007||ORU^R01^ORU_R01|MSG000001|P|2.5',
			'PID|1||110534^^^OSP^MR||LEBLANC^ZOFIA',
			'-'.repeat(68),
			'',
		].join('\n');
		expect(detectFhir(log)).toBeNull();
		expect(detectFhir('[1, 2]')).toBe('json');
		expect(detectFhir('{"a":1}')).toBe('json');
	});

	it('is the rule the editor, F6, the tools and the test cases route by', () => {
		const shell = read('components/layout/AppShell.svelte');
		const looks = shell.slice(shell.indexOf('function looksLikeFhir('), shell.indexOf('function parseKind('));
		expect(looks).toMatch(/return detectFhir\(trimmed\) !== null;/);
		const library = read('components/testcases/TestCaseLibrary.svelte');
		const isFhir = library.slice(library.indexOf('function isFhirContent('));
		expect(isFhir.slice(0, isFhir.indexOf('}'))).toMatch(/return detectFhir\(content\) !== null;/);
		// The one place each decides it: no copy of an older rule left.
		for (const source of [shell, library]) expect(source).not.toMatch(/startsWith\('\{'\) && \w+\.includes\('"resourceType"'\)/);
	});
});

describe('holdsHeaderOutsideJsonStrings', () => {
	it('keeps a resource that holds a message pasted by hand JSON, whose parser says what is wrong', () => {
		// Its backslash not escaped, or its line breaks: no valid JSON, but
		// the header is inside a string.
		const pasted = '{\n  "resourceType": "Parameters",\n  "parameter": [{"name": "m", "valueString": "MSH|^~\\&|A|B|C|D|20260302||ADT^A01|1|P|2.5\\rPID|1||123^^^H^MR||DOE^JOHN"}]\n}\n';
		const lines = '{"resourceType": "Communication", "payload": [{"contentString": "MSH|^~\\&|A|B|C|D|1||ADT^A01|1|P|2.5\nPID|1\nMSH|^~\\&|A|B|C|D|1||ADT^A01|2|P|2.5\nPID|2"}]}';
		const cut = '[\n  {\n    "resourceType": "Patient",\n    "id": "p1"\n  },\n';
		for (const text of [pasted, lines, cut, `[${pasted}]`]) {
			expect(() => JSON.parse(text), text).toThrow();
			expect(holdsHeaderOutsideJsonStrings(text), text).toBe(false);
			expect(detectFhir(text), text).toBe('json');
		}
	});

	it('finds the header of a log after lines of JSON, and tracks escapes as the backend does', () => {
		expect(holdsHeaderOutsideJsonStrings('{"level":"info","msg":"MSH received"}\nMSH|^~\\&|A|B')).toBe(true);
		// A quote a backslash escapes does not end the string.
		expect(holdsHeaderOutsideJsonStrings('{"a":"\\"MSH|^~\\\\&|A|B"}')).toBe(false);
		expect(holdsHeaderOutsideJsonStrings('{"a":"\\""}\nMSH|^~\\&|A|B')).toBe(true);
		// A backslash outside a string escapes nothing: the quote after it
		// opens one.
		expect(holdsHeaderOutsideJsonStrings('{C:\\logs\\"x"}\nMSH|^~\\&|A|B')).toBe(true);
		// A backslash at the end of the text.
		expect(holdsHeaderOutsideJsonStrings('{"a":"MSH|^~\\&|A\\')).toBe(false);
		expect(holdsHeaderOutsideJsonStrings('{"a":"x\\')).toBe(false);
		expect(holdsHeaderOutsideJsonStrings('[1, 2]')).toBe(false);
	});
});

describe('holdsReadableMsh', () => {
	it('finds a header the parser can read, at the start of a line or after a prefix', () => {
		expect(holdsReadableMsh('MSH|^~\\&|A')).toBe(true);
		expect(holdsReadableMsh('log line\nMSH|^~\\&|A')).toBe(true);
		expect(holdsReadableMsh('[10:15:04] Received: MSH|^~\\&|A')).toBe(true);
		expect(holdsReadableMsh('x\rMSH#@!\\$#A')).toBe(true);
		// Three encoding characters: '&' is taken for the fourth when free.
		expect(holdsReadableMsh('MSH|^~\\|A')).toBe(true);
		// v2.7's fifth character.
		expect(holdsReadableMsh('MSH|^~\\&#|A')).toBe(true);
	});

	it('refuses what the parser refuses, and MSH inside a word', () => {
		for (const text of [
			'MSH', 'MSH\rPID|1||1^^^H^MR', 'MSH|^~', 'MSH|^~\rPID|1', 'MSH|^~&|A', 'MSH|^^\\&|A',
			'MSH\t^~\\&\tA', 'MSH|^~\\ |A', 'MSHA^~\\&A1', 'MSH|^~\\&&|A', 'MSH|^~\\&T|A',
			'MSH|^~\\\\&|A', 'MSH\u00a6^~\\&\u00a6A', 'XMSH|^~\\&|A', '2MSH|^~\\&|A', 'no header here',
		]) {
			expect(holdsReadableMsh(text), JSON.stringify(text)).toBe(false);
		}
	});
});
