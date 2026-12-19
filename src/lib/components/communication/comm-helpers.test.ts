import { describe, expect, it } from 'vitest';
import { setLocale, t } from '#lib/i18n/index.ts';
import { ackFamily, ackLabel, basicAuthorization, historyMatches, httpBodyFor, httpFormWithProfile, isLocalBindAddress, listenHost, listenSettingsProblem, proxyText, replyLabel, replyProblemText, sendErrorText, soapFormWithProfile, unfollowedRedirectText, wireSize } from './comm-helpers';
import type { ConnectionProfile, HistoryEntry } from '#lib/ipc/communication.ts';
import { ACK_FILTERS } from '#lib/stores/listener.svelte.ts';

describe('send errors', () => {
	const kinds = [
		'certUntrusted', 'certExpired', 'certWrongHost', 'tlsFailed', 'refused',
		'hostNotFound', 'timedOut', 'proxyRefused', 'proxyAuth', 'reset',
	];

	it('says why in the user\'s language, with the technical reason', () => {
		setLocale('it');
		const text = sendErrorText(
			'The server\'s certificate is not trusted: …',
			{ kind: 'certUntrusted', detail: 'invalid peer certificate: UnknownIssuer' },
			t,
		);
		expect(text).toContain('Il certificato del server non è attendibile');
		expect(text).toContain('UnknownIssuer');
		setLocale('en');
	});

	it('has a text for every kind the backend names, in every language', () => {
		for (const locale of ['en', 'it', 'fr', 'es', 'de'] as const) {
			setLocale(locale);
			for (const kind of kinds) {
				const text = sendErrorText('fallback', { kind, detail: 'DETAIL' }, t);
				expect(text, `${locale} ${kind}`).not.toBe('fallback');
				expect(text, `${locale} ${kind}`).toContain('DETAIL');
			}
		}
		setLocale('en');
	});

	it('falls back to the backend message', () => {
		expect(sendErrorText('Request failed: boom', null, t)).toBe('Request failed: boom');
		expect(sendErrorText('Request failed: boom', { kind: 'other', detail: 'x' }, t)).toBe('Request failed: boom');
		expect(sendErrorText(null, undefined, t)).toBe('');
	});
});

describe('MLLP replies that accept nothing sent', () => {
	it('does not label the ACK of another message by its code', () => {
		const other = { kind: 'other_message' as const, acknowledged: 'SOMEONE_ELSE', sent: 'MSG1' };
		expect(replyLabel('AA', other, t)).toBe('ACK of another message');
		expect(replyLabel('AA', null, t)).toBe('ACK (Accept)');
		expect(replyLabel(undefined, { kind: 'not_an_ack' }, t)).toBe('Response');
		// An AA naming no message is not labelled an acceptance either.
		expect(replyLabel('AA', { kind: 'unmatched', sent: 'MSG1' }, t)).toBe('ACK naming no message');
	});

	it('says why in every language', () => {
		for (const locale of ['en', 'it', 'fr', 'es', 'de'] as const) {
			setLocale(locale);
			const other = replyProblemText({ kind: 'other_message', acknowledged: 'SOMEONE_ELSE', sent: 'MSG1' }, t);
			expect(other, locale).toContain('SOMEONE_ELSE');
			expect(other, locale).toContain('MSG1');
			expect(replyProblemText({ kind: 'not_an_ack' }, t), locale).not.toBe('comm.replyNotAck');
			expect(replyLabel('AA', { kind: 'other_message', acknowledged: 'A', sent: 'B' }, t), locale).not.toBe('comm.replyLabelOtherMessage');
			expect(replyProblemText({ kind: 'unmatched', sent: 'MSG1' }, t), locale).toContain('MSG1');
			expect(replyProblemText({ kind: 'unmatched', sent: 'MSG1' }, t), locale).toContain('MSA-2');
			expect(replyLabel('AA', { kind: 'unmatched', sent: 'MSG1' }, t), locale).not.toBe('comm.replyLabelUnmatched');
		}
		setLocale('en');
	});
});

describe('an HTTP redirect left unfollowed', () => {
	it('blames the setting when Follow Redirects was off, not another server', () => {
		expect(unfollowedRedirectText(302, 'http://h/b', false, t)).toContain("'Follow Redirects' is off");
		expect(unfollowedRedirectText(302, 'http://other/b', true, t)).toContain('another server');
		expect(unfollowedRedirectText(200, 'http://h/b', false, t)).toBeNull();
		expect(unfollowedRedirectText(304, undefined, false, t)).toBeNull();
	});
});

