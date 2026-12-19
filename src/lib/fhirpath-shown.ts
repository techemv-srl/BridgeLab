const OPEN_OBJECT = 123; // {
const CLOSE_OBJECT = 125; // }
const OPEN_ARRAY = 91; // [
const CLOSE_ARRAY = 93; // ]
const COMMA = 44;
const COLON = 58;
const QUOTE = 34;
const BACKSLASH = 92;

/** Compact JSON text laid out as `JSON.stringify(value, null, 2)` lays out
 *  a value, without reading it into JavaScript values first: a number
 *  keeps the digits it was written with (`7.30`, `12345678901234567890.5`),
 *  where a double would make them 7.3 and 12345678901234567000. */
export function indentJson(text: string): string {
	const out: string[] = [];
	const pads = [''];
	const newline = (depth: number): string => {
		while (pads.length <= depth) pads.push(pads[pads.length - 1] + '  ');
		return '\n' + pads[depth];
	};
	let depth = 0;
	let from = 0;
	for (let i = 0; i < text.length; i++) {
		const c = text.charCodeAt(i);
		if (c === QUOTE) {
			// A string is copied as it is, escapes and all.
			for (i++; i < text.length && text.charCodeAt(i) !== QUOTE; i++) {
				if (text.charCodeAt(i) === BACKSLASH) i++;
			}
		} else if (c === OPEN_OBJECT || c === OPEN_ARRAY) {
			const close = c === OPEN_OBJECT ? CLOSE_OBJECT : CLOSE_ARRAY;
			if (text.charCodeAt(i + 1) === close) {
				// `{}` and `[]` stay on one line.
				i++;
				continue;
			}
			depth++;
			out.push(text.slice(from, i + 1), newline(depth));
			from = i + 1;
		} else if (c === CLOSE_OBJECT || c === CLOSE_ARRAY) {
			depth--;
			out.push(text.slice(from, i), newline(depth));
			from = i;
		} else if (c === COMMA) {
			out.push(text.slice(from, i + 1), newline(depth));
			from = i + 1;
		} else if (c === COLON) {
			out.push(text.slice(from, i + 1), ' ');
			from = i + 1;
		}
	}
	out.push(text.slice(from));
	return out.join('');
}
