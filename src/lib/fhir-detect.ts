/**
 * Which parser a text goes to: FHIR JSON, FHIR XML, or neither (`null`:
 * HL7 v2, and text that is no message at all). The same rule as the
 * backend's `parser::fhir::detect_fhir`, which opens files and serves the
 * CLI; the two are held to the cases of
 * src-tauri/tests/fixtures/fhir-detection.json.
 *
 * An HL7 v2 message never starts with a brace or a bracket, so such a text
 * goes to the JSON parser even when it is malformed or is no FHIR
 * resource: its error says what is wrong. An engine log does not start
 * with its header either: its first line is often a time stamp in brackets
 * ("[2026/03/02 08:00:07] [Lab In] Message 0-1 (inbound):"), and some
 * loggers use braces. Such a text is a log, read as HL7 v2, when it holds
 * a message header the parser can read: outside the strings of JSON where
 * the text goes on as JSON does (JSON holds none there), anywhere where it
 * does not (a time stamp, a level word). A resource that holds a message
 * in a string, pasted by hand with its backslash or its line breaks not
 * escaped, does not parse but holds its header inside a string, and stays
 * JSON.
 */
export type FhirFormat = 'json' | 'xml';

/** Root elements of FHIR XML the backend looks for anywhere in the text. */
const FHIR_XML_ROOTS = [
	'<Patient', '<Observation', '<Bundle', '<Encounter',
	'<Condition', '<Procedure', '<MedicationRequest',
	'<DiagnosticReport', '<AllergyIntolerance', '<Immunization',
	'<Organization', '<Practitioner', '<Location',
	'<Medication', '<CarePlan', '<Goal', '<Device',
	'<DocumentReference', '<Composition', '<ValueSet',
	'<CodeSystem', '<StructureDefinition', '<CapabilityStatement',
	'<OperationOutcome',
];

/** Any element in the FHIR namespace, however the attribute is quoted. */
const FHIR_XMLNS = /\bxmlns\s*=\s*(?:"http:\/\/hl7\.org\/fhir"|'http:\/\/hl7\.org\/fhir')/;

export function detectFhir(content: string): FhirFormat | null {
	const trimmed = content.replace(/^\uFEFF/, '').trim();
	if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
		// Where the text goes on as JSON does, a header counts only outside
		// its strings; where it does not (a time stamp, a level word), any
		// readable header makes it a log, a quote in the log's own text
		// (a Windows folder ending in a backslash) included.
		const next = trimmed.slice(1).trimStart().charAt(0);
		const jsonLike = next === '' || '"{[}]'.includes(next);
		// An array may also start with a number, true, false or null
		// (`[1, "MSH|…"]`): JSON that parses stays JSON. A log's time stamp
		// (`[2026/03/02 …`) never parses.
		const log = jsonLike ? holdsHeaderOutsideJsonStrings(trimmed) : holdsReadableMsh(trimmed) && !parsesAsJson(trimmed);
		return log ? null : 'json';
	}
	if (trimmed.startsWith('<') && (FHIR_XML_ROOTS.some((root) => trimmed.includes(root)) || FHIR_XMLNS.test(trimmed))) {
		return 'xml';
	}
	return null;
}

function parsesAsJson(text: string): boolean {
	try {
		JSON.parse(text);
		return true;
	} catch {
		return false;
	}
}

/**
 * Whether the text is a FHIR resource, whole or not: FHIR XML, or JSON
 * that names a resourceType (it may not parse yet). Other JSON (`{"a":1}`,
 * a package.json, an array of numbers) goes to the FHIR parser all the
 * same, which says why it is none, but is no FHIR resource.
 */
export function holdsFhirResource(content: string): boolean {
	const format = detectFhir(content);
	return format === 'xml' || (format === 'json' && content.includes('"resourceType"'));
}

/**
 * Whether `text` holds a message header the HL7 v2 parser can read
 * (`holdsReadableMsh`) outside the strings of JSON: after an even number
 * of quotes, counted from the start of the text, that no backslash escapes
 * inside a string. A string may run over several lines, as one written by
 * hand does. Valid JSON holds no header there: outside its strings it has
 * only punctuation, numbers, true, false and null. The backend's
 * `holds_header_outside_json_strings` is the same scan.
 */
export function holdsHeaderOutsideJsonStrings(text: string): boolean {
	const last = text.lastIndexOf('MSH');
	let inString = false;
	for (let i = 0; i <= last; i++) {
		const c = text.charCodeAt(i);
		if (c === 34) inString = !inString;
		// The character it escapes, a quote included.
		else if (c === 92) { if (inString) i++; }
		else if (c === 77 && !inString && readableMshAt(text, i)) return true;
	}
	return false;
}

const isAlphanumeric = (c: number) => (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122);

/** A character that can be a delimiter: printable ASCII that is not a
 *  letter, a digit or a space. */
const isDelimiter = (c: number) => c > 32 && c < 127 && !isAlphanumeric(c);

/**
 * Whether `text` holds an MSH whose declaration the parser accepts, at the
 * start of the text or after a character that is not a letter or a digit
 * (a line break, a log's time stamp): `delimiters::holds_readable_msh`.
 */
export function holdsReadableMsh(text: string): boolean {
	for (let m = text.indexOf('MSH'); m !== -1; m = text.indexOf('MSH', m + 1)) {
		if (readableMshAt(text, m)) return true;
	}
	return false;
}

/** Whether such an MSH starts at `at`. */
function readableMshAt(text: string, at: number): boolean {
	return text.startsWith('MSH', at) && (at === 0 || !isAlphanumeric(text.charCodeAt(at - 1))) && readableDeclaration(text, at);
}

/** Whether the MSH at `at` declares delimiters the parser accepts
 *  (`Delimiters::from_msh`): a field separator, then the four encoding
 *  characters (three, '&' then taken for the fourth, when it is free), or
 *  five with v2.7's truncation character, all different. */
function readableDeclaration(text: string, at: number): boolean {
	if (text.length - at < 8) return false;
	const c = (i: number) => text.charCodeAt(at + i);
	const field = c(3);
	if (!isDelimiter(field)) return false;
	let declared = 0;
	for (let i = at + 4; i < text.length; i++, declared++) {
		const b = text.charCodeAt(i);
		if (b === field || b === 13 || b === 10) break;
	}
	const amp = 38;
	const assumed = declared === 3 && c(4) !== amp && c(5) !== amp && c(6) !== amp;
	if (declared < 4 && !assumed) return false;
	const all = [field, c(4), c(5), c(6), assumed ? amp : c(7)];
	if (declared >= 5) all.push(c(8));
	return all.every((b, i) => isDelimiter(b) && all.indexOf(b) === i);
}