describe('proxy line', () => {
	it('names every proxy a request went through, and none for a direct one', () => {
		setLocale('en');
		expect(proxyText([], t)).toBeNull();
		expect(proxyText(undefined, t)).toBeNull();
		expect(proxyText(['http://p.example.org:3128'], t)).toBe('Through the proxy http://p.example.org:3128');
		expect(proxyText(['http://a.example.org:3128', 'http://b.example.org:8443'], t))
			.toBe('Through the proxies http://a.example.org:3128, http://b.example.org:8443');
		setLocale('it');
		expect(proxyText(['http://a:1', 'http://b:2'], t)).toBe('Tramite i proxy http://a:1, http://b:2');
		setLocale('en');
	});
});

describe('listener settings', () => {
	it('refuses a cleared, fractional or out-of-range port or read timeout before Start', () => {
		expect(listenSettingsProblem(2576, 30)).toBeNull();
		// 0: the system picks a free port, which the status then shows.
		expect(listenSettingsProblem(0, 30)).toBeNull();
		expect(listenSettingsProblem(-1, 30)).toBe('comm.listenPortInvalid');
		expect(listenSettingsProblem(70000, 30)).toBe('comm.listenPortInvalid');
		expect(listenSettingsProblem(null, 30)).toBe('comm.listenPortInvalid');
		expect(listenSettingsProblem(2576, null)).toBe('comm.listenReadTimeoutInvalid');
		expect(listenSettingsProblem(2576, undefined)).toBe('comm.listenReadTimeoutInvalid');
		expect(listenSettingsProblem(2576, Number.NaN)).toBe('comm.listenReadTimeoutInvalid');
		expect(listenSettingsProblem(2576, 0)).toBe('comm.listenReadTimeoutInvalid');
		expect(listenSettingsProblem(2576, 2.5)).toBe('comm.listenReadTimeoutInvalid');
		expect(listenSettingsProblem(2576, 600)).toBeNull();
	});

	it('shows an IPv6 listening address in brackets before the port', () => {
		expect(listenHost('127.0.0.1')).toBe('127.0.0.1');
		expect(listenHost('::1')).toBe('[::1]');
		expect(listenHost('fe80::1%3')).toBe('[fe80::1%3]');
		expect(listenHost('[::1]')).toBe('[::1]');
		expect(listenHost(null)).toBe('');
	});
});

describe('HTTP Basic authentication', () => {
	it('encodes the user and password as UTF-8', () => {
		expect(basicAuthorization('alice', 'pässwörd')).toBe('Basic YWxpY2U6cMOkc3N3w7ZyZA==');
		// btoa alone threw on characters outside Latin-1.
		expect(basicAuthorization('alice', 'pw€')).toBe('Basic YWxpY2U6cHfigqw=');
		expect(basicAuthorization('Aladdin', 'open sesame')).toBe('Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==');
	});
});

describe('communication helpers', () => {
	it('groups commit-mode codes with the application ones', () => {
		expect(ackFamily('CA')).toBe('AA');
		expect(ackFamily('CE')).toBe('AE');
		expect(ackFamily('CR')).toBe('AR');
		expect(ackFamily(null)).toBeNull();
		expect(ackFamily('XX')).toBeNull();
	});

	it('labels replies by MSA-1, not by searching for "MSA|AA"', () => {
		expect(ackLabel('AR')).toBe('NACK (Application Reject)');
		expect(ackLabel('CA')).toBe('Commit ACK (Accept)');
		expect(ackLabel('CE')).toBe('Commit NACK (Error)');
		expect(ackLabel(undefined)).toBe('Response');
	});

	it('does not put the active message in a GET or DELETE body', () => {
		expect(httpBodyFor('GET', '', 'MSH|^~\\&|A')).toBeUndefined();
		expect(httpBodyFor('delete', '', 'MSH|^~\\&|A')).toBeUndefined();
		expect(httpBodyFor('POST', '', 'MSH|^~\\&|A')).toBe('MSH|^~\\&|A');
		expect(httpBodyFor('GET', ' {"q":1} ', 'MSH')).toBe('{"q":1}');
		expect(httpBodyFor('PUT', '', '')).toBeUndefined();
	});

	it('counts UTF-8 bytes with CR segment ends', () => {
		expect(wireSize('MSH|^~\\&|Müller')).toBe(17);
		expect(wireSize('MSH|a\r\nPID|1\r\n')).toBe(12);
		expect(wireSize('{\n"a": "é"\n}')).toBe(13);
		// Not an HL7 header (a letter after MSH): sent as it is, CRLF kept,
		// as the backend's to_wire_segments does.
		expect(wireSize('MSHA\r\nMSHA\r\n')).toBe(12);
		expect(wireSize('MSH \r\nx')).toBe(7);
		expect(wireSize('\uFEFF\r\nMSH|a\nPID|1')).toBe(12);
	});

	it('counts the final CR and leaves blank lines out, as the CLI sends', () => {
		// 'MSH|a\rPID|1\r'
		expect(wireSize('MSH|a\nPID|1\n\n\n')).toBe(12);
		expect(wireSize('MSH|a\rPID|1')).toBe(12);
		expect(wireSize('MSH|a\r\n\r\n  \r\nPID|1')).toBe(12);
	});
});


