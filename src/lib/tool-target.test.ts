import { describe, it, expect } from 'vitest';
import { hl7ToolTarget, type ToolTargetDeps } from './tool-target';
import type { ParseResult } from '#lib/types/hl7.ts';

const result = (id: string) => ({ message_id: id, format: 'HL7v2' }) as unknown as ParseResult;
const hl7 = (s: string) => /^(MSH|FHS|BHS)/.test(s);

function deps(screen: { id: string; content: string | null } | null, parse = async (c: string) => result(c.slice(0, 12))): ToolTargetDeps {
	return { parse, current: () => screen, looksLikeHl7: hl7 };
}

describe('hl7ToolTarget', () => {
	it('parses the text in the editor and binds the result to its tab', async () => {
		const tab = { id: 't1', content: 'MSH|^~\\&|NEW' };
		const r = await hl7ToolTarget(tab, deps(tab));
		expect(r).toEqual({ ok: true, tabId: 't1', result: result('MSH|^~\\&|NEW') });
	});

	it('refuses text that is no longer an HL7 message instead of using the old parse', async () => {
		let parsed = false;
		const tab = { id: 't1', content: 'PID|1||123||Doe^John' };
		const r = await hl7ToolTarget(tab, deps(tab, async (c) => { parsed = true; return result(c); }));
		expect(r).toEqual({ ok: false, reason: 'notHl7' });
		expect(parsed).toBe(false);
		expect(await hl7ToolTarget({ id: 't1', content: '{"resourceType":"Patient"}' }, deps(tab))).toEqual({ ok: false, reason: 'fhir' });
		expect(await hl7ToolTarget({ id: 't1', content: '  ' }, deps(tab))).toEqual({ ok: false, reason: 'empty' });
		expect(await hl7ToolTarget(null, deps(null))).toEqual({ ok: false, reason: 'empty' });
	});

	it('says the tab holds a FHIR resource only when it does', async () => {
		const tab = { id: 't1', content: '' };
		const reason = async (content: string) => {
			const r = await hl7ToolTarget({ id: 't1', content }, deps(tab));
			return r.ok ? 'ok' : r.reason;
		};
		for (const fhir of [
			'{"resourceType":"Patient","id":"p1"}',
			'{\n  "resourceType": "Patient",\n  "id": "p1",\n',
			'<Patient xmlns="http://hl7.org/fhir"><id value="1"/></Patient>',
		]) {
			expect(await reason(fhir), fhir).toBe('fhir');
		}
		// JSON or XML that is none: the text is no HL7 v2 message, as before
		// the FHIR parser took every JSON text.
		for (const other of [
			'{"a":1}',
			'{\n  "name": "bridgelab",\n  "version": "2.2.0"\n}\n',
			'[1, 2]',
			'{"a":',
			'<ClinicalDocument xmlns="urn:hl7-org:v3"/>',
		]) {
			expect(await reason(other), other).toBe('notHl7');
		}
	});

	it('is refused when the user switches tabs or edits while the parse runs', async () => {
		const tab = { id: 't1', content: 'MSH|^~\\&|A' };
		expect(await hl7ToolTarget(tab, deps({ id: 't2', content: 'MSH|^~\\&|B' }))).toEqual({ ok: false, reason: 'changed' });
		expect(await hl7ToolTarget(tab, deps({ id: 't1', content: 'MSH|^~\\&|A2' }))).toEqual({ ok: false, reason: 'changed' });
		expect(await hl7ToolTarget(tab, deps(null))).toEqual({ ok: false, reason: 'changed' });
		// Keys of a large text typed meanwhile, not handed over by the editor yet.
		expect(await hl7ToolTarget(tab, deps({ id: 't1', content: null }))).toEqual({ ok: false, reason: 'changed' });
	});

	it('works on the current message of a log read one message at a time', async () => {
		const log = '2026-03-02 10:15:01 Received:\nMSH|^~\\&|A\nPID|1\n2026-03-02 10:15:04 Received:\nMSH|^~\\&|B';
		const current = { message_id: 'm2', format: 'HL7v2', focus: { index: 1, line: 4, last_line: 4, col: 0, segment_lines: [0] } } as unknown as ParseResult;
		let parsed = '';
		const tab = { id: 't1', content: log, listed: true };
		const r = await hl7ToolTarget(tab, deps(tab, async (c) => { parsed = c; return current; }));
		expect(r).toEqual({ ok: true, tabId: 't1', result: current });
		expect(parsed).toBe(log);
		// The same text without its list is no message the tools can read.
		expect(await hl7ToolTarget({ id: 't1', content: log }, deps(tab))).toEqual({ ok: false, reason: 'notHl7' });
	});

	it('refuses a current message whose header cannot be read, with the reason', async () => {
		const tab = { id: 't1', content: 'log\nMSH|^~\nPID|1\nMSH|^~\\&|B', listed: true };
		const unreadable = { message_id: '', format: '', parse_error: 'MSH-2 is too short', focus: { index: 0, line: 1, last_line: 2, col: 0, segment_lines: [0, 1] } } as unknown as ParseResult;
		const r = await hl7ToolTarget(tab, deps(tab, async () => unreadable));
		expect(r).toEqual({ ok: false, reason: 'parseFailed', error: 'MSH-2 is too short' });
	});

	it('reports a parse error', async () => {
		const tab = { id: 't1', content: 'MSH|broken' };
		const r = await hl7ToolTarget(tab, deps(tab, async () => { throw 'bad header'; }));
		expect(r).toEqual({ ok: false, reason: 'parseFailed', error: 'bad header' });
	});
});
