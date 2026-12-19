import { describe, it, expect, vi } from 'vitest';
import { collapseText, expandText, tokenFor, tokensIn, fullToDisplayCol, displayToFullCol, describe as label, retainOnly, registrySize, searchMatcher, tokensMatching, tokenNearCaret } from './fold';

const b64 = 'QUJD'.repeat(300); // 1200 chars of base64
const oru = [
	'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101||ORU^R01|1|P|2.5',
	'PID|1||123||Rossi^Mario',
	`OBX|1|ED|PDF^Report||^application^pdf^Base64^${b64}||||||F`,
].join('\r');

describe('fold', () => {
	it('collapses only the long run, keeping the field structure visible', () => {
		const display = collapseText(oru, 'hl7v2', 100);
		const obx = display.split('\r')[2];
		expect(obx).toMatch(/^OBX\|1\|ED\|PDF\^Report\|\|\^application\^pdf\^Base64\^⟨Base64 · 1\.2 KB #[0-9a-z]{6}⟩\|\|\|\|\|\|F$/);
		expect(display.split('\r')[0]).toBe(oru.split('\r')[0]);
	});

	it('round-trips exactly, CR/LF and all', () => {
		for (const eol of ['\r', '\n', '\r\n']) {
			const full = oru.replaceAll('\r', eol) + eol;
			expect(expandText(collapseText(full, 'hl7v2', 100))).toBe(full);
		}
	});

	it('never folds MSH-1/MSH-2 and honours custom delimiters', () => {
		const long = 'X'.repeat(200);
		const msg = `MSH#*~\\&#A#B#C#D#20240101##ADT*A01#1#P#2.5\rNTE#1##${long}*${long}`;
		const display = collapseText(msg, 'hl7v2', 100);
		expect(display.startsWith('MSH#*~\\&#')).toBe(true);
		expect(tokensIn(display)).toHaveLength(2);
		expect(expandText(display)).toBe(msg);
	});

	it('keeps edits around a token and drops a deleted one', () => {
		const display = collapseText(oru, 'hl7v2', 100);
		const edited = display.replace('Rossi', 'Bianchi');
		expect(expandText(edited)).toBe(oru.replace('Rossi', 'Bianchi'));
		const token = tokensIn(display)[0];
		const removed = display.slice(0, token.index) + display.slice(token.index + token.length);
		expect(expandText(removed)).toBe(oru.replace(b64, ''));
	});

	it('a copied token expands wherever it is pasted', () => {
		const display = collapseText(oru, 'hl7v2', 100);
		const token = display.slice(tokensIn(display)[0].index, tokensIn(display)[0].index + tokensIn(display)[0].length);
		expect(expandText(`NTE|1||${token}`)).toBe(`NTE|1||${b64}`);
	});

	it('leaves text that merely looks like a token alone', () => {
		expect(expandText('NTE|1||⟨Text · 1 B #999999⟩')).toBe('NTE|1||⟨Text · 1 B #999999⟩');
	});

	it('keeps token-shaped text of the message as written, even with a registered id', () => {
		// A note that happens to read like a chip, next to a folded OBX-5:
		// its id is that of the fold, its label is not the fold's.
		const display = collapseText(oru, 'hl7v2', 100);
		const fold = tokensIn(display)[0];
		const note = `NTE|1||see attachment ⟨scan #${fold.id}⟩ for details`;
		const full = `${oru}\r${note}`;
		const shown = collapseText(full, 'hl7v2', 100);
		expect(shown.endsWith(note)).toBe(true);
		expect(tokensIn(shown)).toHaveLength(1);
		// Saving (expanding) gives the note back as it was, not OBX-5's payload.
		expect(expandText(shown)).toBe(full);
		expect(expandText(shown.replace('details', 'detail'))).toBe(full.replace('details', 'detail'));
	});

	it('saves a note written like another tab\'s chip as written, not as that tab\'s field', () => {
		// Tab A shows a patient's attachment folded. Tab C holds, in a note,
		// the chip text such an attachment gets, for every id a session
		// could have counted up to: none of them is A's chip.
		const a = collapseText(oru, 'hl7v2', 100);
		const [chip] = tokensIn(a);
		const label = a.slice(chip.index, chip.index + chip.length).replace(/ #[0-9a-z]+⟩$/, '');
		expect(label).toBe('⟨Base64 · 1.2 KB');
		const guesses = Array.from({ length: 1000 }, (_, i) => `${label} #${i + 1}⟩`).join(' ');
		const c = `MSH|^~\\&|LAB|FAC|EHR|FAC|20240101||ORU^R01|2|P|2.5\rPID|1||999||Charlie^C\rNTE|1||see ${guesses}`;
		expect(expandText(c)).toBe(c);
		expect(expandText(collapseText(c, 'hl7v2', 100))).toBe(c);
	});

	it('never gives a new fold the text of a chip-like note in the same message', () => {
		// The note names, ahead of time, the chip the attachment beside it
		// would get: the fold takes another id, and the note stays a note.
		const noteFor = (id: string) => `NTE|1||⟨Base64 · 1.2 KB #${id}⟩`;
		const counted = Array.from({ length: 1000 }, (_, i) => noteFor(String(i + 1))).join('\r');
		const full = `${oru.replace('PDF^Report', 'PDF^Other')}\r${counted}`;
		const shown = collapseText(full, 'hl7v2', 100);
		expect(tokensIn(shown)).toHaveLength(1);
		expect(expandText(shown)).toBe(full);
		// Even when the random draw falls on the id the note names.
		const named = 'k3f9a2';
		const spy = vi.spyOn(globalThis.crypto, 'getRandomValues')
			.mockImplementationOnce((a) => { (a as Uint32Array)[0] = parseInt(named, 36); return a; });
		try {
			const own = `${oru.replace('PDF^Report', 'PDF^Third').replace(b64, b64 + 'QUJD')}\r${noteFor(named)}`;
			const folded = collapseText(own, 'hl7v2', 100);
			expect(folded.endsWith(noteFor(named))).toBe(true);
			expect(tokensIn(folded)).toHaveLength(1);
			expect(tokensIn(folded)[0].id).not.toBe(named);
			expect(expandText(folded)).toBe(own);
		} finally {
			spy.mockRestore();
		}
	});

	it('draws ids at random, never counting them up', () => {
		const ids = Array.from({ length: 20 }, (_, i) => tokensIn(collapseText(`NTE|1||${'Z'.repeat(200 + i)}`, 'hl7v2', 100))[0].id);
		expect(new Set(ids).size).toBe(20);
		for (const id of ids) expect(id).toMatch(/^[0-9a-z]{6}$/);
		const numbers = ids.map((id) => parseInt(id, 36));
		expect(numbers.slice(1).every((n, i) => n === numbers[i] + 1)).toBe(false);
	});

	it('folds long JSON strings and XML values', () => {
		const json = `{"resourceType":"Binary","data":"${b64}"}`;
		const dj = collapseText(json, 'json', 100);
		expect(dj).toMatch(/"data":"⟨Base64 · 1\.2 KB #[0-9a-z]{6}⟩"/);
		expect(expandText(dj)).toBe(json);
		const xml = `<Binary xmlns="http://hl7.org/fhir"><data value="${b64}"/></Binary>`;
		const dx = collapseText(xml, 'xml', 100);
		expect(tokensIn(dx)).toHaveLength(1);
		expect(expandText(dx)).toBe(xml);
	});

	it('maps columns between the full and the display line', () => {
		const line = `NTE|1||${'X'.repeat(500)}|end`;
		const disp = collapseText(line, 'hl7v2', 100);
		const tok = tokensIn(disp)[0];
		const endFull = line.indexOf('end') + 1;
		const endDisp = disp.indexOf('end') + 1;
		expect(fullToDisplayCol(disp, endFull)).toBe(endDisp);
		expect(displayToFullCol(disp, endDisp)).toBe(endFull);
		expect(fullToDisplayCol(disp, 3)).toBe(3); // before the token
		expect(fullToDisplayCol(disp, 250)).toBe(tok.index + 1); // inside the folded run
	});

	it('labels payloads by kind and size', () => {
		expect(label(b64)).toBe('Base64 · 1.2 KB');
		expect(label('ab'.repeat(40))).toBe('Hex · 80 B');
		expect(label('free text '.repeat(20))).toBe('Text · 200 B');
	});

	it('reuses one id for the same run and frees what is no longer shown', () => {
		const a = collapseText(oru, 'hl7v2', 100);
		const b = collapseText(oru, 'hl7v2', 100);
		expect(a).toBe(b); // folding the same text twice stores nothing new
		retainOnly(a);
		expect(registrySize()).toBe(1);
		retainOnly('PID|1||no tokens');
		expect(registrySize()).toBe(0);
		expect(expandText(a)).toBe(a); // its token is now unknown, left as is
	});

	it('does nothing below the threshold or in plain mode', () => {
		expect(collapseText('PID|1||short', 'hl7v2', 100)).toBe('PID|1||short');
		expect(collapseText(oru, 'none', 100)).toBe(oru);
	});

	it('finds the folds a search must open', () => {
		const note = 'Patient Smith reports mild discomfort after the procedure; follow-up with Dr Smith scheduled in two weeks, no further action required.';
		const msg = `MSH|^~\\&|L|F|E|F|20240101||ORU^R01|1|P|2.5\rPID|1||1||Smith^John\rNTE|1||${note}\rOBX|1|ED|X||^application^pdf^Base64^${b64}`;
		const display = collapseText(msg, 'hl7v2', 100);
		expect(tokensIn(display)).toHaveLength(2);
		const smith = tokensMatching(display, searchMatcher('smith', { isRegex: false, matchCase: false })!);
		expect(smith.map((t) => t.payload)).toEqual([note]);
		expect(tokensMatching(display, searchMatcher('smith', { isRegex: false, matchCase: true })!)).toHaveLength(0);
		expect(tokensMatching(display, searchMatcher('Dr\\s+Sm', { isRegex: true, matchCase: true })!)).toHaveLength(1);
		// A query that matches a chip's own label opens it too: a replace
		// would otherwise rewrite the chip text.
		expect(tokensMatching(display, searchMatcher('KB', { isRegex: false, matchCase: true })!)).toHaveLength(1);
		expect(searchMatcher('', { isRegex: false, matchCase: false })).toBeNull();
		expect(searchMatcher('(', { isRegex: true, matchCase: false })).toBeNull();
		expect(searchMatcher('a.b', { isRegex: false, matchCase: false })!('axb')).toBe(false);
	});
});

describe('tokenNearCaret', () => {
	// 'PID|1||⟨A #1⟩|⟨B #2⟩|⟨C #3⟩|X': three folded fields side by side.
	const line = 'PID|1||⟨A #1⟩|⟨B #2⟩|⟨C #3⟩|X';
	const tokens = [...line.matchAll(/⟨[^⟩]*⟩/g)].map((m) => ({ index: m.index!, length: m[0].length }));

	it('picks the chip the caret is against, not the next one (right-click leaves the caret at the chip end)', () => {
		expect(tokenNearCaret(tokens, tokens[0].index + tokens[0].length)).toBe(0);
		expect(tokenNearCaret(tokens, tokens[1].index + tokens[1].length)).toBe(1);
		expect(tokenNearCaret(tokens, tokens[2].index + tokens[2].length)).toBe(2);
	});

	it('picks the chip the caret is before or inside', () => {
		expect(tokenNearCaret(tokens, tokens[1].index)).toBe(1);
		expect(tokenNearCaret(tokens, tokens[1].index + 2)).toBe(1);
	});

	it('else the nearest chip, measured to its nearer edge', () => {
		expect(tokenNearCaret(tokens, 0)).toBe(0);
		expect(tokenNearCaret(tokens, line.length)).toBe(2);
		expect(tokenNearCaret([], 3)).toBe(-1);
	});
});

describe('collapseText for HL7 v2: the same folds as walking the text', () => {
	/** The walk the regular expression replaced, kept as the reference:
	 *  each line longer than the threshold split into runs at the
	 *  delimiters, the first 8 characters of a header line kept. */
	function byWalking(full: string, threshold: number, fold: (run: string) => string): string {
		const header = /(?:^|[\r\n])(MSH|FHS|BHS)(.)(.)(.)(.)(.)/.exec(full);
		const seps = new Set([header?.[2] ?? '|', header?.[3] ?? '^', header?.[4] ?? '~', header?.[6] ?? '&']);
		return full.replace(/[^\r\n]+/g, (line) => {
			if (line.length <= threshold) return line;
			const keep = /^(MSH|FHS|BHS)/.test(line) ? 8 : 0;
			let out = line.slice(0, keep);
			let run = '';
			const flush = () => {
				out += run.length > threshold ? fold(run) : run;
				run = '';
			};
			for (let i = keep; i < line.length; i++) {
				if (seps.has(line[i])) {
					flush();
					out += line[i];
				} else {
					run += line[i];
				}
			}
			flush();
			return out;
		});
	}

	/** A little pseudo-random generator, so a failure can be replayed. */
	function rng(seed: number) {
		return () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
	}

	it('on generated messages: any delimiters, line breaks and thresholds, header lines included', () => {
		const random = rng(7);
		const pick = <T,>(xs: readonly T[]) => xs[Math.floor(random() * xs.length)];
		for (let round = 0; round < 300; round++) {
			const [fs, cs, rs, ec, ss] = pick([['|', '^', '~', '\\', '&'], ['#', '*', '~', '\\', '&'], ['|', ']', '-', '\\', '^'], ['/', '[', '~', '\\', '&']]);
			const threshold = pick([1, 2, 3, 5, 8, 16, 100]);
			const alphabet = `ABC xyz019\\.${fs}${cs}${rs}${ss}`;
			const lines: string[] = [];
			for (let l = 0; l < 1 + Math.floor(random() * 6); l++) {
				const head = pick(['MSH', 'FHS', 'BHS', 'PID', 'OBX', '', 'MS']);
				const isHeader = head === 'MSH' || head === 'FHS' || head === 'BHS';
				// A later header may declare other delimiters (a log of
				// several senders), or none it should.
				const declared = random() < 0.5 ? `${fs}${cs}${rs}${ec}${ss}` : Array.from({ length: 5 }, () => pick([...alphabet])).join('');
				let line = isHeader ? `${head}${declared}` : head;
				const len = Math.floor(random() * 40);
				for (let i = 0; i < len; i++) line += random() < 0.15 ? 'Z'.repeat(Math.floor(random() * 30)) : pick([...alphabet]);
				lines.push(line);
			}
			const text = lines.join(pick(['\r', '\n', '\r\n']));
			const folded = collapseText(text, 'hl7v2', threshold);
			const expected = byWalking(text, threshold, tokenFor);
			expect(folded, JSON.stringify({ text, threshold })).toBe(expected);
			expect(expandText(folded)).toBe(text);
		}
	});
});