describe('isLocalBindAddress', () => {
	it('takes every loopback spelling as this computer only', () => {
		for (const a of ['', '  ', 'localhost', 'LOCALHOST', '127.0.0.1', '127.0.0.2', '::1', '[::1]', ' [::1] ', '0:0:0:0:0:0:0:1', '[0000::0001]', '::ffff:127.0.0.1']) {
			expect(isLocalBindAddress(a), a).toBe(true);
		}
	});
	it('takes any other address as reachable from the network', () => {
		for (const a of ['0.0.0.0', '::', '[::]', '192.168.1.10', 'fe80::1%3', '[fe80::1%3]', '::2', '10.0.0.1', 'myhost']) {
			expect(isLocalBindAddress(a), a).toBe(false);
		}
	});
});

describe('choosing a connection profile', () => {
	const profile = (over: Partial<ConnectionProfile>): ConnectionProfile => ({
		id: 'p', name: 'p', profile_type: 'http', host: '', port: 0, timeout_secs: 30,
		url: null, headers: null, auto_ack: false, ...over,
	});

	const noAuth = { authUser: '', authPass: '' };

	it("clears the headers of the profile chosen before when this one has none", () => {
		const a = profile({ url: 'https://a.example/fhir', headers: 'Authorization: Bearer SECRET-A', timeout_secs: 10 });
		const b = profile({ url: 'https://b.example/fhir', headers: '', timeout_secs: 20 });
		const withA = httpFormWithProfile({ url: 'http://localhost:8080/fhir', headers: 'Accept: application/hl7-v2', timeoutSecs: 30, ...noAuth }, a);
		expect(withA).toEqual({ url: 'https://a.example/fhir', headers: 'Authorization: Bearer SECRET-A', timeoutSecs: 10, ...noAuth });
		const withB = httpFormWithProfile(withA, b);
		expect(withB).toEqual({ url: 'https://b.example/fhir', headers: '', timeoutSecs: 20, ...noAuth });
		expect(httpFormWithProfile(withA, profile({ url: 'https://b.example/fhir', headers: null })).headers).toBe('');
	});

	it("replaces the URL too, an empty one included: one profile's headers never go to another's server", () => {
		const form = { url: 'https://a.example/fhir', headers: 'Authorization: Bearer SECRET-A', timeoutSecs: 30, ...noAuth };
		expect(httpFormWithProfile(form, profile({ url: '', headers: 'X-Api-Key: B' })).url).toBe('');
		expect(httpFormWithProfile(form, profile({ url: null, headers: 'X-Api-Key: B' })).url).toBe('');
	});

	it('empties the user, password and token under Authentication when the profile is on another server', () => {
		// Never saved with a profile: typed for the server in the URL box.
		const typed = { url: 'https://a.example/fhir', headers: '', timeoutSecs: 30, authUser: 'TOKEN-A', authPass: 'pw-a' };
		for (const url of ['https://b.example/fhir', 'http://a.example/fhir', 'https://a.example:8443/fhir', '', null, 'a.example/fhir']) {
			expect(httpFormWithProfile(typed, profile({ url })), String(url)).toMatchObject(noAuth);
		}
		// Not from a URL box that holds no URL either.
		expect(httpFormWithProfile({ ...typed, url: 'not a url' }, profile({ url: 'https://a.example/fhir' }))).toMatchObject(noAuth);
	});

	it('keeps them for another profile of the same server', () => {
		const typed = { url: 'https://a.example/fhir/Patient', headers: '', timeoutSecs: 30, authUser: 'TOKEN-A', authPass: 'pw-a' };
		for (const url of ['https://a.example/fhir/Observation', 'HTTPS://A.EXAMPLE:443/other', ' https://a.example/x ']) {
			expect(httpFormWithProfile(typed, profile({ url })), url).toMatchObject({ authUser: 'TOKEN-A', authPass: 'pw-a' });
		}
	});

	it('sets every field of the SOAP form, empty ones included', () => {
		const form = { endpoint: 'https://a.example/ws', action: 'urn:a', timeoutSecs: 30, wsUser: '', wsPass: '' };
		expect(soapFormWithProfile(form, profile({ profile_type: 'soap', url: '', headers: null, timeout_secs: 5 })))
			.toEqual({ endpoint: '', action: '', timeoutSecs: 5, wsUser: '', wsPass: '' });
	});

	it('empties the WS-Security user and password when the SOAP profile is on another server', () => {
		const typed = { endpoint: 'https://a.example/ws', action: 'urn:a', timeoutSecs: 30, wsUser: 'user-a', wsPass: 'pw-a' };
		expect(soapFormWithProfile(typed, profile({ profile_type: 'soap', url: 'https://b.example/ws' })))
			.toMatchObject({ endpoint: 'https://b.example/ws', wsUser: '', wsPass: '' });
		expect(soapFormWithProfile(typed, profile({ profile_type: 'soap', url: 'https://a.example/other' })))
			.toMatchObject({ endpoint: 'https://a.example/other', wsUser: 'user-a', wsPass: 'pw-a' });
	});
});

describe('an MSA-1 that is no acknowledgement code', () => {
	const lookalikes = ['\u0410\u0410', 'aa', 'Ca', 'AA\u200b', 'AR      AA', 'OK'];

	it('has no outcome and no ACK label: only the codes of table 0008 as written do', () => {
		for (const code of ['AA', 'CA']) expect(ackFamily(code), code).toBe('AA');
		for (const code of ['AE', 'CE']) expect(ackFamily(code), code).toBe('AE');
		for (const code of ['AR', 'CR']) expect(ackFamily(code), code).toBe('AR');
		for (const code of lookalikes) {
			expect(ackFamily(code), code).toBeNull();
			expect(ackLabel(code), code).toBe('Response');
		}
	});

	it('says why in every language, naming the code', () => {
		for (const locale of ['en', 'it', 'fr', 'es', 'de'] as const) {
			setLocale(locale);
			const text = replyProblemText({ kind: 'not_an_ack_code', code: '\\u{410}\\u{410}' }, t);
			expect(text, locale).not.toBe('comm.replyNotAckCode');
			expect(text, locale).toContain('\\u{410}\\u{410}');
			expect(text, locale).toContain('AA, AE, AR, CA, CE');
		}
		setLocale('en');
		expect(replyLabel('aa', { kind: 'not_an_ack_code', code: 'aa' }, t)).toBe('Response');
	});

	it('files a reply under No ACK, with no other outcome, even a row kept from an earlier version', () => {
		const row = (ack_code: string | null, over: Partial<HistoryEntry> = {}): HistoryEntry => ({
			id: 'h', profile_name: 'peer', profile_type: 'mllp', direction: 'send', content_preview: '',
			status: 'OK', response_time_ms: 3, timestamp: '2026-12-18T10:00:00Z', ack_code, ...over,
		});
		const filters = (e: HistoryEntry) => ACK_FILTERS.filter((f) => historyMatches(e, f));
		for (const code of [...lookalikes, null]) expect(filters(row(code)), String(code)).toEqual(['all', 'noack']);
		expect(filters(row('AA'))).toEqual(['all', 'AA']);
		expect(filters(row('CE'))).toEqual(['all', 'AE']);
		expect(filters(row(null, { status: 'FAILED' }))).toEqual(['all', 'fail']);
		expect(filters(row(null, { profile_type: 'http', status: '200 OK' }))).toEqual(['all']);
	});
});
