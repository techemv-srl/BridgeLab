// Everything that needs the running application: the shell, the HL7 version
// catalogue, the FHIRPath engine, the FHIR rules builder, profile validation
// and the conversion from HL7 v2 to FHIR.

import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createServer as createHttpServer } from 'node:http';
import { createServer as createTcpServer } from 'node:net';
import { fileURLToPath } from 'node:url';
import { Key } from 'selenium-webdriver';
import { tmpdir } from 'node:os';
import {
	Report, newSession, ready, waitFor, js, sleep, paste, tools, closeModal,
	validate, fhirpath, PATIENT, BUNDLE, HL7_V23,
} from '../lib.mjs';

export async function appSuite() {
	const r = new Report('app');
	const d = await newSession();

	/**
	 * Answer the IPC requests for `commands` (`plugin:dialog|save`...) in
	 * the current window's page, recording their arguments, instead of
	 * letting them reach the backend: a native dialog or the system's
	 * browser is out of WebDriver's reach. The app's IPC goes through
	 * window.fetch. Each answers null, or what `answers` gives for it (the
	 * path a save dialog returns). `ipcCalls` reads and clears what was
	 * recorded; `unstubIpc` puts the real fetch back.
	 */
	const stubIpc = (commands, answers = {}) => js(d, `
		const wanted = ${JSON.stringify(commands)};
		const answers = ${JSON.stringify(answers)};
		const stub = window.__blStub ?? (window.__blStub = { real: window.fetch });
		stub.calls = [];
		window.fetch = function (input, init) {
			const url = decodeURIComponent(typeof input === 'string' ? input : input.url);
			const m = /^(?:ipc:\\/\\/localhost|https?:\\/\\/ipc\\.localhost)\\/(.+)$/.exec(url);
			if (m && wanted.includes(m[1])) {
				let body = init && init.body;
				if (body && typeof body !== 'string') body = new TextDecoder().decode(body);
				stub.calls.push({ cmd: m[1], args: body ? JSON.parse(body) : null });
				return Promise.resolve(new Response(JSON.stringify(answers[m[1]] ?? null), { status: 200, headers: { 'Content-Type': 'application/json', 'Tauri-Response': 'ok' } }));
			}
			return stub.real.apply(this, arguments);
		};`);
	const ipcCalls = () => js(d, `const c = window.__blStub?.calls ?? []; if (window.__blStub) window.__blStub.calls = []; return c;`);
	const unstubIpc = () => js(d, `if (window.__blStub) { window.fetch = window.__blStub.real; delete window.__blStub; }`);
	/** In the page: fire a cancelable `contextmenu` at `el`; true when
	 *  something cancelled it (the webview's own menu then stays shut). */
	const MENU_CANCELLED = `const menuCancelled = (el) => !el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 }));`;

	try {
		await ready(d);

		// ---- shell -------------------------------------------------------
		console.log('\n=== shell ===');
		await r.check('window loads', async () => `title=${await js(d, 'return document.title')}`);
		await r.check('menu bar renders', async () => {
			const n = await js(d, 'return document.querySelectorAll(".menu-trigger").length');
			if (n < 4) throw new Error(`only ${n} menus`);
			return `${n} menus`;
		});
		await r.check('first run shows the welcome screen with no tabs', async () => {
			// The welcome card renders only once startup finishes deciding
			// whether to restore a session, which is later than the menu bar
			// ready() waits for. Until then neither is on screen — correct
			// behaviour, but it means settling has to be waited for, not
			// sampled.
			const state = await waitFor(d, `
				const tabs = document.querySelectorAll('.tab').length;
				const welcome = !!document.querySelector('.welcome');
				return (tabs || welcome) ? { tabs, welcome } : null;
			`, 20000, 'startup to settle');
			// A restored session is legitimate too; only a tabless run must
			// show the welcome card.
			if (state.tabs === 0 && !state.welcome) throw new Error('no tabs and no welcome screen');
			return state.tabs === 0 ? 'welcome screen' : `session restored (${state.tabs} tabs)`;
		});
		await r.check('a sample message opens in a new tab, parsed', async () => {
			// A restored session (BL_KEEP_PROFILE=1) has no welcome screen;
			// the File menu offers the same dialog.
			const via = await js(d, `
				const b = [...document.querySelectorAll('.welcome-action')].find((x) => x.querySelector('.wa-label')?.textContent === 'Sample messages');
				if (b) { b.click(); return 'welcome screen'; }
				return null;`) ?? await (async () => {
				await js(d, `[...document.querySelectorAll('.menu-trigger')].find((x) => /file/i.test(x.textContent))?.click()`);
				await sleep(350);
				const hit = await js(d, `
					const i = [...document.querySelectorAll('.menu-item')].find((x) => x.textContent.includes('Sample Messages'));
					if (!i) return false; i.click(); return true;`);
				if (!hit) throw new Error('no "Sample messages" on the welcome screen or in the File menu');
				return 'File menu';
			})();
			await waitFor(d, 'return document.querySelectorAll(".smp-item").length >= 12', 10000, 'sample list');
			await js(d, `
				const it = [...document.querySelectorAll('.smp-item')].find((x) => x.textContent.includes('complete blood count'));
				it.click();`);
			await js(d, `[...document.querySelectorAll('.smp-footer .btn-primary')][0].click()`);
			const label = await waitFor(d, `
				const t = [...document.querySelectorAll('.tab')].map((x) => x.textContent).find((x) => x.includes('ORU^R01 v2.5.1'));
				return t && document.querySelectorAll('.tree-node, [data-node-id]').length > 0 ? t.trim() : null;`, 15000, 'sample tab parsed');
			return `${via}: ${label}`;
		});
		// Close the manual the way its title-bar button does: a close request
		// to the window, so its "destroyed" event reaches the main window.
		// WebDriver's own close only drops the page; the window stays known to
		// the app, a state no user can reach, and F1 then sees it still open.
		const closeManual = async (main) => {
			await d.switchTo().window(main);
			await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'bridgelab-help' }).catch(() => null)`);
			for (const end = Date.now() + 10000; Date.now() < end;) {
				if ((await d.getAllWindowHandles()).length === 1) return;
				await sleep(300);
			}
			throw new Error('the manual window did not close');
		};
		await r.check('F1 opens the manual in its own window, with content', async () => {
			// The window used to load a blob: URL made by the main webview,
			// which WebKitGTK cannot load from a second webview: it opened
			// blank. It now loads the app's /manual page.
			const main = await d.getWindowHandle();
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F1', bubbles: true }))`);
			const end = Date.now() + 15000;
			let found = null;
			try {
				while (!found && Date.now() < end) {
					await sleep(500);
					for (const h of await d.getAllWindowHandles()) {
						if (h === main) continue;
						await d.switchTo().window(h);
						const info = await js(d, `return {
							sections: document.querySelectorAll('main.content section').length,
							toc: document.querySelectorAll('aside.toc a[href^="#"]').length,
							title: document.title,
						}`);
						if (info.sections > 5) {
							found = info;
							await closeManual(main);
							break;
						}
					}
					await d.switchTo().window(main);
				}
			} finally {
				// Back to the main window whatever happened, so one failure
				// here does not fail every later check with NoSuchWindowError.
				await d.switchTo().window(main).catch(() => {});
			}
			if (!found) throw new Error('no window with manual content within 15 s');
			return `${found.title}: ${found.sections} sections, ${found.toc} contents links`;
		});
		await r.check("the webview's own context menu never opens, text fields included", async () => {
			// WebKitGTK's menu (Back, Forward, Stop, Reload) opened on the
			// status bar, the panels, the menu bar, the banners and Settings;
			// its Reload dropped every unsaved tab with session restore off.
			const got = await js(d, `${MENU_CANCELLED}
				const out = {};
				for (const [name, sel] of [['status bar', '.status-bar'], ['menu bar', '.menu-trigger'], ['tab strip', '.tab'], ['page', 'body']]) {
					const el = document.querySelector(sel);
					out[name] = el ? menuCancelled(el) : 'missing';
				}
				// A text field too: WebView2's menu there has Emoji, password
				// import and "More tools". Cut, Copy and Paste keep their keys.
				const field = document.createElement('input');
				field.type = 'text';
				document.body.appendChild(field);
				out['text field'] = menuCancelled(field);
				field.remove();
				return out;`);
			const wrong = Object.entries(got).filter(([, v]) => v !== true);
			if (wrong.length) throw new Error(`cancelled: ${JSON.stringify(got)}`);
			return Object.entries(got).map(([k, v]) => `${k} ${v ? 'cancelled' : 'native'}`).join(', ');
		});
		await r.check('in the manual window, the e-mail link goes to the mail client and the native menu stays shut', async () => {
			// A middle click there loaded mailto: in the manual window itself:
			// "The URL can't be shown", and the manual was gone.
			const main = await d.getWindowHandle();
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F1', bubbles: true }))`);
			let manual = null;
			for (const end = Date.now() + 15000; !manual && Date.now() < end;) {
				await sleep(500);
				for (const h of await d.getAllWindowHandles()) {
					if (h === main) continue;
					await d.switchTo().window(h);
					if (await js(d, `return document.querySelectorAll('main.content section').length > 5`)) { manual = h; break; }
				}
				if (!manual) await d.switchTo().window(main);
			}
			if (!manual) throw new Error('no manual window within 15 s');
			try {
				await stubIpc(['open_external']);
				const got = await js(d, `${MENU_CANCELLED}
					const a = document.querySelector('a[href^="mailto:"]');
					if (!a) return null;
					const middle = !a.dispatchEvent(new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 }));
					return { middle, menu: menuCancelled(document.body), href: location.href };`);
				if (!got) throw new Error('no e-mail link in the manual');
				const calls = await waitFor(d, `return window.__blStub.calls.length ? window.__blStub.calls : null`, 5000, 'the opener');
				if (!got.middle || calls[0].args?.url !== 'mailto:info@techemv.it') throw new Error(`middle click cancelled ${got.middle}, opener ${JSON.stringify(calls)}`);
				if (!got.menu) throw new Error('the native menu was not cancelled');
				if (!/\/manual/.test(got.href)) throw new Error(`the manual window is at ${got.href}`);
				return `opener got ${calls[0].args.url}; menu cancelled; still at the manual`;
			} finally {
				await closeManual(main);
			}
		});
		await r.check('the manual window can open its links and nothing else: no events, no files', async () => {
			// With the core permissions it could listen to every message the
			// MLLP listener received, and send app://open-files to make the
			// main window open any file.
			const main = await d.getWindowHandle();
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F1', bubbles: true }))`);
			let manual = null;
			for (const end = Date.now() + 15000; !manual && Date.now() < end;) {
				await sleep(500);
				for (const h of await d.getAllWindowHandles()) {
					if (h === main) continue;
					await d.switchTo().window(h);
					if (await js(d, `return document.querySelectorAll('main.content section').length > 5`)) { manual = h; break; }
				}
				if (!manual) await d.switchTo().window(main);
			}
			if (!manual) throw new Error('no manual window within 15 s');
			const missing = `${tmpdir()}/bl-e2e-from-manual-${process.pid}.hl7`;
			try {
				const got = await js(d, `
					const call = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args).then(() => 'answered', (e) => 'refused: ' + String(e).slice(0, 80));
					return Promise.all([
						call('plugin:event|listen', { event: 'mllp:received', target: { kind: 'Any' }, handler: 0 }),
						call('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(missing)}] }),
						call('open_file', { path: ${JSON.stringify(missing)} }),
						call('plugin:opener|open_url', { url: 'mailto:info@techemv.it' }),
						call('open_external', { url: 'bl-e2e-nowhere:test' }),
					]);`);
				const [listen, emit, file, opener, links] = got;
				if (![listen, emit, file, opener].every((x) => x.startsWith('refused'))) throw new Error(JSON.stringify(got));
				if (links !== 'answered') throw new Error(`open_external: ${links}`);
			} finally {
				await closeManual(main);
			}
			// Nothing reached the main window: no tab, no "file not found".
			await sleep(1000);
			const dialog = await js(d, `return document.querySelector('.dialog[role="alertdialog"]')?.textContent ?? null`);
			if (dialog?.includes('bl-e2e-from-manual')) throw new Error(`the main window acted on it: ${dialog.slice(0, 120)}`);
			return 'listen, emit, open_file and the opener plugin refused; open_external answered';
		});

		// ---- HL7 v2 ------------------------------------------------------
		console.log('\n=== HL7 v2 ===');
		await r.check('paste creates a tab and Monaco mounts', async () => {
			await paste(d, HL7_V23);
			await waitFor(d, 'return !!document.querySelector(".monaco-editor")', 20000, 'Monaco');
			return 'mounted';
		});
		await r.check('HL7 v2 parsed into the tree', async () => {
			const n = await waitFor(d, `
				const rows = document.querySelectorAll('[class*="tree"] [class*="node"], .tree-node');
				return rows.length || 0;
			`, 15000, 'tree rows');
			return `${n} nodes`;
		});
		await r.check('coded values are explained inline in the tree', async () => {
			// Expanding a segment loads its fields from the backend, which
			// attaches each coded value's meaning from its HL7 table. One
			// segment at a time, as a user would: the expansion is async and
			// the row list is rebuilt when it lands.
			const expand = (code) => js(d, `
				for (const row of document.querySelectorAll('.tree-node.segment')) {
					const label = row.querySelector('.label')?.textContent.trim() ?? '';
					if (label.startsWith('${code} ')) { row.click(); return true; }
				}
				return false;
			`);
			const descs = () => js(d, `
				return [...document.querySelectorAll('.tree-node .code-desc')].map((e) => e.textContent.trim());
			`);
			for (const [code, want] of [['PID', '— Female'], ['PV1', '— Inpatient']]) {
				if (!await expand(code)) throw new Error(`no ${code} row to expand`);
				await waitFor(d, `
					return [...document.querySelectorAll('.tree-node .code-desc')].some((e) => e.textContent.trim() === '${want}') || null;
				`, 15000, `${code} code descriptions`);
			}
			return (await descs()).join(', ');
		});
		await r.check('HL7 validation produces a report', async () => {
			const txt = await validate(d);
			if (!/severity|error|warning|info/i.test(txt)) throw new Error(txt.slice(0, 120));
			return txt.slice(0, 70);
		});
		await r.check('a Latin-1 file opens with its accents intact', async () => {
			// ISO-8859-1 with MSH-18 8859/1: refused before 1.9.0 ("stream did
			// not contain valid UTF-8"); now decoded in the declared charset.
			const path = `${process.cwd()}/tests/fixtures/hl7/adt_a01_latin1.hl7`;
			const res = await d.executeAsyncScript(`
				const done = arguments[arguments.length - 1];
				window.__TAURI_INTERNALS__.invoke('open_file', { path: arguments[0] })
					.then((r) => done({ ok: true, text: r.truncated_text, type: r.message_type }))
					.catch((e) => done({ ok: false, error: String(e) }));
			`, path);
			if (!res.ok) throw new Error(res.error);
			if (!res.text.includes('Müller^Jörg') || !res.text.includes('Lettò 2')) throw new Error(res.text.slice(0, 160));
			// Save writes it back in the charset MSH-18 declares.
			const out = `${tmpdir()}/bl-e2e-latin1-${process.pid}.hl7`;
			const saved = await d.executeAsyncScript(`
				const done = arguments[arguments.length - 1];
				window.__TAURI_INTERNALS__.invoke('save_file', { messageId: null, path: arguments[0], content: arguments[1] })
					.then(() => done({ ok: true })).catch((e) => done({ ok: false, error: String(e) }));
			`, out, res.text);
			if (!saved.ok) throw new Error(saved.error);
			const bytes = readFileSync(out);
			rmSync(out, { force: true });
			if (!bytes.includes(Buffer.from('M\xfcller', 'latin1'))) throw new Error('saved file is not ISO-8859-1');
			return `${res.type}: Müller^Jörg, Lettò 2; saved back as ISO-8859-1`;
		});
		await r.check('a greyed standard segment is inserted at its standard position', async () => {
			// Right-click a ghost row > Insert: the skeleton used to land on
			// line 1, above MSH, breaking the message.
			await paste(d, [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|MSG3|P|2.5',
				'PID|1||12345^^^FAC^MR||Smith^Jane||19900515|F',
				'OBR|1||ORD1|CBC^Blood count',
				'OBX|1|NM|WBC^Leukocytes||6.1|10*9/L|4.0-10.0|N|||F',
			].join('\r'));
			const viewMenu = (label) => js(d, `
				const t = [...document.querySelectorAll('.menu-trigger')].find((x) => /view/i.test(x.textContent));
				t.click();
				return new Promise((res) => setTimeout(() => {
					const i = [...document.querySelectorAll('.menu-item')].find((x) => x.textContent.includes(${JSON.stringify('Show Schema Fields')}));
					if (i) i.click();
					res(!!i);
				}, 300));`);
			if (!await viewMenu()) throw new Error('no "Show Schema Fields" in the View menu');
			try {
				await waitFor(d, `return [...document.querySelectorAll('.tree-node.placeholder .label')].some((l) => l.textContent.trim().startsWith('PV1')) || null`, 10000, 'ghost PV1 row');
				await js(d, `
					const row = [...document.querySelectorAll('.tree-node.placeholder')].find((r) => r.querySelector('.label')?.textContent.trim().startsWith('PV1'));
					row.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 50, clientY: 50 }));`);
				await sleep(300);
				const clicked = await js(d, `
					const b = [...document.querySelectorAll('.context-menu-item')].find((x) => x.textContent.includes('Insert PV1'));
					if (!b) return false; b.click(); return true;`);
				if (!clicked) throw new Error('no "Insert PV1 segment" in the context menu');
				const lines = await waitFor(d, `
					const t = [...document.querySelectorAll('.monaco-editor .view-line')].map((l) => l.textContent.replace(/\u00a0/g, ' ').trim()).filter(Boolean);
					return t.some((l) => l.startsWith('PV1')) ? t : null;`, 10000, 'PV1 line in the editor');
				const order = lines.map((l) => l.slice(0, 3));
				if (order[0] !== 'MSH') throw new Error(`first line is ${order[0]}: ${order.join(' ')}`);
				if (!(order.indexOf('PV1') > order.indexOf('PID') && order.indexOf('PV1') < order.indexOf('OBR'))) throw new Error(order.join(' '));
				return order.join(' ');
			} finally {
				await viewMenu();
			}
		});

		await r.check('a paste into a text field leaves the open message alone', async () => {
			// The window-level paste fallback used to replace the whole message
			// with whatever was pasted into a search box or the licence field.
			await paste(d, HL7_V23);
			const before = await js(d, `return document.querySelectorAll('.tab').length`);
			await js(d, `
				const i = document.createElement('input');
				i.id = 'bl-e2e-input';
				document.body.appendChild(i);
				i.focus();
				const dt = new DataTransfer();
				dt.setData('text/plain', 'Smith');
				i.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));`);
			await sleep(800);
			const text = await js(d, `return [...document.querySelectorAll('.monaco-editor .view-line')].map((l) => l.textContent).join('\\n')`);
			const after = await js(d, `document.getElementById('bl-e2e-input')?.remove(); return document.querySelectorAll('.tab').length`);
			if (!text.includes('MSH|')) throw new Error(`message replaced: ${text.slice(0, 80)}`);
			if (after !== before) throw new Error(`tabs ${before} -> ${after}`);
			return 'message intact';
		});
		await r.check('each tab keeps its own undo history across tab switches', async () => {
			// Switching tabs used to replace the editor text, which wiped the
			// undo history: Ctrl+Z after coming back did nothing.
			const text = () => js(d, `return [...document.querySelectorAll('.monaco-editor .view-line')].map((l) => l.textContent).join('\\n')`);
			// Key.chord inside sendKeys leaves Ctrl held on WebKitWebDriver, so
			// the text after it arrived as shortcuts: press and release it.
			const focus = () => js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
			const ctrl = async (key) => {
				await focus();
				await d.actions().keyDown(Key.CONTROL).sendKeys(key).keyUp(Key.CONTROL).perform();
				await sleep(600);
			};
			const type = async (s) => {
				await focus();
				await d.actions().sendKeys(s).perform();
				await sleep(600);
			};
			await paste(d, 'MSH|^~\\&|A|B|C|D|20240101||ADT^A01|UNDOA|P|2.5\rPID|1||U1');
			const tabA = (await js(d, 'return document.querySelectorAll(".tab").length')) - 1;
			await ctrl(Key.END);
			await type('ZZTYPED');
			if (!(await text()).includes('ZZTYPED')) throw new Error('typing did not reach the editor');
			await paste(d, 'MSH|^~\\&|A|B|C|D|20240101||ADT^A01|UNDOB|P|2.5\rPID|1||U2');
			await ctrl(Key.END);
			await type('QQOTHER');
			await js(d, `document.querySelectorAll('.tab')[${tabA}].click()`);
			await waitFor(d, `return [...document.querySelectorAll('.monaco-editor .view-line')].some((l) => l.textContent.includes('UNDOA')) || null`, 10000, 'tab A shown');
			await ctrl('z');
			const undone = await text();
			if (undone.includes('ZZTYPED')) throw new Error('Ctrl+Z after switching back did not undo the typing');
			if (!undone.includes('UNDOA')) throw new Error('undo went past the pasted message');
			await ctrl('y');
			if (!(await text()).includes('ZZTYPED')) throw new Error('Ctrl+Y did not redo');
			return 'undo and redo kept per tab';
		});
		await r.check('closing a tab with unsaved changes asks first', async () => {
			await paste(d, HL7_V23);
			const before = await js(d, `return document.querySelectorAll('.tab').length`);
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'w', ctrlKey: true, bubbles: true }))`);
			await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]') ? true : null`, 5000, 'confirmation dialog');
			await js(d, `[...document.querySelectorAll('.dialog-footer .btn')].find((b) => !b.classList.contains('btn-primary'))?.click()`);
			await sleep(400);
			const after = await js(d, `return document.querySelectorAll('.tab').length`);
			if (after !== before) throw new Error(`tab closed without confirmation: ${before} -> ${after}`);
			return 'kept after Cancel';
		});

		await r.check('app shortcuts work with the editor focused (Ctrl+L)', async () => {
			// Monaco binds Ctrl+L itself and used to swallow it.
			await paste(d, HL7_V23);
			await js(d, `
				const ta = document.querySelector('.monaco-editor textarea');
				ta.focus();
				ta.dispatchEvent(new KeyboardEvent('keydown', { key: 'l', code: 'KeyL', keyCode: 76, ctrlKey: true, bubbles: true, cancelable: true }));`);
			await waitFor(d, `return document.querySelector('.modal') ? true : null`, 5000, 'Test Case Library');
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`);
			await waitFor(d, `return document.querySelector('.modal') ? null : true`, 5000, 'library closed');
			return 'library opened from the editor';
		});
		await r.check('Escape closes About and Settings', async () => {
			for (const open of ['about', 'settings']) {
				await js(d, open === 'about'
					? `[...document.querySelectorAll('.menu-trigger')].find((x) => /help/i.test(x.textContent))?.click()`
					: `window.dispatchEvent(new KeyboardEvent('keydown', { key: ',', ctrlKey: true, bubbles: true }))`);
				await sleep(350);
				if (open === 'about') await js(d, `[...document.querySelectorAll('.menu-item')].find((x) => /about/i.test(x.textContent))?.click()`);
				await waitFor(d, `return document.querySelector('.modal') ? true : null`, 5000, `${open} dialog`);
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`);
				await waitFor(d, `return document.querySelector('.modal') ? null : true`, 5000, `${open} closed`);
			}
			return 'both closed';
		});
		await r.check('a dialog opened from the editor takes the keys: typing leaves the message alone, Escape closes it, the editor gets the focus back', async () => {
			// The focus stayed in the editor behind the dialog: keys typed
			// "into" Settings went into MSH-10, Tab and Enter edited the
			// message, and the editor took Escape, so the dialog stayed open.
			// Real keys and clicks here: a synthetic Escape on the window
			// never met the editor.
			await paste(d, HL7_V23);
			const text = () => js(d, `return [...document.querySelectorAll('.monaco-editor .view-line')].map((l) => l.textContent).join('\\n')`);
			const clickEditor = async () => {
				for (let attempt = 0; attempt < 3; attempt++) {
					const line = await d.findElement({ css: '.monaco-editor .view-line' });
					await d.actions().move({ origin: line, x: 5, y: 0 }).click().perform();
					await sleep(300);
					if (await js(d, `return !!document.activeElement?.closest('.monaco-editor')`)) return;
				}
				throw new Error('a click in the editor did not give it the focus');
			};
			/** A menu item clicked with the mouse: the menu keeps the editor's focus. */
			const menu = (trigger, label) => async () => {
				const findItem = `const [label] = arguments; return [...document.querySelectorAll('.menu-dropdown .menu-item')].find((i) => (i.querySelector('span')?.textContent ?? i.textContent).trim().startsWith(label)) ?? null`;
				let item = null;
				// A click on the trigger of a menu still open closes it: once more then.
				for (let attempt = 0; attempt < 2 && !item; attempt++) {
					const t = await js(d, `const [trigger] = arguments; return [...document.querySelectorAll('.menu-trigger')].find((x) => x.textContent.trim() === trigger) ?? null`, trigger);
					if (!t) throw new Error(`no ${trigger} menu`);
					await d.actions().move({ origin: t }).click().perform();
					item = await waitFor(d, findItem, 2000, `${trigger} → ${label}`, label).catch(() => null);
				}
				if (!item) throw new Error(`no ${trigger} → ${label}`);
				await d.actions().move({ origin: item }).click().perform();
			};
			const ctrl = (key) => () => d.actions().keyDown(Key.CONTROL).sendKeys(key).keyUp(Key.CONTROL).perform();
			const dialogs = [
				['Settings', ctrl(',')],
				['About', menu('Help', 'About BridgeLab')],
				['Keyboard Shortcuts', menu('Help', 'Keyboard Shortcuts')],
				['Export XSD', menu('Tools', 'Export message schema as XSD')],
				['FHIR rules', menu('Tools', 'FHIR validation rules')],
				['FHIR packages', menu('Tools', 'FHIR profile packages')],
				['Generate', menu('Tools', 'Generate test messages')],
				['Batch validation', menu('Tools', 'Batch validation')],
				['Batch anonymize', menu('Tools', 'Batch anonymize')],
				['Anonymize', menu('Tools', 'Anonymize')],
				// These focus a field of their own (or let go of the focus)
				// before the dialog takes it: closed, they used to leave the
				// focus nowhere instead of in the editor.
				['New from Template', ctrl('n')],
				['Test Case Library', ctrl('l')],
				['Sample Messages', menu('File', 'Sample Messages')],
				['License Activation', menu('Help', 'Activate License')],
				// Last: Settings opens again on its first section, as the
				// checks after this one expect.
				['Settings from the Edit menu', menu('Edit', 'Settings')],
			];
			const modal = `[...document.querySelectorAll('.modal-overlay, .modal-backdrop, [aria-modal="true"]')]`;
			await clickEditor();
			const before = await text();
			const done = [];
			for (const [name, open] of dialogs) {
				try {
					await clickEditor();
					await open();
					await waitFor(d, `return ${modal}.length ? true : null`, 5000, `${name} open`);
					await sleep(400);
					const focus = await js(d, `
						const boxes = [...document.querySelectorAll('[aria-modal="true"]')];
						const a = document.activeElement;
						return { inside: boxes.some((b) => b.contains(a)), editor: !!a?.closest('.monaco-editor'), at: a ? a.tagName + '.' + String(a.className).split(' ')[0] : null };`);
					if (!focus.inside) throw new Error(`${name}: the focus is not in the dialog (${focus.at})`);
					await d.actions().sendKeys('zq').perform();
					const inDialog = `return [...document.querySelectorAll('[aria-modal="true"]')].some((b) => b.contains(document.activeElement))`;
					await d.actions().sendKeys(Key.TAB).perform();
					await sleep(200);
					if (!(await js(d, inDialog))) throw new Error(`${name}: Tab left the dialog`);
					// Back past the first control: round to the last one.
					for (let i = 0; i < 2; i++) await d.actions().keyDown(Key.SHIFT).sendKeys(Key.TAB).keyUp(Key.SHIFT).perform();
					await sleep(200);
					if (!(await js(d, inDialog))) throw new Error(`${name}: Shift+Tab left the dialog`);
					await d.actions().sendKeys(Key.ESCAPE).perform();
					await waitFor(d, `return ${modal}.length ? null : true`, 5000, `${name} closed by Escape`);
					const after = await text();
					if (after !== before) throw new Error(`${name}: the message changed: ${JSON.stringify(after.slice(0, 120))}`);
					const back = await js(d, `return !!document.activeElement?.closest('.monaco-editor')`);
					if (!back) throw new Error(`${name}: the focus did not go back to the editor`);
					done.push(name);
				} finally {
					// A failed step leaves no dialog for the next one.
					for (let i = 0; i < 3 && (await js(d, `return ${modal}.length`)); i++) {
						await js(d, `${modal}.pop()?.querySelector('.modal-close, .close-btn, .close-x')?.click()`);
						await sleep(300);
					}
				}
			}
			return `${done.length} dialogs: ${done.join(', ')}`;
		});
		await r.check('a middle click on the e-mail link in About opens the mail client and leaves the window alone', async () => {
			// Only a left click was taken: a middle click loaded mailto: in
			// the app's own window, which then showed "The URL can't be shown".
			await stubIpc(['open_external']);
			try {
				await js(d, `[...document.querySelectorAll('.menu-trigger')].find((x) => /help/i.test(x.textContent))?.click()`);
				await sleep(350);
				await js(d, `[...document.querySelectorAll('.menu-item')].find((x) => /about/i.test(x.textContent))?.click()`);
				await waitFor(d, `return document.querySelector('.modal a[href^="mailto:"]') ? true : null`, 5000, 'About with its e-mail link');
				const cancelled = await js(d, `
					const a = document.querySelector('.modal a[href^="mailto:"]');
					return !a.dispatchEvent(new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 }));`);
				const calls = await waitFor(d, `return window.__blStub.calls.length ? window.__blStub.calls : null`, 5000, 'the opener');
				await sleep(500);
				const still = await js(d, `return { href: location.href, shell: !!document.querySelector('.menu-trigger') }`);
				if (!cancelled) throw new Error('the middle click was left to the webview');
				if (calls[0].args?.url !== 'mailto:info@techemv.it') throw new Error(`opener: ${JSON.stringify(calls)}`);
				if (!still.shell || /^mailto:|^about:/.test(still.href)) throw new Error(`window: ${JSON.stringify(still)}`);
				return `opener got ${calls[0].args.url}; window still at ${still.href}`;
			} finally {
				await unstubIpc();
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`);
				await waitFor(d, `return document.querySelector('.modal') ? null : true`, 5000, 'About closed').catch(() => {});
			}
		});
		await r.check('editor settings for suggestions, occurrences, links and sticky scroll are saved', async () => {
			const openSettings = async () => {
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: ',', ctrlKey: true, bubbles: true }))`);
				await waitFor(d, `return document.getElementById('s-wordsugg') ? true : null`, 5000, 'Settings → Editor');
				await sleep(800); // let it load the saved values before changing them
			};
			const read = () => js(d, `
				const box = (t) => [...document.querySelectorAll('.setting-check label')].find((l) => l.textContent.includes(t))?.querySelector('input')?.checked;
				return { sugg: document.getElementById('s-wordsugg').value, occ: box('occurrences'), links: box('Clickable links'), sticky: box('Sticky scroll') };`);
			const set = (want) => js(d, `
				const want = ${JSON.stringify(want)};
				const box = (t) => [...document.querySelectorAll('.setting-check label')].find((l) => l.textContent.includes(t))?.querySelector('input');
				for (const [t, v] of [['occurrences', want.occ], ['Clickable links', want.links], ['Sticky scroll', want.sticky]]) {
					const b = box(t); if (b && b.checked !== v) b.click();
				}
				const sel = document.getElementById('s-wordsugg'); sel.value = want.sugg; sel.dispatchEvent(new Event('change', { bubbles: true }));
				document.querySelector('.modal .btn-primary').click();`);
			await openSettings();
			const before = await read();
			if (before.sugg !== 'currentDocument' || before.occ !== true || before.links !== true || before.sticky !== false) {
				throw new Error(`unexpected defaults: ${JSON.stringify(before)}`);
			}
			const changed = { sugg: 'off', occ: false, links: false, sticky: true };
			await set(changed);
			await waitFor(d, `return document.getElementById('s-wordsugg') ? null : true`, 5000, 'Settings closed');
			const stored = await js(d, `return Promise.all(['editor_word_suggestions', 'editor_occurrences', 'editor_links', 'editor_sticky_scroll'].map((key) => window.__TAURI_INTERNALS__.invoke('get_preference', { key })))`);
			if (JSON.stringify(stored) !== JSON.stringify(['off', 'false', 'false', 'true'])) throw new Error(`stored: ${JSON.stringify(stored)}`);
			await openSettings();
			// The dialog loads the saved values after it opens.
			const want = JSON.stringify(changed);
			const after = await waitFor(d, `
				const box = (t) => [...document.querySelectorAll('.setting-check label')].find((l) => l.textContent.includes(t))?.querySelector('input')?.checked;
				const v = JSON.stringify({ sugg: document.getElementById('s-wordsugg').value, occ: box('occurrences'), links: box('Clickable links'), sticky: box('Sticky scroll') });
				return v === ${JSON.stringify(want)} ? v : null;`, 5000, 'saved values shown').catch(async () => JSON.stringify(await read()));
			if (after !== want) throw new Error(`reopened: ${after}`);
			// Back to the defaults, for the checks that follow.
			await set(before);
			await waitFor(d, `return document.getElementById('s-wordsugg') ? null : true`, 5000, 'Settings closed');
			return 'saved, reloaded and restored';
		});
		await r.check('native controls follow the theme (color-scheme)', async () => {
			// Without it, WebKitGTK drew every <select> as a light widget
			// under the dark theme's light text: the values were unreadable.
			const state = () => js(d, `return {
				theme: document.documentElement.getAttribute('data-theme') || 'dark',
				scheme: getComputedStyle(document.documentElement).colorScheme,
			}`);
			const pick = async (label) => {
				await js(d, `[...document.querySelectorAll('.menu-trigger')].find((x) => /view/i.test(x.textContent))?.click()`);
				await sleep(350);
				await js(d, `const [label] = arguments; [...document.querySelectorAll('.menu-item')].find((x) => x.textContent.trim() === label)?.click()`, label);
				await sleep(300);
				return state();
			};
			const start = await state();
			const light = await pick('Light');
			const dark = await pick('Dark');
			if (start.theme === 'light') await pick('Light');
			const bad = [start, light, dark].filter((s) => s.scheme !== s.theme);
			if (light.theme !== 'light' || dark.theme !== 'dark') throw new Error(`theme switch: ${JSON.stringify([light, dark])}`);
			if (bad.length) throw new Error(`color-scheme does not follow: ${JSON.stringify(bad)}`);
			return `${start.theme} start; light → ${light.scheme}, dark → ${dark.scheme}`;
		});
		await r.check('resetting a shortcut whose key moved elsewhere asks, then moves it back', async () => {
			// The reset next to an entry used to write its default key even
			// when another action had it: both showed Ctrl+O, and Ctrl+O only
			// ever opened the file dialog.
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: ',', ctrlKey: true, bubbles: true }))`);
			await waitFor(d, `return document.querySelector('.settings-nav') ? true : null`, 5000, 'Settings');
			try {
				await js(d, `[...document.querySelectorAll('.settings-nav .nav-item')].find((b) => /shortcut/i.test(b.textContent))?.click()`);
				await waitFor(d, `return document.querySelectorAll('.shortcut-row').length > 10 ? true : null`, 5000, 'Settings → Keyboard Shortcuts');
				await sleep(500); // the editor loads the saved bindings when it opens
				/** The row of the shortcut named by the script's first argument. */
				const row = `[...document.querySelectorAll('.shortcut-row')].find((r) => r.querySelector('.shortcut-label')?.textContent.trim() === arguments[0])`;
				const keysOf = (label) => js(d, `return ${row}?.querySelector('.binding, .capture-keys')?.textContent.trim() ?? null`, label);
				const before = { open: await keysOf('Open File'), validate: await keysOf('Validate') };
				if (before.open !== 'Ctrl+O' || before.validate !== 'F6') throw new Error(`not the defaults: ${JSON.stringify(before)}`);
				// Give Ctrl+O to Validate, with Reassign.
				await js(d, `${row}.querySelector('.binding').click()`, 'Validate');
				await js(d, `(document.activeElement || document.body).dispatchEvent(new KeyboardEvent('keydown', { key: 'o', ctrlKey: true, bubbles: true, cancelable: true }))`);
				await waitFor(d, `return ${row}?.querySelector('.conflict')?.textContent.includes('Open File') ? true : null`, 5000, 'conflict warning', 'Validate');
				await js(d, `${row}.querySelector('.capture-area .btn-primary').click()`, 'Validate');
				await sleep(300);
				const moved = { open: await keysOf('Open File'), validate: await keysOf('Validate') };
				if (moved.validate !== 'Ctrl+O' || moved.open !== '(none)') throw new Error(`after Reassign: ${JSON.stringify(moved)}`);
				// The reset next to Open File asks first: its key is Validate's now.
				await js(d, `${row}.querySelector('.reset-btn').click()`, 'Open File');
				const warning = await waitFor(d, `return ${row}?.querySelector('.capture-area .conflict')?.textContent.trim() ?? null`, 5000, 'reset asks', 'Open File');
				if (!warning.includes('Validate')) throw new Error(`warning: ${warning}`);
				if (await keysOf('Validate') !== 'Ctrl+O') throw new Error('the reset changed Validate before it was confirmed');
				await js(d, `${row}.querySelector('.capture-area .btn-primary').click()`, 'Open File');
				await sleep(300);
				const back = { open: await keysOf('Open File'), validate: await keysOf('Validate') };
				if (back.open !== 'Ctrl+O' || back.validate !== '(none)') throw new Error(`after reset: ${JSON.stringify(back)}`);
				const stored = JSON.parse(await js(d, `return window.__TAURI_INTERNALS__.invoke('get_preference', { key: 'shortcuts_json' })`));
				if (stored['file.open'] !== 'Ctrl+O' || stored['tools.validate'] !== '') throw new Error(`stored: ${JSON.stringify(stored)}`);
				// Validate's F6 is free: its reset applies at once. Defaults again.
				await js(d, `${row}.querySelector('.reset-btn').click()`, 'Validate');
				await sleep(300);
				const restored = await keysOf('Validate');
				if (restored !== 'F6') throw new Error(`Validate reset to ${restored}`);
				return `reset asked (“${warning}”), moved Ctrl+O back; stored ${stored['file.open']} / ${JSON.stringify(stored['tools.validate'])}`;
			} finally {
				// Escape leaves a capture first, then closes Settings.
				for (let i = 0; i < 3; i++) {
					if (!(await js(d, `return !!document.querySelector('.settings-nav')`))) break;
					await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`);
					await sleep(300);
				}
			}
		});
		await r.check('a reload asks first while the newest edits are not in the saved session', async () => {
			// Nothing in the app reloads the page, but a reload with session
			// restore off dropped every unsaved tab without a question, and
			// with it on the edits the autosave had not written yet.
			const unload = `
				const e = document.createEvent('BeforeUnloadEvent');
				e.initEvent('beforeunload', false, true);
				window.dispatchEvent(e);
				return e.defaultPrevented || !!e.returnValue;`;
			await js(d, `
				if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
				const dt = new DataTransfer();
				dt.setData('text/plain', 'MSH|^~\\\\&|A|B|C|D|20240101||ADT^A01|RELOAD|P|2.5\\rPID|1||1||Unsaved^Edit\\r');
				document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));`);
			// Within the autosave's 0.8 s pause: the new tab is not saved yet.
			const pending = await js(d, unload);
			// Once it is, restore (on in a fresh profile) brings it back.
			await waitFor(d, `return (() => { ${unload} })() ? null : true`, 10000, 'the autosave to write the session');
			if (!pending) throw new Error('a reload right after an edit did not ask');
			return 'asks while the autosave is pending; not once the session holds the tab';
		});
		await r.check('Save As asks for the file type of the document', async () => {
			// FHIR tabs were offered "HL7 Messages (*.hl7)" and "Untitled": on
			// Windows a Patient saved as "patient" became patient.hl7.
			await stubIpc(['plugin:dialog|save']);
			try {
				const asked = {};
				for (const [kind, text] of [
					['FHIR JSON', PATIENT],
					['FHIR XML', '<Patient xmlns="http://hl7.org/fhir"><id value="x1"/><gender value="male"/></Patient>'],
					['HL7', HL7_V23],
				]) {
					await paste(d, text);
					await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'S', ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true }))`);
					await waitFor(d, `return window.__blStub.calls.length ? true : null`, 5000, `the ${kind} save dialog`);
					const [call] = await ipcCalls(); // and cleared for the next document
					asked[kind] = call.args?.options;
				}
				const want = { 'FHIR JSON': 'json', 'FHIR XML': 'xml', HL7: 'hl7' };
				for (const [kind, ext] of Object.entries(want)) {
					const o = asked[kind];
					const first = o?.filters?.[0]?.extensions?.join(',');
					const last = o?.filters?.at(-1)?.extensions?.join(',');
					if (first !== ext || last !== '*' || !o.defaultPath?.endsWith(`.${ext}`)) {
						throw new Error(`${kind}: ${JSON.stringify(o)}`);
					}
				}
				return Object.entries(asked).map(([k, o]) => `${k} → ${o.filters[0].name} (*.${o.filters[0].extensions[0]}), ${o.defaultPath}`).join('; ');
			} finally {
				await unstubIpc();
			}
		});
		await r.check('a link in the editor opens in the browser from its hover', async () => {
			// The editor opened its links with window.open, which the webview
			// refuses: "Clickable links (Ctrl+click)" and the hover's "Follow
			// link" did nothing. (WebDriver cannot hold Ctrl through a click,
			// so the hover link stands in for Ctrl+click: both end in the
			// same opener.)
			await paste(d, 'MSH|^~\\&|S|F|R|F|20240101||ADT^A01|LINK|P|2.5\rOBX|1|TX|||See http://bl-e2e.invalid/report for the report\r');
			await stubIpc(['open_external']);
			try {
				await waitFor(d, `return document.querySelector('.monaco-editor .detected-link') ? true : null`, 15000, 'the underlined link');
				await d.actions({ async: true }).move({ origin: await d.findElement({ css: '.monaco-editor .detected-link' }) }).perform();
				await waitFor(d, `return [...document.querySelectorAll('.monaco-hover a')].some((a) => /follow link/i.test(a.textContent)) || null`, 10000, '"Follow link" in the hover');
				await d.findElement({ xpath: "//*[contains(@class,'monaco-hover')]//a[contains(., 'Follow link')]" }).click();
				const calls = await waitFor(d, `return window.__blStub.calls.length ? window.__blStub.calls : null`, 5000, 'the opener');
				if (!String(calls[0].args?.url).startsWith('http://bl-e2e.invalid/report')) throw new Error(`opener: ${JSON.stringify(calls)}`);
				return `opener got ${calls[0].args.url}`;
			} finally {
				await unstubIpc();
				await d.actions({ async: true }).move({ x: 5, y: 5 }).perform().catch(() => {});
			}
		});
		await r.check('a launch file that does not exist is reported', async () => {
			const path = `${tmpdir()}/bl-e2e-missing-${process.pid}.hl7`;
			await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
			const text = await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]')?.textContent ?? null`, 10000, 'error dialog');
			await js(d, `document.querySelector('.dialog-footer .btn-primary')?.click()`);
			await sleep(300);
			if (!text.includes(path)) throw new Error(`dialog: ${text.slice(0, 120)}`);
			return 'reported';
		});
		await r.check('Save asks before overwriting a file changed by another program', async () => {
			const path = `${tmpdir()}/bl-e2e-ext-${process.pid}.hl7`;
			const mine = 'MSH|^~\\&|A|B|C|D|20240101||ADT^A01|MINE|P|2.5\rPID|1||1||Old^One\r';
			const theirs = 'MSH|^~\\&|A|B|C|D|20240101||ADT^A08|THEIRS|P|2.5\rPID|1||1||New^Name^Longer\r';
			writeFileSync(path, mine);
			try {
				await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
				await waitFor(d, `return [...document.querySelectorAll('.monaco-editor .view-line')].some((l) => l.textContent.includes('MINE')) ? true : null`, 10000, 'file open');
				writeFileSync(path, theirs);
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true }))`);
				await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]') ? true : null`, 5000, 'overwrite question');
				await js(d, `[...document.querySelectorAll('.dialog-footer .btn')].find((b) => !b.classList.contains('btn-primary'))?.click()`);
				await sleep(500);
				const disk = readFileSync(path, 'utf8');
				if (!disk.includes('THEIRS')) throw new Error('the newer file was overwritten');
				return 'asked; Cancel kept the newer file';
			} finally {
				rmSync(path, { force: true });
			}
		});

		await r.check('a long field is folded in the editor and Save keeps the file intact', async () => {
			// Save used to write the "{...N bytes}" placeholder over the file.
			const b64 = Buffer.from(Array.from({ length: 3840 }, (_, i) => (i * 37) % 256)).toString('base64');
			const msg = [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|MSGF|P|2.5',
				'PID|1||12345^^^FAC^MR||Smith^Jane||19900515|F',
				`OBX|1|ED|PDF^Report||^application^pdf^Base64^${b64}||||||F`,
			].join('\r') + '\r';
			const path = `${tmpdir()}/bl-e2e-fold-${process.pid}.hl7`;
			writeFileSync(path, msg);
			try {
				await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
				const label = await waitFor(d, `
					const c = document.querySelector('.monaco-editor .bl-fold');
					return c ? c.textContent : null;`, 15000, 'folded chip');
				if (!/Base64\s·\s5\.0\sKB/.test(label)) throw new Error(`chip: ${label}`);
				await js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true }))`);
				await sleep(1500);
				const after = readFileSync(path, 'utf8');
				if (after !== msg) throw new Error(`file changed on save: ${msg.length} -> ${after.length} bytes`);
				// Clicking the chip expands it in place.
				await d.findElement({ css: '.monaco-editor .bl-fold' }).click();
				await waitFor(d, `return document.querySelector('.monaco-editor .bl-fold') ? null : true`, 5000, 'chip expanded');
				return `${label}; saved ${after.length} bytes unchanged; chip expands on click`;
			} finally {
				rmSync(path, { force: true });
			}
		});
		await r.check('a note written like a fold chip is saved as written, not as another tab\'s folded field', async () => {
			// Chips were numbered from #1 and known by their text alone: a
			// note reading "⟨Base64 · 5.0 KB #1⟩" in one patient's file was
			// saved with another patient's attachment, open in another tab,
			// in its place.
			const b64 = Buffer.from(Array.from({ length: 3840 }, (_, i) => (i * 53) % 256)).toString('base64');
			const alpha = [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|ALPHA|P|2.5',
				'PID|1||111^^^FAC^MR||Alpha^Anna',
				`OBX|1|ED|PDF^Report||^application^pdf^Base64^${b64}||||||F`,
			].join('\r') + '\r';
			// Repetitions, each one short: a run longer than the fold
			// threshold would be folded itself and hide the notes.
			const notes = Array.from({ length: 200 }, (_, i) => `⟨Base64 · 5.0 KB #${i + 1}⟩`).join('~');
			const charlie = [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|CHARLIE|P|2.5',
				'PID|1||333^^^FAC^MR||Charlie^Carl',
				`NTE|1||see ${notes}`,
			].join('\r') + '\r';
			const pathA = `${tmpdir()}/bl-e2e-chip-a-${process.pid}.hl7`;
			const pathC = `${tmpdir()}/bl-e2e-chip-c-${process.pid}.hl7`;
			writeFileSync(pathA, alpha);
			writeFileSync(pathC, charlie);
			const openFile = async (path) => {
				const name = path.split('/').pop();
				await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
				await waitFor(d, `return document.querySelector('.tab.active')?.textContent.includes(${JSON.stringify(name)}) || null`, 15000, `${name} in a tab`);
				await sleep(800);
			};
			const closeTab = async () => {
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'w', ctrlKey: true, bubbles: true, cancelable: true }))`);
				await sleep(400);
				await js(d, `document.querySelector('.dialog[role="alertdialog"] .dialog-footer .btn-primary')?.click()`);
				await sleep(300);
			};
			try {
				await openFile(pathA);
				const chip = await waitFor(d, `return document.querySelector('.monaco-editor .bl-fold')?.textContent ?? null`, 15000, "Alpha's folded attachment");
				await openFile(pathC);
				// An edit, then Save: the file is written from the editor's text.
				await js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
				await d.actions().keyDown(Key.CONTROL).sendKeys(Key.HOME).keyUp(Key.CONTROL).perform();
				await d.actions().sendKeys(Key.END).perform();
				await d.actions().sendKeys('Z').perform();
				await sleep(300);
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true }))`);
				await waitFor(d, `return document.querySelector('.tab.active .tab-modified-dot') ? null : true`, 15000, 'the save');
				const saved = readFileSync(pathC, 'utf8');
				const want = charlie.replace('|P|2.5\r', '|P|2.5Z\r');
				if (saved.includes(b64.slice(0, 40))) throw new Error(`Charlie's file was saved with Alpha's attachment (${charlie.length} -> ${saved.length} bytes)`);
				if (saved !== want) throw new Error(`saved ${saved.length} bytes, expected ${want.length}: ${JSON.stringify(saved.slice(0, 120))}`);
				return `Alpha's chip ${chip}; Charlie saved as written with the edit (${saved.length} bytes)`;
			} finally {
				await closeTab();
				await closeTab();
				rmSync(pathA, { force: true });
				rmSync(pathC, { force: true });
			}
		});

		/** Expand segment `seg` in the tree (if it is not) and return the
		 *  position of field `f`'s {...} button and of its row, once drawn. */
		const cutFieldButton = async (seg, f) => {
			await js(d, `
				const row = document.querySelector('[data-node-id="seg${seg}"]');
				if (row && row.getAttribute('aria-expanded') !== 'true') row.click();`);
			return waitFor(d, `
				const b = document.querySelector('[data-node-id="seg${seg}.f${f}"] .truncated-btn');
				if (!b) return null;
				const r = b.getBoundingClientRect(), p = b.closest('.tree-node').getBoundingClientRect();
				return { btn: [Math.round(r.left), Math.round(r.right)], row: [Math.round(p.left), Math.round(p.right)] };`,
			10000, `{...} button on seg${seg}.f${f}`);
		};

		await r.check('the {...} button of a cut field is on screen at the default tree width', async () => {
			// It sat inside the value text, which is clipped: a cut value's
			// 55-character preview pushed it past the edge of the 350 px tree.
			const b64 = Buffer.from(Array.from({ length: 225 }, (_, i) => (i * 53) % 256)).toString('base64');
			await paste(d, [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|MSGB|P|2.5',
				'PID|1||12345^^^FAC^MR||Smith^Jane',
				`OBX|1|ED|PDF^Report||^AP^PDF^Base64^${b64}||||||F`,
			].join('\r'));
			const box = await cutFieldButton(2, 5);
			if (box.btn[0] < box.row[0] || box.btn[1] > box.row[1]) throw new Error(`button at ${box.btn} outside its row ${box.row}`);
			// A real click: WebDriver refuses an element that cannot be seen.
			await d.findElement({ css: '[data-node-id="seg2.f5"] .truncated-btn' }).click();
			const len = await waitFor(d, `return document.querySelector('.modal-body pre')?.textContent.length ?? null`, 5000, 'Full Field Content');
			await closeModal(d);
			if (len < b64.length) throw new Error(`the window shows ${len} characters`);
			return `button at x ${box.btn.join('-')}, row ${box.row.join('-')}; opens ${len} characters`;
		});

		await r.check('a 5 MB field opens in the full-value window at once, and Copy copies all of it', async () => {
			// The whole value went into one <pre>: 10 s with the window frozen
			// in WebKitGTK. Only its start is drawn now.
			const value = '^application^pdf^Base64^' + Buffer.alloc(3932160, 7).toString('base64'); // 5 MB of base64
			// OBX is segment 3 here, so the previous check's tree (OBX at 2)
			// cannot stand in for this one.
			const msg = [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|MSG5M|P|2.5',
				'PID|1||12345^^^FAC^MR||Smith^Jane||19900515|F',
				'OBR|1||ORD5M|PDF^Report',
				`OBX|1|ED|PDF^Report||${value}||||||F`,
			].join('\r') + '\r';
			// "65,536" / "65.536" / "65 536": the note follows the system locale.
			const grouped = (n) => new RegExp(String(n).replace(/\B(?=(\d{3})+(?!\d))/g, '\\D?'));
			const path = `${tmpdir()}/bl-e2e-5mb-${process.pid}.hl7`;
			writeFileSync(path, msg);
			try {
				await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
				await waitFor(d, `return document.querySelector('.tab.active')?.textContent.includes('bl-e2e-5mb') && document.querySelector('[data-node-id="seg3"]') ? true : null`, 20000, '5 MB file open');
				await cutFieldButton(3, 5);
				// Copy goes to the system clipboard: count what it is given.
				await js(d, `window.__blCopied = null; navigator.clipboard.writeText = (t) => { window.__blCopied = t.length; return Promise.resolve(); };`);
				const t0 = Date.now();
				await js(d, `document.querySelector('[data-node-id="seg3.f5"] .truncated-btn').click()`);
				const shown = await waitFor(d, `
					const pre = document.querySelector('.modal-body pre');
					return pre ? { chars: pre.textContent.length, note: document.querySelector('.modal-info.cut')?.textContent.trim() ?? '' } : null;`,
				30000, 'Full Field Content');
				const ms = Date.now() - t0;
				await js(d, `[...document.querySelectorAll('.modal-footer .btn')].find((b) => /copy/i.test(b.textContent))?.click()`);
				const copied = await waitFor(d, `return window.__blCopied`, 5000, 'copy');
				await closeModal(d);
				// 65,536 characters and the "…" after them.
				if (shown.chars > 65537) throw new Error(`${shown.chars} characters drawn`);
				if (!grouped(65536).test(shown.note) || !grouped(value.length).test(shown.note)) throw new Error(`note: ${shown.note}`);
				if (copied !== value.length) throw new Error(`copied ${copied} of ${value.length} characters`);
				return `${shown.chars} characters drawn in ${ms} ms; “${shown.note}”; copied ${copied}`;
			} finally {
				rmSync(path, { force: true });
			}
		});

		await r.check('the segment grid lists every OBX as a row', async () => {
			await paste(d, [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|MSG2|P|2.5',
				'PID|1||12345^^^FAC^MR||Smith^Jane',
				'OBR|1||ORD1|CBC^Blood count',
				'OBX|1|NM|WBC^Leukocytes||6.1|10*9/L|4.0-10.0|N|||F',
				'OBX|2|NM|HGB^Hemoglobin||10.2|g/dL|12.0-16.0|L|||F',
				'OBX|3|NM|PLT^Platelets||250|10*9/L|150-400|N|||F',
			].join('\r'));
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'G', ctrlKey: true, shiftKey: true, bubbles: true }))`);
			const n = await waitFor(d, `
				const rows = document.querySelectorAll('.grid-table .grid-row').length;
				return rows >= 3 ? rows : null;
			`, 15000, 'grid rows');
			const info = await js(d, `return {
				seg: document.querySelector('.grid-table .col-pos')?.textContent.trim(),
				desc: [...document.querySelectorAll('.grid-table .desc')].map((e) => e.textContent.trim()),
			}`);
			if (!info.seg?.startsWith('OBX-')) throw new Error(`first column ${info.seg}`);
			if (n !== 3) throw new Error(`${n} rows`);
			// Close the panel again so later checks see the usual layout.
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'G', ctrlKey: true, shiftKey: true, bubbles: true }))`);
			return `${n} OBX rows; codes: ${info.desc.slice(0, 3).join(', ')}`;
		});

		await r.check('the segment grid of 5,000 OBX draws the rows in view, and waits behind another panel', async () => {
			// Drawn whole, 5,000 OBX took 15 s to open (20,000 ran the window
			// out of memory), and every re-parse drew them all again even
			// with another bottom panel in front.
			const toggleGrid = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'G', ctrlKey: true, shiftKey: true, bubbles: true }))`;
			const toggleInterpretation = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'E', ctrlKey: true, shiftKey: true, bubbles: true }))`;
			const obx = Array.from({ length: 5000 }, (_, i) => `OBX|${i + 1}|NM|GLU^Glucose^LN||${100 + (i % 50)}|mg/dL|70-110|${i % 2 ? 'H' : 'N'}|||F`);
			await paste(d, ['MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|GRID5K|P|2.5', 'PID|1||12345^^^FAC^MR||Smith^Jane', 'OBR|1||ORD1|GLU^Glucose', ...obx].join('\r'));
			await waitFor(d, `return document.querySelectorAll('.tree-node, [data-node-id]').length > 0 || null`, 15000, 'the message parsed');
			// Every IPC request from now on, let through.
			await js(d, `
				const w = window.__blWatch ?? (window.__blWatch = { real: window.fetch });
				w.calls = [];
				window.fetch = function (input, init) {
					const url = decodeURIComponent(typeof input === 'string' ? input : input.url);
					const m = /^(?:ipc:\\/\\/localhost|https?:\\/\\/ipc\\.localhost)\\/(.+)$/.exec(url);
					if (m) w.calls.push(m[1]);
					return w.real.apply(this, arguments);
				};`);
			const calls = () => js(d, `const c = window.__blWatch?.calls ?? []; if (window.__blWatch) window.__blWatch.calls = []; return c;`);
			try {
				const started = Date.now();
				await js(d, toggleGrid);
				await waitFor(d, `return document.querySelectorAll('.grid-row').length > 0 && /5\\D?000 of 5\\D?000/.test(document.querySelector('.grid-count')?.textContent ?? '') || null`, 30000, 'the first rows of 5,000');
				const ms = Date.now() - started;
				const opened = await js(d, `return {
					rows: document.querySelectorAll('.grid-row').length,
					count: document.querySelector('.grid-count')?.textContent.trim() ?? '',
				}`);
				if (opened.rows > 200) throw new Error(`${opened.rows} rows drawn`);
				if (!/5\D?000 of 5\D?000/.test(opened.count)) throw new Error(`count: ${opened.count}`);
				if (ms > 5000) throw new Error(`the grid took ${ms} ms to open`);
				// The last row, scrolled to.
				await js(d, `const s = document.querySelector('.grid-scroll'); s.scrollTop = s.scrollHeight;`);
				const end = await waitFor(d, `
					const n = [...document.querySelectorAll('.grid-row .idx')].map((e) => e.textContent.trim());
					return n.includes('5000') ? n.length : null;`, 5000, 'the last row');
				if (end > 200) throw new Error(`${end} rows drawn at the end`);
				// Another panel in front, then an edit: the message is parsed
				// again, the grid behind is neither fetched nor drawn.
				await js(d, toggleInterpretation);
				await waitFor(d, `return /interpretation/i.test(document.querySelector('.panel-tab.active')?.textContent ?? '') || null`, 5000, 'the interpretation panel in front');
				await sleep(1500);
				await calls();
				await js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
				await d.actions().keyDown(Key.CONTROL).sendKeys(Key.END).keyUp(Key.CONTROL).perform();
				await d.actions().sendKeys('7').perform();
				await sleep(3500);
				const behind = await calls();
				if (!behind.includes('parse_message')) throw new Error(`no re-parse after the edit: ${behind.join(', ')}`);
				const gridCalls = behind.filter((c) => c === 'get_segment_grid' || c === 'get_segment_counts');
				if (gridCalls.length) throw new Error(`the hidden grid was fetched: ${gridCalls.join(', ')}`);
				// In front again: fetched for the new text.
				await js(d, `[...document.querySelectorAll('.panel-tab')].find((b) => /segment grid/i.test(b.textContent))?.click()`);
				await waitFor(d, `return (window.__blWatch?.calls ?? []).includes('get_segment_grid') || null`, 10000, 'the grid fetched when shown');
				await waitFor(d, `return document.querySelectorAll('.grid-row').length > 0 || null`, 10000, 'its rows');
				return `opened in ${ms} ms with ${opened.rows} of 5,000 rows drawn (${opened.count}); ${end} at the end; behind another panel an edit fetched ${behind.length} requests, none for the grid`;
			} finally {
				await js(d, `if (window.__blWatch) { window.fetch = window.__blWatch.real; delete window.__blWatch; }`);
				if (await js(d, `return !!document.querySelector('.grid-panel')`)) await js(d, toggleGrid);
				if (await js(d, `return !!document.querySelector('.interp-panel')`)) await js(d, toggleInterpretation);
			}
		});

		await r.check('"Show all … in a table" opens the grid on that segment after the tab changed behind another panel', async () => {
			// Behind another bottom panel the grid keeps the counts of the
			// message it showed last. A segment asked for from the tree that
			// this message did not have was looked for in them, not found,
			// and the grid came to the front on the segment it showed before.
			const toggleGrid = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'G', ctrlKey: true, shiftKey: true, bubbles: true }))`;
			const toggleInterpretation = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'E', ctrlKey: true, shiftKey: true, bubbles: true }))`;
			/** The tree row of segment `code`: embed after `const [code] = arguments;`. */
			const segmentRow = `[...document.querySelectorAll('.tree-node.segment:not(.placeholder)')].find((r) => r.querySelector('.label')?.textContent.trim().startsWith(code))`;
			const gridState = `return {
				seg: document.querySelector('#grid-seg')?.value ?? null,
				head: document.querySelector('.grid-head [role="columnheader"]:not(.idx) .col-pos')?.textContent.trim() ?? null,
				rows: document.querySelectorAll('.grid-row').length,
				front: document.querySelector('.panel-tab.active')?.textContent.trim() ?? null,
			}`;
			const gridOn = async (code, rows) => {
				try {
					return await waitFor(d, `const [head, rows] = arguments; const s = (() => { ${gridState} })();
						return s.head === head && s.rows === rows && /segment grid/i.test(s.front ?? '') ? s : null;`, 10000, `the grid on ${code}`, `${code}-1`, rows);
				} catch (e) {
					throw new Error(`${e.message}: ${JSON.stringify(await js(d, gridState))}`);
				}
			};
			const showAllInTable = async (code) => {
				await waitFor(d, `const [code] = arguments; return ${segmentRow} ? true : null`, 10000, `the ${code} row in the tree`, code);
				await js(d, `const [code] = arguments; ${segmentRow}.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 50, clientY: 50 }))`, code);
				await sleep(300);
				const label = `Show all ${code} in a table`;
				const hit = await js(d, `const [label] = arguments; const b = [...document.querySelectorAll('.context-menu-item')].find((x) => x.textContent.includes(label)); if (!b) return false; b.click(); return true;`, label);
				if (!hit) throw new Error(`no "${label}" in the context menu`);
			};
			const interpretationInFront = async () => {
				await js(d, `[...document.querySelectorAll('.panel-tab')].find((b) => /interpretation/i.test(b.textContent))?.click()`);
				await waitFor(d, `return /interpretation/i.test(document.querySelector('.panel-tab.active')?.textContent ?? '') || null`, 5000, 'the interpretation panel in front');
			};
			await paste(d, ['MSH|^~\\&|A|B|C|D|20240101||ADT^A01|GRIDREQA|P|2.5', 'EVN|A01|20240101', 'PID|1||123^^^H^MR||Doe^John', 'PV1|1|I|W^1^A'].join('\r'));
			await waitFor(d, `const [code] = arguments; return ${segmentRow} ? true : null`, 15000, 'the ADT parsed', 'PV1');
			const adtTab = await js(d, `return [...document.querySelectorAll('.tab')].findIndex((t) => t.classList.contains('active'))`);
			try {
				await js(d, toggleGrid);
				await waitFor(d, `return document.querySelectorAll('.grid-row').length > 0 || null`, 15000, 'the grid');
				await js(d, `const s = document.querySelector('#grid-seg'); s.value = 'PID'; s.dispatchEvent(new Event('change', { bubbles: true }));`);
				await gridOn('PID', 1);
				await js(d, toggleInterpretation);
				await waitFor(d, `return /interpretation/i.test(document.querySelector('.panel-tab.active')?.textContent ?? '') || null`, 5000, 'the interpretation panel in front');
				// A new tab, while the grid is behind: an ORU, with no EVN or PV1
				// and three OBX.
				await paste(d, ['MSH|^~\\&|LAB|FAC|EHR|FAC|20240101||ORU^R01|GRIDREQB|P|2.5', 'PID|1||123^^^H^MR||Doe^John', 'OBR|1||ORD1|CBC^Blood count', 'OBX|1|NM|WBC^Leukocytes||6.1', 'OBX|2|NM|HGB^Hemoglobin||10.2', 'OBX|3|NM|PLT^Platelets||250'].join('\r'));
				await showAllInTable('OBX');
				const obx = await gridOn('OBX', 3);
				// Back to the ADT's tab, again behind the Interpretation: PV1,
				// which the ORU the grid loaded last does not have.
				await interpretationInFront();
				await js(d, `document.querySelectorAll('.tab')[${adtTab}].click()`);
				await showAllInTable('PV1');
				const pv1 = await gridOn('PV1', 1);
				return `after a new tab: ${obx.head}, ${obx.rows} rows; after a tab switch: ${pv1.head}, ${pv1.rows} row`;
			} finally {
				if (await js(d, `return !!document.querySelector('.grid-panel')`)) await js(d, toggleGrid);
				if (await js(d, `return !!document.querySelector('.interp-panel')`)) await js(d, toggleInterpretation);
			}
		});

		await r.check('a segment of 20,000 fields draws only the columns in view', async () => {
			const fields = Array.from({ length: 20000 }, (_, i) => `F${i + 1}`);
			await paste(d, ['MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ADT^A01|WIDE|P|2.5', `ZWD|${fields.join('|')}`].join('\r'));
			await waitFor(d, `return document.querySelectorAll('.tree-node, [data-node-id]').length > 0 || null`, 15000, 'the message parsed');
			const toggleGrid = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'G', ctrlKey: true, shiftKey: true, bubbles: true }))`;
			try {
				await js(d, toggleGrid);
				const first = await waitFor(d, `
					const cells = document.querySelectorAll('.grid-row [role="gridcell"]');
					return cells.length ? { cells: cells.length, head: document.querySelector('.grid-head [role="columnheader"]:not(.idx) .col-pos')?.textContent.trim() } : null;`, 20000, 'the grid of ZWD');
				if (first.cells > 200) throw new Error(`${first.cells} cells drawn`);
				if (first.head !== 'ZWD-1') throw new Error(`first column ${first.head}`);
				await js(d, `const s = document.querySelector('.grid-scroll'); s.scrollLeft = s.scrollWidth;`);
				const last = await waitFor(d, `
					const v = [...document.querySelectorAll('.grid-row [role="gridcell"] .val')].map((e) => e.textContent);
					return v.includes('F20000') ? v.length : null;`, 5000, 'the last column');
				if (last > 200) throw new Error(`${last} cells drawn at the end`);
				return `${first.cells} cells drawn at the start, ${last} at the end, of 20,000`;
			} finally {
				if (await js(d, `return !!document.querySelector('.grid-panel')`)) await js(d, toggleGrid);
			}
		});

		await r.check('the interpretation panel reads the message and links each value', async () => {
			await paste(d, [
				'MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ADT^A01|MSG3|P|2.5',
				'EVN|A01|20240101120000',
				'PID|1||12345^^^FAC^MR||Rossi^Mario||19800515|M',
			].join('\r'));
			const toggle = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'E', ctrlKey: true, shiftKey: true, bubbles: true }))`;
			await js(d, toggle);
			const patient = await waitFor(d, `
				const p = [...document.querySelectorAll('.interp-sentence')].find((e) => e.textContent.startsWith('Patient'));
				return p ? p.textContent : null;`, 15000, 'patient sentence');
			if (!/Rossi, Mario, Male, born 1980-05-15, identifiers 12345 \(Medical record number\)\./.test(patient)) {
				throw new Error(`patient: ${patient}`);
			}
			// A value selects its field: PID-5 in the tree.
			await js(d, `[...document.querySelectorAll('.interp-value')].find((e) => e.textContent === 'Rossi, Mario')?.click()`);
			const tree = await waitFor(d, `return document.querySelector('.tree-node.selected')?.dataset.nodeId ?? null`, 5000, 'tree selection');
			if (tree !== 'seg2.f5') throw new Error(`tree selected ${tree}`);
			await js(d, toggle);
			return `${patient}; click selects ${tree}`;
		});

		await r.check('the interpretation panel draws a long result a page at a time', async () => {
			const lines = ['MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|BIG2|P|2.5', 'PID|1||1^^^H^MR||Big^Log', 'OBR|1||O1|CBC^Count'];
			for (let i = 1; i <= 1000; i++) lines.push(`OBX|${i}|NM|WBC^Leukocytes^LN||1.1|10*9/L|4.0-10.0|N|||F`);
			await paste(d, lines.join('\r'));
			const toggle = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'E', ctrlKey: true, shiftKey: true, bubbles: true }))`;
			await js(d, toggle);
			const page = `const more = document.querySelector('.interp-more');
				return more ? { blocks: document.querySelectorAll('.interp-block').length, more: more.textContent.trim() } : null;`;
			const first = await waitFor(d, page, 20000, 'first page');
			if (first.blocks !== 200 || !/\b200 of 1003\b/.test(first.more)) throw new Error(`${first.blocks} blocks; ${first.more}`);
			await js(d, `document.querySelector('.interp-more').click()`);
			const second = await waitFor(d, `const n = document.querySelectorAll('.interp-block').length; return n > 200 ? n : null;`, 5000, 'second page');
			await js(d, toggle);
			return `${first.blocks} of 1003 blocks drawn, then ${second}`;
		});

		await r.check('a message with thousands of segments draws only the rows in view', async () => {
			// Every segment used to get a DOM row: 20,000 OBX froze the window.
			const lines = ['MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|BIG|P|2.5', 'PID|1||1^^^H^MR||Big^Log', 'OBR|1||O1|CBC^Count'];
			for (let i = 1; i <= 5000; i++) lines.push(`OBX|${i}|NM|WBC^Leukocytes^LN||1.1|10*9/L|4.0-10.0|N|||F`);
			const t0 = Date.now();
			await paste(d, lines.join('\r'));
			const shown = await waitFor(d, `
				const badge = document.querySelector('.panel-badge')?.textContent.trim();
				return badge === '5003' ? document.querySelectorAll('.tree-node').length : null;`, 30000, 'tree of 5003 segments');
			if (shown > 300) throw new Error(`${shown} rows in the DOM`);
			// Keyboard: End goes to the last segment, which is then drawn.
			await js(d, `document.querySelector('.tree-node')?.focus()`);
			await js(d, `document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true }))`);
			await waitFor(d, `return document.querySelector('[data-node-id="seg5002"].selected') ? true : null`, 5000, 'last row selected');
			return `${shown} rows drawn for 5003 segments; parsed and shown in ${Date.now() - t0} ms`;
		});

		await r.check('clicking a validation issue selects its field, blank lines and all', async () => {
			await paste(d, [
				'MSH|^~\\&|A|B|C|D|20240101120000||ADT^A01|1|P|2.5',
				'',
				'EVN|A01|20240101',
				'',
				'PID|1||1^^^H^MR||Rossi^Mario||19801399|F',
			].join('\n'));
			const txt = await validate(d);
			if (!/PID-7/.test(txt)) throw new Error(`no PID-7 issue: ${txt.slice(0, 120)}`);
			await js(d, `[...document.querySelectorAll('.issue-row')].find((x) => x.textContent.includes('PID-7'))?.click()`);
			const status = await waitFor(d, `
				const t = document.querySelector('.status-bar')?.textContent ?? '';
				return /Ln 5\\b/.test(t) ? t.replace(/\\s+/g, ' ') : null;`, 5000, 'caret on the PID line');
			const tree = await waitFor(d, `return document.querySelector('.tree-node.selected')?.dataset.nodeId ?? null`, 5000, 'tree selection');
			if (tree !== 'seg2.f7') throw new Error(`tree selected ${tree}`);
			return `${status.match(/Ln \d+, Col \d+/)?.[0]}; tree ${tree}`;
		});

		await r.check('the validation panel draws a long report a page at a time', async () => {
			// Every issue used to get a row: 10,000 issues froze the window for
			// seconds, 30,000 for a minute, and again at each re-validation.
			const lines = ['MSH|^~\\&|LAB|FAC|EHR|FAC|20240101120000||ORU^R01|BIG3|P|2.5', 'PID|1||1^^^H^MR||Big^Log', 'OBR|1||O1|CBC^Count'];
			// No OBX-11 (result status, required): one error per OBX.
			for (let i = 1; i <= 1000; i++) lines.push(`OBX|${i}|NM|WBC^Leukocytes^LN||1.1|10*9/L|4.0-10.0|N`);
			await paste(d, lines.join('\r'));
			await validate(d);
			const first = await waitFor(d, `
				const more = document.querySelector('.validation-more');
				const all = document.querySelector('.summary-badge')?.textContent.match(/\\((\\d+)\\)/)?.[1];
				return more ? { rows: document.querySelectorAll('.issue-row').length, more: more.textContent.trim(), all: Number(all) } : null;`, 20000, 'first page');
			// The badges count the whole report, the rows are its first page.
			if (first.all < 1000) throw new Error(`the badge counts ${first.all} issues`);
			if (first.rows !== 200 || !first.more.includes(`200 of ${first.all}`)) throw new Error(`${first.rows} rows; ${first.more}`);
			await js(d, `document.querySelector('.validation-more').click()`);
			const second = await waitFor(d, `const n = document.querySelectorAll('.issue-row').length; return n > 200 ? n : null;`, 5000, 'second page');
			if (second !== 400) throw new Error(`${second} rows after Show more`);
			// Another filter is another list: its own first page, counted whole.
			await js(d, `document.querySelector('.summary-badge.error')?.click()`);
			const errors = await waitFor(d, `
				const badge = document.querySelector('.summary-badge.error');
				const more = document.querySelector('.validation-more')?.textContent.trim();
				const n = document.querySelectorAll('.issue-row').length;
				return badge?.classList.contains('active') && more && n === 200
					? { count: Number(badge.textContent.replace(/\\D+/g, '')), more } : null;`, 5000, 'errors only, first page');
			await js(d, `document.querySelector('.summary-badge.error')?.click()`);
			if (errors.count < 1000 || !errors.more.includes(`200 of ${errors.count}`)) throw new Error(`errors: ${JSON.stringify(errors)}`);
			// Click-to-navigate works on a row past the first page too.
			await js(d, `document.querySelector('.validation-more').click()`);
			await waitFor(d, `return document.querySelectorAll('.issue-row').length > 200 ? true : null`, 5000, 'second page again');
			await js(d, `[...document.querySelectorAll('.issue-row')].find((x) => /OBX-11\\s*\\(300\\)/.test(x.textContent))?.click()`);
			const tree = await waitFor(d, `return document.querySelector('.tree-node.selected')?.dataset.nodeId ?? null`, 5000, 'tree selection');
			// OBX-11 is absent from these segments, so there is no field node
			// to select: the segment it belongs to is selected instead.
			if (!/^seg300(\.f11)?$/.test(tree)) throw new Error(`tree selected ${tree}`);
			return `${first.rows} of ${first.all} issues drawn, then ${second}; errors only: ${errors.more}; row 300 selects ${tree}`;
		});

		// ---- message list ------------------------------------------------
		console.log('\n=== message list ===');
		const toggleList = `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'M', ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true }))`;
		/** The cells of the rows drawn, as text. */
		const listRows = `return [...document.querySelectorAll('.list-row')].map((r) => [...r.querySelectorAll('.list-td')].map((c) => c.textContent.trim()))`;
		const showList = `[...document.querySelectorAll('.panel-tab')].find((b) => b.textContent.trim() === 'Messages')?.click()`;
		const THREE = [
			'MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|LIST1|P|2.5',
			'PID|1||111^^^OSP^MR||ROSSI^MARIO||19800101|M',
			'MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|LIST2|P|2.5',
			'PID|1||222^^^OSP^MR||BIANCHI^ANNA||19750505|F',
			'MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101509||ADT^A03|LIST3|P|2.5',
			'PID|1||333^^^OSP^MR||VERDI^LUCA||19700303|M',
		].join('\r');

		await r.check('three pasted messages: the list, and a click selects the second', async () => {
			await paste(d, THREE);
			const count = await waitFor(d, `return document.querySelector('[data-testid="status-messages"]')?.textContent.trim() || null`, 10000, 'the message count in the status bar');
			// The caret is at the start, in the first message.
			if (!/^(3 messages|Message 1 of 3)$/.test(count)) throw new Error(`status bar: ${count}`);
			// A paste does not open the panel; the shortcut does.
			if (await js(d, `return !!document.querySelector('.list-panel')`)) throw new Error('the paste opened the panel');
			await js(d, toggleList);
			const rows = await waitFor(d, `const r = (() => { ${listRows} })(); return r.length === 3 && r[2][0] ? r : null;`, 10000, 'three rows');
			const [num, line, , type, control, sender, patientId, patient] = rows[1];
			if (`${num} ${line} ${type} ${control} ${sender} ${patientId} ${patient}` !== '2 3 ADT^A08 LIST2 PAS / OSP 222 BIANCHI, ANNA') {
				throw new Error(`row 2: ${rows[1].join(' | ')}`);
			}
			await js(d, `document.querySelectorAll('.list-row')[1].click()`);
			const status = await waitFor(d, `
				const t = document.querySelector('.status-bar')?.textContent ?? '';
				return /Ln 3\\b/.test(t) && /Message 2 of 3/.test(t) ? t.replace(/\\s+/g, ' ') : null;`, 5000, 'the caret on the second MSH');
			const tree = await waitFor(d, `return document.querySelector('.tree-node.selected')?.dataset.nodeId ?? null`, 5000, 'tree selection');
			if (tree !== 'seg2') throw new Error(`tree selected ${tree}`);
			return `${rows.length} rows; ${status.match(/Ln \d+, Col \d+/)?.[0]}, "Message 2 of 3"; tree ${tree}`;
		});

		await r.check('the list searches the messages', async () => {
			await js(d, `const i = document.querySelector('.list-search'); i.focus(); i.value = 'bianchi'; i.dispatchEvent(new Event('input', { bubbles: true }));`);
			const found = await waitFor(d, `
				const s = document.querySelector('[data-testid="list-summary"]')?.textContent.trim();
				const r = (() => { ${listRows} })();
				return s === '1 of 3 messages' && r.length === 1 ? r[0] : null;`, 5000, 'one message found');
			if (found[4] !== 'LIST2') throw new Error(`found ${found.join(' | ')}`);
			// Esc empties the box: every message is back.
			await js(d, `document.querySelector('.list-search').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 3 || null`, 5000, 'all rows back');
			return `"bianchi" → ${found[4]}; Esc shows all 3`;
		});

		/** Write `value` in a box of the panel (or choose it in a menu) the
		 *  way typing does: the app hears an input (or change) event. */
		const setField = (element, value, event = 'input') => js(d, `
			const e = ${element};
			e.focus();
			e.value = ${JSON.stringify(value)};
			e.dispatchEvent(new Event(${JSON.stringify(event)}, { bubbles: true }));`);
		const filterText = `return document.querySelector('[data-testid="list-filter-text"]')?.textContent.trim() ?? null`;
		const controls = `return (() => { ${listRows} })().map((c) => c[4]).join(',')`;

		await r.check('conditions filter the list: All and Any, Aa, the written filter, a field that is none', async () => {
			await js(d, `document.querySelector('.list-add-condition').click()`);
			await waitFor(d, `return document.querySelectorAll('.list-cond').length === 1 || null`, 5000, 'a condition');
			await setField(`document.querySelectorAll('.list-cond-path')[0]`, 'pid-8');
			await setField(`document.querySelectorAll('.list-cond-value')[0]`, 'f');
			const one = await waitFor(d, `
				const s = document.querySelector('[data-testid="list-summary"]')?.textContent.trim();
				const r = (() => { ${listRows} })();
				return s === '1 of 3 messages' && r.length === 1 ? r[0][4] : null;`, 5000, 'PID-8 = f');
			if (one !== 'LIST2') throw new Error(`PID-8 = f found ${one}`);
			const written = await js(d, filterText);
			if (written !== 'PID-8 = f') throw new Error(`written filter: ${written}`);
			// Aa: capitals count, and F is not f.
			await js(d, `document.querySelector('.list-case').click()`);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 0 && (() => { ${filterText} })() === 'PID-8 [Aa] = f' || null`, 5000, 'nothing with Aa');
			await js(d, `document.querySelector('.list-case').click()`);
			// A second condition: all of them, then any.
			await js(d, `document.querySelector('.list-add-condition').click()`);
			await waitFor(d, `return document.querySelectorAll('.list-cond').length === 2 || null`, 5000, 'two conditions');
			await setField(`document.querySelectorAll('.list-cond-path')[1]`, 'MSH-10');
			await setField(`document.querySelectorAll('.list-cond-value')[1]`, 'LIST3');
			await waitFor(d, `return document.querySelector('[data-testid="list-summary"]')?.textContent.trim() === '0 of 3 messages' || null`, 5000, 'all: none');
			await setField(`document.querySelector('.list-match')`, 'any', 'change');
			const any = await waitFor(d, `const c = (() => { ${controls} })(); return c === 'LIST2,LIST3' ? c : null`, 5000, 'any: two');
			const both = await js(d, filterText);
			if (both !== 'PID-8 = f or MSH-10 = LIST3') throw new Error(`written filter: ${both}`);
			// A field that is none says so once left, and filters nothing.
			await setField(`document.querySelectorAll('.list-cond-path')[1]`, 'MSH');
			await js(d, `document.querySelectorAll('.list-cond-value')[1].focus()`);
			const note = await waitFor(d, `return document.querySelector('.list-note.error')?.textContent.trim() || null`, 5000, 'the note on the field');
			if (!/not a field/i.test(note)) throw new Error(`note: ${note}`);
			await waitFor(d, `return (() => { ${controls} })() === 'LIST2' || null`, 5000, 'the condition that can filter');
			await js(d, `document.querySelector('.list-clear-filter').click()`);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 3 && !document.querySelector('.list-cond') || null`, 5000, 'every row back');
			return `PID-8 = f → ${one}; Aa → none; any → ${any} ("${both}"); "MSH": ${note}`;
		});

		await r.check('Filter by this value keeps the messages of the patient in the cell', async () => {
			const menuOn = (column) => js(d, `
				const cell = document.querySelectorAll('.list-row')[0].querySelector('.list-td[data-column="${column}"]');
				const box = cell.getBoundingClientRect();
				cell.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: box.left + 4, clientY: box.top + 4 }));`);
			await menuOn('patientId');
			await waitFor(d, `return document.querySelector('.list-filter-by-value') ? true : null`, 5000, 'the menu item');
			await js(d, `document.querySelector('.list-filter-by-value').click()`);
			const found = await waitFor(d, `const c = (() => { ${controls} })(); return c === 'LIST1' ? c : null`, 5000, "the patient's messages");
			const written = await js(d, filterText);
			if (written !== 'PID-3.1 = 111') throw new Error(`written filter: ${written}`);
			// The number is no field: no such item.
			await menuOn('number');
			await waitFor(d, `return document.querySelector('.context-menu') ? true : null`, 5000, 'the menu');
			const offered = await js(d, `return !!document.querySelector('.list-filter-by-value')`);
			await js(d, `document.body.click()`);
			if (offered) throw new Error('Filter by this value offered on the # cell');
			await js(d, `document.querySelector('.list-clear-filter').click()`);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 3 || null`, 5000, 'every row back');
			return `${written} → ${found}; not offered on #`;
		});

		await r.check('a click on a header sorts, again reverses, # goes back to the order of the file', async () => {
			const order = (want) => waitFor(d, `const [want] = arguments; const c = (() => { ${controls} })(); return c === want ? c : null`, 5000, want, want);
			await js(d, `document.querySelector('.list-th[data-column="date"]').click()`);
			await waitFor(d, `return document.querySelector('.list-th[data-column="date"]')?.getAttribute('aria-sort') === 'ascending' || null`, 5000, 'ascending');
			await order('LIST1,LIST2,LIST3');
			await js(d, `document.querySelector('.list-th[data-column="date"]').click()`);
			await order('LIST3,LIST2,LIST1');
			const mark = await js(d, `return document.querySelector('.list-th[data-column="date"] .list-sort')?.textContent`);
			await js(d, `document.querySelector('.list-th[data-column="number"]').click()`);
			await order('LIST1,LIST2,LIST3');
			return `date ascending, then descending (${mark}); # back to the file`;
		});

		await r.check('a column for a field: named from the catalogue, its values, remembered, refused twice', async () => {
			const savedColumns = () => js(d, `return window.__TAURI_INTERNALS__.invoke('get_preference', { key: 'message_list_columns' })`);
			const columnNote = `return document.querySelector('.list-columns-menu .list-note.error')?.textContent.trim() || null`;
			await js(d, `document.querySelector('.list-columns-button').click()`);
			await waitFor(d, `return document.querySelector('.list-column-path') ? true : null`, 5000, 'the Columns menu');
			try {
				await setField(`document.querySelector('.list-column-path')`, 'pid-8');
				await js(d, `document.querySelector('.list-column-add').click()`);
				const head = await waitFor(d, `
					const h = document.querySelector('.list-th[data-column="PID-8"]');
					return h && /Administrative Sex/.test(h.textContent) ? [...h.querySelectorAll('b, .list-th-name')].map((x) => x.textContent.trim()).join(' ') : null`, 5000, 'the PID-8 column');
				const cells = await waitFor(d, `const c = [...document.querySelectorAll('.list-row .list-td[data-column="PID-8"]')].map((x) => x.textContent.trim()); return c.length === 3 && c.every(Boolean) ? c.join(',') : null`, 5000, 'its cells');
				if (cells !== 'M,F,M') throw new Error(`PID-8 cells: ${cells}`);
				const saved = await savedColumns();
				if (!String(saved).includes('"PID-8"')) throw new Error(`saved columns: ${saved}`);
				await setField(`document.querySelector('.list-column-path')`, 'PID');
				await js(d, `document.querySelector('.list-column-add').click()`);
				const bad = await waitFor(d, columnNote, 5000, 'the note on PID');
				await setField(`document.querySelector('.list-column-path')`, 'PID-8');
				await js(d, `document.querySelector('.list-column-add').click()`);
				const twice = await waitFor(d, `const n = (() => { ${columnNote} })(); return n && /already/i.test(n) ? n : null`, 5000, 'the note on a column shown twice');
				return `${head}; cells ${cells}; saved; "PID": ${bad}; again: ${twice}`;
			} finally {
				await js(d, `document.querySelector('.list-columns-menu li[data-layout-column="PID-8"] .list-columns-remove')?.click()`);
				await waitFor(d, `return !document.querySelector('.list-th[data-column="PID-8"]') || null`, 5000, 'the PID-8 column gone');
				await js(d, `document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))`);
				const after = await savedColumns();
				if (String(after).includes('PID-8')) throw new Error(`still saved: ${after}`);
			}
		});

		await r.check('a message from the list opens alone in a new tab', async () => {
			const tabs = await js(d, `return document.querySelectorAll('.tab').length`);
			await js(d, `document.querySelectorAll('.list-row')[1].dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
			const label = await waitFor(d, `
				const t = [...document.querySelectorAll('.tab-label')].map((x) => x.textContent.trim());
				return t.length === ${tabs} + 1 ? t.at(-1) : null;`, 10000, 'the new tab');
			if (!/ · #2 ADT\^A08$/.test(label)) throw new Error(`tab named ${label}`);
			// Parsed alone: two segments, and no list of its own.
			await waitFor(d, `return document.querySelector('.panel-badge')?.textContent.trim() === '2' || null`, 10000, 'the message parsed alone');
			if (await js(d, `return !!document.querySelector('[data-testid="status-messages"]')`)) throw new Error('a single message shows a message count');
			return label;
		});

		await r.check('the list follows an edit of the text', async () => {
			await paste(d, THREE);
			await js(d, showList);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 3 || null`, 10000, 'three rows');
			await js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
			await d.actions().keyDown(Key.CONTROL).sendKeys(Key.END).keyUp(Key.CONTROL).perform();
			await d.actions().sendKeys(Key.ENTER).sendKeys('MSH|^~\\&|A|B|C|D|20260302||ACK|LIST4|P|2.5').perform();
			const rows = await waitFor(d, `const r = (() => { ${listRows} })(); return r.length === 4 && r[3][4] ? r : null;`, 15000, 'a fourth row after the parse');
			if (rows[3][4] !== 'LIST4' || await js(d, `return !!document.querySelector('.list-stale')`)) throw new Error(`row 4: ${rows[3].join(' | ')}`);
			return `4 rows, the last ${rows[3][3]} ${rows[3][4]}`;
		});

		await r.check('a text that no longer holds messages loses its list', async () => {
			await paste(d, THREE);
			await js(d, showList);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 3 || null`, 10000, 'three rows');
			// Everything replaced with plain text: select all, type over it.
			await js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
			await d.actions().keyDown(Key.CONTROL).sendKeys('a').keyUp(Key.CONTROL).perform();
			await d.actions().sendKeys('notes about the interface, no message in them').perform();
			await waitFor(d, `
				return !document.querySelector('[data-testid="status-messages"]')
					&& document.querySelectorAll('.list-row').length === 0
					&& ![...document.querySelectorAll('.panel-tab')].some((b) => b.textContent.trim() === 'Messages') || null`, 10000, 'the list gone');
			return 'no rows, no Messages panel, no count in the status bar';
		});

		await r.check('thousands of messages: only the rows in view are drawn', async () => {
			const many = [];
			for (let i = 1; i <= 5000; i++) many.push(`MSH|^~\\&|A|B|C|D|20260302||ADT^A01|M${i}|P|2.5\rPID|1||${i}^^^H^MR||DOE^JOHN`);
			const t0 = Date.now();
			await paste(d, many.join('\r'));
			await js(d, showList);
			const drawn = await waitFor(d, `
				const s = document.querySelector('[data-testid="list-summary"]')?.textContent.trim();
				return s === '5000 messages' && document.querySelector('.list-row .list-td')?.textContent.trim() ? document.querySelectorAll('.list-row').length : null;`, 30000, '5000 messages listed');
			if (drawn > 300) throw new Error(`${drawn} rows in the DOM`);
			const ms = Date.now() - t0;
			await js(d, `const b = document.querySelector('.list-body'); b.focus(); b.dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true, cancelable: true }))`);
			const last = await waitFor(d, `return document.querySelector('.list-row.selected .list-td')?.textContent.trim() || null`, 10000, 'the last row selected');
			if (last !== '5000') throw new Error(`End selected ${last}`);
			const after = await js(d, `return document.querySelectorAll('.list-row').length`);
			if (after > 300) throw new Error(`${after} rows in the DOM at the end`);
			return `${drawn} rows drawn for 5000 messages (listed in ${ms} ms); End selects 5000`;
		});

		await r.check("switching tabs shows the other tab's list, never the one before", async () => {
			const OTHER = THREE.replace(/LIST(\d)/g, 'OTHER$1');
			await paste(d, THREE);
			await paste(d, OTHER);
			if (!await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			await js(d, showList);
			await waitFor(d, `const r = (() => { ${listRows} })(); return r.length === 3 && r.every((c) => c[4]?.startsWith('OTHER')) || null`, 10000, "the second tab's rows");
			// Back to the first tab: from the next tick on, the rows are the
			// first tab's or none (its first page on its way), never the
			// second tab's.
			const seen = await d.executeScript(`
				const tabs = document.querySelectorAll('.tab');
				tabs[tabs.length - 2].click();
				const seen = [];
				return new Promise((done) => {
					let n = 0;
					const look = () => {
						seen.push([...document.querySelectorAll('.list-row')].map((r) => r.querySelectorAll('.list-td')[4]?.textContent.trim() ?? ''));
						if (++n < 60) setTimeout(look, 5); else done(seen);
					};
					setTimeout(look, 0);
				});`);
			const wrong = seen.find((controls) => controls.some((c) => c.startsWith('OTHER')));
			if (wrong) throw new Error(`the second tab's rows shown after the switch: ${wrong.join(', ')}`);
			const rows = await waitFor(d, `const r = (() => { ${listRows} })(); return r.length === 3 && r.every((c) => c[4]?.startsWith('LIST')) ? r : null`, 10000, "the first tab's rows");
			return `${seen.length} looks after the switch, none with the other tab's rows; then ${rows.map((c) => c[4]).join(', ')}`;
		});

		/** Keys of the app's own shortcuts, pressed where the app listens. */
		const press = (key, mods = {}) => js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: ${JSON.stringify(key)}, bubbles: true, cancelable: true, ...${JSON.stringify(mods)} }))`);
		const nextMessage = () => press('PageDown', { ctrlKey: true, altKey: true });
		const previousMessage = () => press('PageUp', { ctrlKey: true, altKey: true });
		const statusText = `return (document.querySelector('.status-bar')?.textContent ?? '').replace(/\\s+/g, ' ')`;
		/** Wait until the status bar names message `n` and the caret is on line `line`. */
		const atMessage = (n, line, count) => waitFor(d, `
			const t = (() => { ${statusText} })();
			return new RegExp('Message ${n} of ${count}\\\\b').test(t) && ${line === null ? 'true' : `/Ln ${line},/.test(t)`} ? t : null;`, 10000, `message ${n} of ${count}`);
		const treeSelected = `return document.querySelector('.tree-node.selected')?.dataset.nodeId ?? null`;

		// An engine log: a time stamp line before each message, or the
		// message after a prefix on its line. Lines (from 1): 1 log, 2-3
		// message 1, 4 log, 5-6 message 2 (after its prefix), 7 log. Four
		// rows: message 1 (line 1 its log line), the text of line 4,
		// message 2, the text of line 7.
		const LOG_PATH = `${tmpdir()}/bl-e2e-engine-${process.pid}.log`;
		const LOG_PREFIX = '2026-03-02 10:15:04,010 INFO  [ADT_IN] Received: ';
		await r.check('an engine log opens on its first message, with no "not parsed" note, its list and its log column', async () => {
			// Closed first: opening a file of several messages opens it.
			if (await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			writeFileSync(LOG_PATH, [
				'2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:',
				'MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101501||ADT^A01|9001|P|2.5',
				'PID|1||12345^^^OSP^MR||ROSSI^MARIO||19800101|M',
				'2026-03-02 10:15:01,301 INFO  [ADT_IN] ACK sent AA',
				`${LOG_PREFIX}MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|9002|P|2.5`,
				'PID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F',
				'2026-03-02 10:15:05,000 INFO  [ADT_IN] ACK sent AA',
				'',
			].join('\n'));
			await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(LOG_PATH)}] })`);
			// The text before the first MSH no longer keeps it from parsing:
			// it is read one message at a time, the first one now.
			await atMessage(1, null, 2);
			await sleep(800);
			if (await js(d, `return !!document.querySelector('.dialog[role="alertdialog"]')`)) {
				const text = await js(d, `return document.querySelector('.dialog[role="alertdialog"]').textContent`);
				await js(d, `document.querySelector('.dialog-footer .btn-primary')?.click()`);
				throw new Error(`a dialog came up: ${text.slice(0, 160)}`);
			}
			const tree = await waitFor(d, `return document.querySelector('.panel-badge')?.textContent.trim() || null`, 10000, 'the tree of message 1');
			if (tree !== '2') throw new Error(`the tree has ${tree} segments, not the 2 of message 1`);
			const heads = await waitFor(d, `
				const h = [...document.querySelectorAll('.list-th')].map((x) => x.textContent.trim());
				return h.includes('Log line') && document.querySelectorAll('.list-row').length === 4 ? h : null;`, 10000, 'the list, with a log column');
			const rows = await js(d, listRows);
			const log = heads.indexOf('Log line');
			if (rows[0][log] !== '2026-03-02 10:15:01,224 INFO  [ADT_IN] Received:') throw new Error(`log of 1: ${rows[0][log]}`);
			if (!rows[1][0]?.includes('1 line of text (line 4)')) throw new Error(`row 2: ${rows[1].join(' | ')}`);
			if (rows[2][4] !== '9002' || !rows[2][log].endsWith('Received:')) throw new Error(`row 3: ${rows[2].join(' | ')}`);
			if (!rows[3][0]?.includes('1 line of text (line 7)')) throw new Error(`row 4: ${rows[3].join(' | ')}`);
			return 'no dialog; "Message 1 of 2", its 2 segments in the tree; rows: 9001, a text row, 9002 with its prefix as log line, a text row';
		});

		await r.check('a log read one message at a time: tree, margin and status bar follow the message', async () => {
			// Next message: the second, its MSH (after the prefix) selected.
			await nextMessage();
			const status = await atMessage(2, 5, 2);
			const tree = await waitFor(d, treeSelected, 5000, 'tree selection');
			if (tree !== 'seg0') throw new Error(`tree selected ${tree}`);
			const badge = await js(d, `return document.querySelector('.panel-badge')?.textContent.trim()`);
			if (badge !== '2') throw new Error(`the tree has ${badge} segments`);
			// The editor's selection starts past the log prefix.
			const col = Number(status.match(/Ln 5, Col (\d+)/)?.[1]);
			if (!(col > LOG_PREFIX.length)) throw new Error(`caret at column ${col}, within the prefix`);
			const marked = await waitFor(d, `return document.querySelectorAll('.monaco-editor .bl-current-message').length || null`, 5000, 'the mark in the margin');
			// Back to the first; past it nothing moves.
			await previousMessage();
			await atMessage(1, 2, 2);
			await previousMessage();
			await sleep(500);
			await atMessage(1, 2, 2);
			// A row of the list makes its message the current one.
			if (!await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			await js(d, showList);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 4 || null`, 10000, 'the rows');
			// The third row is message 2.
			await js(d, `document.querySelectorAll('.list-row')[2].click()`);
			await atMessage(2, 5, 2);
			const current = await waitFor(d, `return document.querySelector('.list-row.current .list-td')?.textContent.trim() || null`, 5000, 'the current row');
			if (current !== '2') throw new Error(`current row ${current}`);
			// Show in Tree on the PID line of message 2: its segment 1. The
			// caret is on its MSH line; down to line 6 (the MSH line may
			// wrap, and take a key press more).
			await js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
			for (let i = 0; i < 6 && !/Ln 6,/.test(await js(d, statusText)); i++) {
				await d.actions().sendKeys(Key.ARROW_DOWN).perform();
				await sleep(100);
			}
			await atMessage(2, 6, 2);
			await d.actions().keyDown(Key.ALT).sendKeys('t').keyUp(Key.ALT).perform();
			const pid = await waitFor(d, `const s = document.querySelector('.tree-node.selected'); return s && s.dataset.nodeId.startsWith('seg1') ? s.dataset.nodeId : null`, 5000, 'PID of message 2 in the tree');
			return `${status.match(/Message \d+ of \d+/)?.[0]} at Ln 5 col ${col}; ${marked} lines marked; row 2 current; Alt+T on line 6 → ${pid}`;
		});

		await r.check('a log read one message at a time: F6, Export JSON and the Communication panel take the current message', async () => {
			await atMessage(2, null, 2);
			// The whole text parsed as one message warned STRUCT-004 for the
			// second MSH; message 2 read alone has one MSH.
			const report = await validate(d);
			if (/STRUCT-004/.test(report)) throw new Error(`STRUCT-004 in the report: ${report.slice(0, 200)}`);
			await stubIpc(['plugin:dialog|save']);
			let title;
			try {
				await tools(d, 'export json');
				const calls = await waitFor(d, `return window.__blStub.calls.length ? window.__blStub.calls : null`, 10000, 'the save dialog');
				title = calls[0].args?.options?.title ?? '';
			} finally {
				await unstubIpc();
			}
			if (!/Message 2 of 2/.test(title)) throw new Error(`save dialog titled "${title}"`);
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true }))`);
			const send = await waitFor(d, `return [...document.querySelectorAll('.info-box.ok')].map((b) => b.textContent.trim()).find((t) => t.includes('#2')) ?? null`, 10000, 'what the Communication panel will send');
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true }))`);
			if (!/· #2 ADT\^A08/.test(send)) throw new Error(`will send: ${send}`);
			return `no STRUCT-004; export titled "${title}"; ${send}`;
		});
		await r.check('a copy right after the caret moves into another message copies that message', async () => {
			// Message 1 current, the caret on its MSH line.
			await previousMessage();
			await atMessage(1, 2, 2);
			await js(d, `
				window.__blCopied = [];
				Object.defineProperty(navigator.clipboard, 'writeText', { configurable: true, value: (t) => { window.__blCopied.push(t); return Promise.resolve(); } });`);
			try {
				// Into message 2 (its PID, line 6: from the end, two lines up),
				// and Copy Full Message at once, before the current message
				// follows the caret (it does after a pause).
				await js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
				await d.actions().keyDown(Key.CONTROL).sendKeys(Key.END).keyUp(Key.CONTROL).sendKeys(Key.ARROW_UP).sendKeys(Key.ARROW_UP).perform();
				await d.executeScript(`
					[...document.querySelectorAll('.menu-trigger')].find((x) => /tool/i.test(x.textContent)).click();
					return new Promise((done) => setTimeout(() => {
						[...document.querySelectorAll('.menu-item')].find((i) => i.textContent.includes('Copy Full Message')).click();
						done();
					}, 0));`);
				const copied = await waitFor(d, `return window.__blCopied.length ? window.__blCopied[0] : null`, 10000, 'the copy');
				const status = await atMessage(2, 6, 2);
				if (!copied.startsWith('MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504') || copied.includes('9001') || !copied.includes('BIANCHI')) {
					throw new Error(`copied: ${JSON.stringify(copied.slice(0, 120))}`);
				}
				return `${status.match(/Message \d+ of \d+/)?.[0]} at Ln 6; copied message 2 (${copied.length} characters)`;
			} finally {
				await js(d, `delete navigator.clipboard.writeText`);
			}
		});
		/** Choose an item of the panel's Export menu. */
		const exportItem = async (item) => {
			await js(d, `document.querySelector('.list-output-button').click()`);
			await waitFor(d, `return document.querySelector('.list-output-menu ${item}') ? true : null`, 5000, 'the Export menu');
			await js(d, `document.querySelector('.list-output-menu ${item}').click()`);
		};
		await r.check('a log read one message at a time exports its rows as CSV, with the columns shown and the filter', async () => {
			const out = `${tmpdir()}/bl-e2e-list-${process.pid}.csv`;
			rmSync(out, { force: true });
			if (!await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			await js(d, showList);
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 4 || null`, 10000, 'the rows');
			// A field column, and a condition both messages meet.
			await js(d, `document.querySelector('.list-columns-button').click()`);
			await waitFor(d, `return document.querySelector('.list-column-path') ? true : null`, 5000, 'the Columns menu');
			await setField(`document.querySelector('.list-column-path')`, 'PID-8');
			await js(d, `document.querySelector('.list-column-add').click()`);
			await waitFor(d, `return document.querySelector('.list-th[data-column="PID-8"]') ? true : null`, 5000, 'the PID-8 column');
			await js(d, `document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))`);
			try {
				await js(d, `document.querySelector('.list-add-condition').click()`);
				await waitFor(d, `return document.querySelectorAll('.list-cond').length === 1 || null`, 5000, 'a condition');
				await setField(`document.querySelector('.list-cond-path')`, 'MSH-9.2');
				await setField(`document.querySelector('.list-cond-op')`, 'in', 'change');
				await setField(`document.querySelector('.list-cond-value')`, 'A01,A08');
				await waitFor(d, `return document.querySelector('[data-testid="list-summary"]')?.textContent.trim() === '2 of 2 messages' && document.querySelectorAll('.list-row').length === 2 || null`, 5000, 'both messages, without text rows');
				const heads = await js(d, `return [...document.querySelectorAll('.list-th')].map((h) => h.dataset.column)`);
				await stubIpc(['plugin:dialog|save'], { 'plugin:dialog|save': out });
				try {
					await exportItem('.list-export-csv');
					for (let i = 0; i < 100 && !existsSync(out); i++) await sleep(100);
				} finally {
					await unstubIpc();
				}
				if (!existsSync(out)) throw new Error('no CSV written');
				const csv = readFileSync(out, 'utf8');
				if (!csv.startsWith('\ufeff')) throw new Error('no byte-order mark');
				const lines = csv.slice(1).split('\n');
				const header = lines[0].split('","').map((c) => c.replace(/^"|"$/g, ''));
				if (header.length !== heads.length || header[0] !== '#' || !header.includes('Log line') || !header.includes('Problems') || !header.includes('PID-8 Administrative Sex')) {
					throw new Error(`header ${lines[0]} for ${heads.join(',')}`);
				}
				const control = header.indexOf('Control ID');
				const rows = lines.slice(1, 3).map((l) => l.split('","'));
				if (rows.map((r) => r[control]).join(',') !== '9001,9002') throw new Error(`rows: ${lines.slice(1, 3).join(' | ')}`);
				if (!rows[1][header.indexOf('Log line')].startsWith('2026-03-02 10:15:04,010 INFO')) throw new Error(`log line of 9002: ${lines[2]}`);
				if (lines[3] !== '' || lines[4] !== '"Filter","MSH-9.2 in A01,A08"' || lines[5] !== '') throw new Error(`under the rows: ${JSON.stringify(lines.slice(3))}`);
				return `${header.length} columns (${header.join(', ')}); 9001, 9002; ${lines[4]}`;
			} finally {
				rmSync(out, { force: true });
				await js(d, `document.querySelector('.list-clear-filter')?.click()`);
				await js(d, `document.querySelector('.list-columns-button').click()`);
				await js(d, `document.querySelector('.list-columns-menu li[data-layout-column="PID-8"] .list-columns-remove')?.click()`);
				await js(d, `document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))`);
				await waitFor(d, `return !document.querySelector('.list-th[data-column="PID-8"]') && document.querySelectorAll('.list-row').length === 4 || null`, 5000, 'the list as it was');
			}
		});
		await r.check('the messages a search keeps are saved to a new file, without their log text, and it opens', async () => {
			const out = `${tmpdir()}/bl-e2e-saved-${process.pid}.hl7`;
			rmSync(out, { force: true });
			const search = (text) => js(d, `const i = document.querySelector('.list-search'); i.focus(); i.value = ${JSON.stringify(text)}; i.dispatchEvent(new Event('input', { bubbles: true }));`);
			// No row shown: nothing to save.
			await search('no such text');
			await waitFor(d, `return document.querySelectorAll('.list-row').length === 0 && document.querySelector('.list-output-button')?.disabled || null`, 5000, 'Export greyed out');
			await search('bianchi');
			await waitFor(d, `return document.querySelector('[data-testid="list-summary"]')?.textContent.trim() === '1 of 2 messages' && !document.querySelector('.list-output-button').disabled || null`, 5000, 'message 2 alone');
			const tabs = await js(d, `return document.querySelectorAll('.tab').length`);
			try {
				await stubIpc(['plugin:dialog|save'], { 'plugin:dialog|save': out });
				let note;
				try {
					await exportItem('.list-save-shown');
					note = await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"] .dialog-message')?.textContent.trim() || null`, 15000, 'the note');
				} finally {
					await unstubIpc();
				}
				if (!note.startsWith('1 message saved to bl-e2e-saved-')) throw new Error(`note: ${note}`);
				const saved = readFileSync(out, 'utf8');
				const want = 'MSH|^~\\&|PAS|OSP|LIS|LAB|20260302101504||ADT^A08|9002|P|2.5\nPID|1||67890^^^OSP^MR||BIANCHI^ANNA||19750505|F\n';
				if (saved !== want) throw new Error(`saved: ${JSON.stringify(saved)}`);
				// "Open it": the file opens as any file does, in a tab of its own.
				await js(d, `document.querySelector('.dialog-footer .btn-primary').click()`);
				const label = await waitFor(d, `
					const t = [...document.querySelectorAll('.tab-label')].map((x) => x.textContent.trim());
					return t.length === ${tabs} + 1 ? t.at(-1) : null;`, 10000, 'the saved file in a tab');
				if (!label.startsWith('bl-e2e-saved-')) throw new Error(`tab named ${label}`);
				const badge = await waitFor(d, `return document.querySelector('.panel-badge')?.textContent.trim() || null`, 10000, 'its tree');
				if (badge !== '2') throw new Error(`the tree has ${badge} segments`);
				if (await js(d, `return !!document.querySelector('[data-testid="status-messages"]')`)) throw new Error('one message shows a message count');
				return `${note}; ${JSON.stringify(saved.slice(0, 40))}…; opened as ${label}, ${badge} segments`;
			} finally {
				rmSync(out, { force: true });
			}
		});
		rmSync(LOG_PATH, { force: true });
		if (await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);

		// Iguana's layout, and any logger that starts its lines with a time
		// stamp in brackets: the "[" was taken for JSON, and the file opened
		// as JSON that does not parse, with no list.
		await r.check('a log whose first line is a time stamp in brackets opens on its first message, with its list', async () => {
			const path = `${tmpdir()}/bl-e2e-iguana-${process.pid}.log`;
			const script = fileURLToPath(new URL('../../scripts/make-message-log.mjs', import.meta.url));
			execFileSync(process.execPath, [script, '--mode', 'iguana', '--count', '12', '--seed', '7', '--out', path]);
			try {
				await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
				await atMessage(1, null, 12);
				await sleep(800);
				if (await js(d, `return !!document.querySelector('.dialog[role="alertdialog"]')`)) {
					const text = await js(d, `return document.querySelector('.dialog[role="alertdialog"]').textContent`);
					await js(d, `document.querySelector('.dialog-footer .btn-primary')?.click()`);
					throw new Error(`a dialog came up: ${text.slice(0, 160)}`);
				}
				const badge = Number(await waitFor(d, `return document.querySelector('.panel-badge')?.textContent.trim() || null`, 10000, 'the tree of message 1'));
				if (!(badge > 1 && badge < 100)) throw new Error(`the tree has ${badge} segments: not message 1`);
				const rows = await waitFor(d, `const n = document.querySelectorAll('.list-row').length; return n >= 12 ? n : null`, 10000, 'the list of the 12 messages');
				return `no dialog; "Message 1 of 12", ${badge} segments in the tree; ${rows} rows`;
			} finally {
				rmSync(path, { force: true });
			}
		});
		if (await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);

		await r.check('next and previous message in a text read whole', async () => {
			await paste(d, THREE);
			await atMessage(1, 1, 3);
			await nextMessage();
			await atMessage(2, 3, 3);
			const tree = await waitFor(d, `const s = (() => { ${treeSelected} })(); return s === 'seg2' ? s : null`, 5000, 'the second MSH in the tree');
			// The whole text stays one message: all six segments in the tree.
			const badge = await js(d, `return document.querySelector('.panel-badge')?.textContent.trim()`);
			if (badge !== '6') throw new Error(`the tree has ${badge} segments`);
			await previousMessage();
			await atMessage(1, 1, 3);
			return `Message 2 of 3 at Ln 3, tree ${tree}; back to Message 1 of 3`;
		});

		await r.check('Anonymize masks each message of a text with the delimiters its own MSH declares', async () => {
			// The second message declares `*` as its field separator: read
			// with the first header's `|`, its patient was not listed and was
			// copied in clear.
			if (await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			await paste(d, [
				'MSH|^~\\&|A|B|C|D|20260101||ADT^A01|ANON1|P|2.5',
				'PID|1||111^^^H^MR||ALPHA^ANNA||19800101',
				'MSH*^~\\&*A*B*C*D*20260101**ADT^A01*ANON2*P*2.5',
				'PID*1**222^^^H^MR**BRAVO^BORIS**19900202',
			].join('\r'));
			await tools(d, 'anonymize');
			const listed = await waitFor(d, `
				const rows = [...document.querySelectorAll('.phi-row')].map((x) => x.textContent.replace(/\\s+/g, ' ').trim());
				return rows.length ? rows : null;`, 10000, 'the PHI fields');
			let out;
			try {
				if (!listed.some((t) => t.includes('BRAVO^BORIS'))) throw new Error(`the second patient is not listed: ${listed.join(' | ')}`);
				await js(d, `document.querySelector('.anon-footer .btn-primary')?.click()`);
				out = await waitFor(d, `return document.querySelector('.result-preview')?.textContent || null`, 10000, 'the anonymized text');
			} finally {
				await closeModal(d);
			}
			for (const value of ['111', 'ALPHA', '19800101', '222', 'BRAVO', 'BORIS', '19900202']) {
				if (out.includes(value)) throw new Error(`${value} left in clear: ${out}`);
			}
			if (!out.includes('PID*1**000^^^H^MR**REDACTED^REDACTED**19000101')) throw new Error(`anonymized: ${out}`);
			return `${listed.length} PHI fields listed; both patients masked`;
		});

		await r.check('20 MB of messages open one message at a time', async () => {
			if (await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			const path = `${tmpdir()}/bl-e2e-large-${process.pid}.hl7`;
			const script = fileURLToPath(new URL('../../scripts/make-message-log.mjs', import.meta.url));
			execFileSync(process.execPath, [script, '--mode', 'cr', '--size', '20M', '--out', path]);
			try {
				await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
				// Over 16 MB: the app asks first.
				const asked = await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]')?.textContent ?? null`, 15000, 'the large-file question');
				if (!asked.includes('bl-e2e-large-')) throw new Error(`asked: ${asked.slice(0, 160)}`);
				const t0 = Date.now();
				await js(d, `document.querySelector('.dialog-footer .btn-primary')?.click()`);
				const status = await waitFor(d, `
					const t = (() => { ${statusText} })();
					return /Message 1 of \\d{4,}/.test(t) ? t : null;`, 60000, 'the first message');
				const first = Date.now() - t0;
				const rows = await waitFor(d, `return document.querySelector('.list-row .list-td')?.textContent.trim() ? document.querySelectorAll('.list-row').length : null`, 30000, 'the first rows');
				const listed = Date.now() - t0;
				if (rows > 300) throw new Error(`${rows} rows in the DOM`);
				const count = Number(status.match(/Message 1 of (\d+)/)[1]);
				const badge = Number(await js(d, `return document.querySelector('.panel-badge')?.textContent.trim()`));
				if (!(badge > 1 && badge < 100)) throw new Error(`the tree has ${badge} segments: not one message`);
				const t1 = Date.now();
				await nextMessage();
				await atMessage(2, null, count);
				const step = Date.now() - t1;
				return `${count} messages; "Message 1 of ${count}" ${first} ms after Yes, first rows ${listed} ms; ${badge} segments in the tree; next message ${step} ms`;
			} finally {
				rmSync(path, { force: true });
				// The tab of 20 MB goes: the checks after need no such memory.
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'w', ctrlKey: true, bubbles: true, cancelable: true }))`);
				await sleep(500);
				if (await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			}
		});

		// ---- typing in large texts ----------------------------------------
		// The editor hands a large text (over 1 MiB) to its tab after a
		// pause in typing, and at once whenever the app needs it: these
		// checks act right after the keys, before that pause.
		console.log('\n=== typing in large texts ===');
		const LOG_SCRIPT = fileURLToPath(new URL('../../scripts/make-message-log.mjs', import.meta.url));
		const focusEditor = () => js(d, `document.querySelector('.monaco-editor textarea')?.focus()`);
		/** Ctrl with `key`, pressed and released (see the undo check). */
		const ctrlKey = (key) => d.actions().keyDown(Key.CONTROL).sendKeys(key).keyUp(Key.CONTROL).perform();
		const modifiedDot = `return !!document.querySelector('.tab.active .tab-modified-dot')`;
		const saved = () => waitFor(d, `return document.querySelector('.tab.active .tab-modified-dot') ? null : true`, 30000, 'the save');
		/** Open `path` (as a file given to the app) and wait for its text. */
		const openFileTab = async (path) => {
			const name = path.split('/').pop();
			await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
			await waitFor(d, `return document.querySelector('.tab.active')?.textContent.includes(${JSON.stringify(name)}) || null`, 30000, `${name} in a tab`);
			await waitFor(d, `return [...document.querySelectorAll('.monaco-editor .view-line')].some((l) => l.textContent.includes('MSH')) || null`, 30000, 'its text');
			await sleep(500);
		};
		/** Close the active tab; if a check failed half-way and left it
		 *  modified, without keeping the changes. */
		const closeActiveTab = async () => {
			await press('w', { ctrlKey: true });
			await sleep(400);
			await js(d, `document.querySelector('.dialog[role="alertdialog"] .dialog-footer .btn-primary')?.click()`);
			await sleep(300);
		};
		/** Type `text` a key at a time, as a person does. */
		const typeSlowly = async (text, gap = 120) => {
			for (const ch of text) {
				await d.actions().sendKeys(ch).perform();
				await sleep(gap);
			}
		};
		/** While `run` types: for each key, the time from the key to the
		 *  frame after it, and the longest wait between two frames. WebKit
		 *  has no Long Tasks API: a key the page is slow to handle shows as
		 *  a late frame. */
		const keyTimes = async (run) => {
			await js(d, `
				const m = window.__blKeyTimes = { keys: [], gap: 0, on: true };
				const onKey = () => {
					const t0 = performance.now();
					requestAnimationFrame(() => setTimeout(() => m.keys.push(performance.now() - t0), 0));
				};
				window.addEventListener('keydown', onKey, true);
				let last = performance.now();
				const frame = (t) => {
					if (!m.on) return;
					m.gap = Math.max(m.gap, t - last);
					last = t;
					requestAnimationFrame(frame);
				};
				requestAnimationFrame(frame);
				m.off = () => { m.on = false; window.removeEventListener('keydown', onKey, true); };`);
			await run();
			await sleep(400);
			return js(d, `
				const m = window.__blKeyTimes;
				m.off();
				const k = [...m.keys].sort((a, b) => a - b);
				return { n: k.length, median: Math.round(k[Math.floor(k.length / 2)] ?? 0), max: Math.round(k.at(-1) ?? 0), gap: Math.round(m.gap) };`);
		};

		await r.check('Ctrl+S right after typing saves the keys just typed, in a small text and in a large one', async () => {
			const out = [];
			for (const [name, size] of [['small', null], ['large', '3M']]) {
				const path = `${tmpdir()}/bl-e2e-type-save-${name}-${process.pid}.hl7`;
				if (size) execFileSync(process.execPath, [LOG_SCRIPT, '--mode', 'cr', '--size', size, '--out', path]);
				else writeFileSync(path, `${HL7_V23}\r`);
				try {
					await openFileTab(path);
					// At the start, and Ctrl+S at once: no pause in between.
					await focusEditor();
					await ctrlKey(Key.HOME);
					await d.actions().sendKeys('E2EHEAD').perform();
					if (!(await js(d, modifiedDot))) throw new Error(`${name}: not marked modified at the first key`);
					await press('s', { ctrlKey: true });
					await saved();
					let disk = readFileSync(path, 'utf8');
					if (!disk.startsWith('E2EHEADMSH|')) throw new Error(`${name}: the file starts ${JSON.stringify(disk.slice(0, 24))}`);
					// At the end.
					await focusEditor();
					await ctrlKey(Key.END);
					await d.actions().sendKeys('E2ETAIL').perform();
					await press('s', { ctrlKey: true });
					await saved();
					disk = readFileSync(path, 'utf8');
					if (!disk.endsWith('E2ETAIL')) throw new Error(`${name}: the file ends ${JSON.stringify(disk.slice(-24))}`);
					// Another tab right after typing: the keys stay with this
					// one, and are saved with it.
					const tabs = await js(d, `return document.querySelectorAll('.tab').length`);
					if (tabs > 1) {
						await focusEditor();
						await ctrlKey(Key.HOME);
						await d.actions().sendKeys('E2ESWITCH').perform();
						const mine = await js(d, `return [...document.querySelectorAll('.tab')].findIndex((t) => t.classList.contains('active'))`);
						await js(d, `document.querySelectorAll('.tab')[${mine === 0 ? 1 : 0}].click()`);
						await sleep(400);
						await js(d, `document.querySelectorAll('.tab')[${mine}].click()`);
						await waitFor(d, `return [...document.querySelectorAll('.monaco-editor .view-line')].some((l) => l.textContent.includes('E2ESWITCH')) || null`, 10000, 'the keys typed before the switch');
						await press('s', { ctrlKey: true });
						await saved();
						disk = readFileSync(path, 'utf8');
						if (!disk.startsWith('E2ESWITCHE2EHEADMSH|')) throw new Error(`${name}, after a tab switch: the file starts ${JSON.stringify(disk.slice(0, 30))}`);
					}
					out.push(`${name} (${Math.round(disk.length / 1024)} KB) saved with the keys`);
				} finally {
					await closeActiveTab();
					rmSync(path, { force: true });
				}
			}
			return out.join('; ');
		});

		await r.check('closing a large text right after typing asks first', async () => {
			const path = `${tmpdir()}/bl-e2e-type-close-${process.pid}.hl7`;
			execFileSync(process.execPath, [LOG_SCRIPT, '--mode', 'cr', '--size', '3M', '--out', path]);
			try {
				await openFileTab(path);
				await focusEditor();
				await ctrlKey(Key.END);
				await d.actions().sendKeys('x').perform();
				await press('w', { ctrlKey: true });
				await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]') ? true : null`, 5000, 'the question');
				await js(d, `[...document.querySelectorAll('.dialog-footer .btn')].find((b) => !b.classList.contains('btn-primary'))?.click()`);
				await sleep(400);
				if (!(await js(d, `return document.querySelector('.tab.active')?.textContent.includes('bl-e2e-type-close-') || null`))) throw new Error('the tab closed after Cancel');
				return 'asked; kept after Cancel';
			} finally {
				await closeActiveTab();
				rmSync(path, { force: true });
			}
		});

		await r.check('typing in a 20 MB text answers each key at once, and so does Ctrl+End', async () => {
			// What a key costs in a small message, for comparison.
			await paste(d, HL7_V23);
			await focusEditor();
			await ctrlKey(Key.END);
			await sleep(500);
			const small = await keyTimes(() => typeSlowly('abcdefghijkl'));
			const path = `${tmpdir()}/bl-e2e-typing-${process.pid}.hl7`;
			execFileSync(process.execPath, [LOG_SCRIPT, '--mode', 'cr', '--size', '20M', '--out', path]);
			try {
				await js(d, `return window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://open-files', payload: [${JSON.stringify(path)}] })`);
				// Over 16 MB: the app asks first.
				await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]') ? true : null`, 15000, 'the large-file question');
				await js(d, `document.querySelector('.dialog-footer .btn-primary')?.click()`);
				await waitFor(d, `const t = (() => { ${statusText} })(); return /Message 1 of \\d{4,}/.test(t) || null`, 60000, 'the first message');
				await sleep(1500);
				// At the start of the text (a line down would be a row of the
				// wrapped first line).
				await focusEditor();
				await ctrlKey(Key.HOME);
				await sleep(800);
				const large = await keyTimes(() => typeSlowly('abcdefghijkl'));
				const end = await keyTimes(() => ctrlKey(Key.END));
				// The keys are the tab's at once: marked, and saved by a Ctrl+S
				// right after them.
				await d.actions().sendKeys('E2E20MB').perform();
				const marked = await js(d, modifiedDot);
				await press('s', { ctrlKey: true });
				await saved();
				const disk = readFileSync(path, 'utf8');
				const report = `per key: small text median ${small.median} ms (max ${small.max}), 20 MB median ${large.median} ms (max ${large.max}, longest frame gap ${large.gap} ms); Ctrl+End ${end.max} ms`;
				if (!marked) throw new Error(`not marked modified at the first key; ${report}`);
				if (!disk.startsWith('abcdefghijklMSH|') || !disk.endsWith('E2E20MB')) {
					throw new Error(`saved: ${JSON.stringify(disk.slice(0, 40))} … ${JSON.stringify(disk.slice(-20))}`);
				}
				if (large.n < 10) throw new Error(`only ${large.n} of 12 keys seen; ${report}`);
				// A key used to copy the whole text: some 60 ms more than in a
				// small text at 20 MB (Chromium), a few hundred at 64 MB.
				if (large.median > small.median + 50 || large.max > 500) throw new Error(`keys are slow: ${report}`);
				if (end.max > 1500) throw new Error(`Ctrl+End stalls: ${report}`);
				return report;
			} finally {
				await closeActiveTab();
				rmSync(path, { force: true });
				if (await js(d, `return !!document.querySelector('.list-panel')`)) await js(d, toggleList);
			}
		});

		// ---- version catalogue -------------------------------------------
		console.log('\n=== HL7 version catalogue ===');
		await r.check('XSD export dialog opens', async () => {
			await tools(d, 'xsd');
			await waitFor(d, 'return !!document.querySelector(".xsd-controls select")', 10000, 'dialog');
			return 'open';
		});
		const versionLabels = () => js(d, `
			return [...document.querySelectorAll('.xsd-controls select')[0].options].map(o => o.textContent.trim());
		`);
		// "HL7 v2.7.1 (= v2.7) (PRO)" exports 2.7.1 — the alias note and the
		// tier badge are not versions on offer, so take the first token only.
		// Matching the label as a substring would let v2.7.1's alias note
		// stand in for a missing v2.7 entry.
		const versionOf = (label) => {
			const tok = label.split(/\s+/).find((t) => /^v\d/.test(t));
			return tok ? tok.slice(1) : '';
		};
		const WANT = ['2.1', '2.2', '2.3', '2.3.1', '2.4', '2.5', '2.5.1', '2.6', '2.7', '2.7.1'];
		await r.check('every shipped version is offered', async () => {
			const offered = (await versionLabels()).map(versionOf);
			const missing = WANT.filter((v) => !offered.includes(v));
			if (missing.length) throw new Error(`missing v${missing.join(', v')}; offered: ${offered.join(', ')}`);
			if (offered.length !== WANT.length) throw new Error(`expected ${WANT.length}, got ${offered.length}`);
			return `${offered.length} versions`;
		});
		await r.check('v2.7.1 is marked as an alias of v2.7', async () => {
			const hit = (await versionLabels()).find((o) => o.includes('2.7.1'));
			if (!hit || !hit.includes('= v2.7')) throw new Error(`label is "${hit}"`);
			return hit;
		});
		await r.check('the oldest catalogue exports', async () => {
			const i = (await versionLabels()).map(versionOf).indexOf('2.1');
			if (i < 0) throw new Error('no v2.1 option to select');
			await js(d, `
				const s = document.querySelectorAll('.xsd-controls select')[0];
				s.selectedIndex = ${i};
				s.dispatchEvent(new Event('change', { bubbles: true }));
			`);
			const n = await waitFor(d, `
				const m = document.querySelectorAll('.xsd-controls select')[1];
				return m && m.options.length > 1 ? m.options.length : 0;
			`, 15000, 'v2.1 messages');
			return `v2.1 lists ${n} messages`;
		});
		await closeModal(d);

		// ---- FHIRPath ----------------------------------------------------
		console.log('\n=== FHIRPath ===');
		await r.check('F6 on JSON that is no FHIR resource says so, not the checks of an HL7 header', async () => {
			const found = [];
			for (const json of ['{\n  "name": "bridgelab",\n  "version": "2.2.0"\n}\n', '[1, 2]']) {
				await paste(d, json);
				const report = await validate(d);
				if (!/The JSON is not a FHIR resource: it has no "resourceType"/.test(report)) throw new Error(`${JSON.stringify(json)}: ${report.slice(0, 200)}`);
				if (/STRUCT-00|too short|First segment/.test(report)) throw new Error(`${JSON.stringify(json)}: HL7 header checks: ${report.slice(0, 200)}`);
				found.push(report.match(/The JSON is not a FHIR resource[^.]*/)[0]);
			}
			return found.join(' | ');
		});
		// A message pasted by hand into a string, its backslash not escaped,
		// and an array cut short: JSON that does not parse, not an engine
		// log whose header F6 checks.
		await r.check('F6 on JSON that does not parse, a message in one of its strings, says where it breaks', async () => {
			const found = [];
			for (const [json, want] of [
				['{\n  "resourceType": "Parameters",\n  "parameter": [{"name": "m", "valueString": "MSH|^~\\&|A|B|C|D|20260302||ADT^A01|1|P|2.5\\rPID|1||123^^^H^MR||DOE^JOHN"}]\n}\n', /An escape sequence \(\\…\) in a string is not valid, at line \d+, column \d+/],
				['[\n  {\n    "resourceType": "Patient",\n    "id": "p1"\n  },\n', /The text ends before the JSON is complete, at line \d+, column \d+/],
			]) {
				await paste(d, json);
				const report = await validate(d);
				if (!want.test(report)) throw new Error(`${JSON.stringify(json.slice(0, 40))}: ${report.slice(0, 200)}`);
				if (/STRUCT-00|too short|First segment/.test(report)) throw new Error(`${JSON.stringify(json.slice(0, 40))}: HL7 header checks: ${report.slice(0, 200)}`);
				found.push(report.match(want)[0]);
			}
			return found.join(' | ');
		});
		await r.check('FHIR JSON detected on paste', async () => {
			await paste(d, PATIENT);
			return waitFor(d, `
				const e = [...document.querySelectorAll('*')].find(x =>
					x.children.length === 0 && /FHIR (JSON|XML)/.test(x.textContent));
				return e ? e.textContent.trim() : 0;
			`, 15000, 'format badge');
		});
		await r.check('FHIRPath panel opens', async () => {
			await tools(d, 'fhirpath');
			await waitFor(d, 'return !!document.querySelector("#fp-expr")', 10000, 'panel');
			return 'open';
		});

		const cases = [
			['navigation', 'Patient.name.family', (x) => x.values.length === 2],
			['three-valued logic', 'true and {}', (x) => x.empty],
			['operator precedence', '1 + 2 * 3', (x) => x.values[0] === '7'],
			['partial-precision dates', '@2015-02-04 = @2015-02', (x) => x.empty],
			['unit conversion', "4 'g' = 4000 'mg'", (x) => x.values[0] === 'true'],
			['duration arithmetic', 'Patient.birthDate + 18 years', (x) => /2008-05-15/.test(x.values[0] || '')],
			['descending sort', "('a' | 'c' | 'b').sort(-$this)", (x) => /"c"/.test(x.values[0] || '')],
			['string functions', "Patient.name.family.join(', ')", (x) => /Smith/.test(x.values[0] || '')],
			['where + count', "Patient.telecom.where(system = 'phone').count()", (x) => x.values[0] === '1'],
			// Shown as the engine writes it: read as a JavaScript number it was 7.3.
			['decimals keep their digits', '6.30 + 1.00 | 12345678901234567890.5',
				(x) => x.values[0] === '7.30' && x.values[1] === '12345678901234567890.5'],
			['unknown function is named', 'Patient.nosuchfn()', (x) => /unknown function/i.test(x.error || '')],
		];
		for (const [label, expr, ok] of cases) {
			await r.check(`${label}: ${expr}`, async () => {
				const x = await fhirpath(d, expr);
				if (!ok(x)) throw new Error(`got ${JSON.stringify(x).slice(0, 140)}`);
				return x.error ? 'reported' : x.empty ? 'empty (correct)' : x.values.join(' | ').slice(0, 50);
			});
		}

		await r.check('trace() shows its captures', async () => {
			await fhirpath(d, "Patient.name.trace('names').count()");
			const t = await js(d, `
				const b = document.querySelector('.trace-block');
				return b ? b.textContent.replace(/\\s+/g,' ').trim().slice(0, 60) : '';
			`);
			if (!t) throw new Error('no trace block');
			return t;
		});

		await r.check('FHIR XML has typed primitives, as in JSON', async () => {
			// Every XML primitive used to arrive as a string: Patient.active
			// was never "= true" and a Quantity value could not be compared.
			await paste(d, '<Observation xmlns="http://hl7.org/fhir"><status value="final"/>'
				+ '<code><text value="Glucose"/></code>'
				+ '<valueQuantity><value value="6.30"/><unit value="mmol/L"/></valueQuantity></Observation>');
			const x = await fhirpath(d, 'Observation.value.value > 6.2');
			if (x.error) throw new Error(x.error);
			if (x.values.join('') !== 'true') throw new Error(JSON.stringify(x).slice(0, 120));
			return 'Observation.value.value > 6.2 = true';
		});

		await r.check('resolve() follows a Reference inside a Bundle', async () => {
			await paste(d, BUNDLE);
			const x = await fhirpath(d, 'Bundle.entry.resource.ofType(Observation).subject.resolve().id');
			if (x.error) throw new Error(x.error);
            if (!x.values.join('').includes('p2')) throw new Error(JSON.stringify(x).slice(0, 120));
			return x.values.join('');
		});

		await r.check('a choice element is reached by its base name', async () => {
			const x = await fhirpath(d, 'Bundle.entry.resource.ofType(Observation).value.unit');
			if (x.error) throw new Error(x.error);
			if (!x.values.join('').includes('mg')) throw new Error(JSON.stringify(x).slice(0, 120));
			return x.values.join('');
		});

		// ---- FHIR rules builder -------------------------------------------
		console.log('\n=== FHIR rules builder ===');
		await r.check('rules dialog opens', async () => {
			await tools(d, 'rules');
			await waitFor(d, 'return !!document.querySelector(".rules-layout")', 10000, 'rules dialog');
			return 'open';
		});
		await r.check('a preset creates a rule', async () => {
			await js(d, `
				const c = document.querySelector('.preset-chip');
				if (!c) throw new Error('no preset chips'); c.click();
			`);
			await sleep(500);
			const n = await js(d, 'return document.querySelectorAll(".rule-row").length');
			if (!n) throw new Error('no rule row appeared');
			return `${n} rule(s)`;
		});
		await r.check('the editor exposes both rule forms', async () => {
			const ok = await js(d, `
				return document.querySelectorAll('.mode-btn').length === 2 &&
					document.querySelectorAll('.rule-editor input').length > 0;
			`);
			if (!ok) throw new Error('rule editor incomplete');
			return 'expression / path+check';
		});
		await r.check('closing the rules dialog with an unsaved rule asks, and Discard closes it', async () => {
			// The rule added above is not saved: closing asks first. Left
			// unanswered, the question kept the dialog open, and every app
			// shortcut of the checks after it stood down.
			await closeModal(d);
			const ask = await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]')?.textContent ?? null`, 5000, 'the discard question');
			await js(d, `document.querySelector('.dialog[role="alertdialog"] .dialog-footer .btn-primary')?.click()`);
			await waitFor(d, `return document.querySelector('.modal-overlay, .modal-backdrop, [aria-modal="true"]') ? null : true`, 5000, 'no dialog left open');
			return ask.replace(/\s+/g, ' ').trim().slice(0, 80);
		});

		// ---- profile validation --------------------------------------------
		console.log('\n=== FHIR profile validation ===');
		await r.check('package manager opens', async () => {
			await tools(d, 'profile');
			await waitFor(d, 'return !!document.querySelector(".modal")', 10000, 'dialog');
			return 'open';
		});

		const installed = await js(d, `
			const t = document.querySelector('.modal table.packages');
			return t ? t.textContent.replace(/\\s+/g,' ').trim() : '';
		`);
		await closeModal(d);

		if (!installed) {
			// The R4 core ships inside the binary, so an empty package manager
			// means the embedded index failed to load — a build defect.
			r.record('built-in FHIR R4 core is listed', false, 'package manager lists nothing');
		} else {
			await r.check('built-in FHIR R4 core is listed', () => {
				if (!/hl7\.fhir\.r4\.core/.test(installed)) throw new Error(installed.slice(0, 120));
				return installed.slice(0, 90);
			});

			// A type no package defines is the one honest "not checked" left.
			await r.check('conformance is reported as NOT checked for an unknown type', async () => {
				await paste(d, JSON.stringify({ resourceType: 'Patiend', id: 'p1' }, null, 1));
				const txt = await validate(d);
				if (!/not checked/i.test(txt)) throw new Error(`no such note: ${txt.slice(0, 150)}`);
				return 'note present';
			});

			await r.check('a conforming resource produces no profile findings', async () => {
				await paste(d, JSON.stringify({
					resourceType: 'Patient', id: 'p1', active: true, gender: 'female',
					name: [{ family: 'Smith', given: ['Jane'] }],
				}, null, 1));
				const txt = await validate(d);
				if (/is not defined by|must be a|is required/.test(txt)) {
					throw new Error(`unexpected finding: ${txt.slice(0, 160)}`);
				}
				if (!/installed FHIR profile package/i.test(txt)) {
					throw new Error('report does not say profiles were applied');
				}
				return 'clean, and reported as checked';
			});

			const broken = [
				['misspelled element', { resourceType: 'Patient', id: 'p', genderr: 'female' }, /genderr.*not defined/],
				['wrong JSON type', { resourceType: 'Patient', id: 'p', active: 'yes' }, /must be a boolean/i],
				['choice element in plain form',
					{ resourceType: 'Observation', id: 'o', status: 'final', code: { text: 'x' }, value: { value: 1 } },
					/'value'.*not defined/],
				['required element missing', { resourceType: 'Observation', id: 'o' }, /is required/],
				['profile declared but not installed',
					{ resourceType: 'Patient', id: 'p', meta: { profile: ['http://example.org/nope'] } },
					/not installed/i],
			];
			for (const [label, doc, pattern] of broken) {
				await r.check(`caught: ${label}`, async () => {
					await paste(d, JSON.stringify(doc, null, 1));
					const txt = await validate(d);
					if (!pattern.test(txt)) throw new Error(txt.slice(0, 170));
					return 'reported';
				});
			}
		}

		// ---- HL7 v2 to FHIR R4 (Pro) ------------------------------------
		// Pro: the fresh profile's 14-day trial has it, as it has FHIRPath.
		console.log('\n=== HL7 v2 to FHIR ===');
		/** The active tab's name and the Conversion panel as shown, once the
		 *  Bundle has been validated (the summary counts its errors). */
		const convState = `
			const tab = document.querySelector('.tab.active .tab-label')?.textContent.trim() ?? '';
			const panel = document.querySelector('.conversion-panel');
			const summary = panel?.querySelector('.conv-validation')?.textContent.trim() ?? '';
			if (!panel || !/→ FHIR/.test(tab) || !/\\d+ errors/.test(summary)) return null;
			return {
				tab,
				map: panel.querySelector('.conv-map')?.textContent.trim() ?? '',
				summary,
				errors: Number(/(\\d+) errors/.exec(summary)[1]),
				chips: [...panel.querySelectorAll('.conv-chip')].map((c) => c.textContent.trim()),
				rows: [...panel.querySelectorAll('.conv-row')].map((r) => r.querySelector('.conv-place')?.textContent.trim()),
				validationErrors: document.querySelector('.summary-badge.error')?.textContent.trim() ?? '0',
			};`;
		const tabCount = () => js(d, `return document.querySelectorAll('.tab').length`);
		const convert = async (text) => {
			await paste(d, text);
			const before = await tabCount();
			await tools(d, 'convert to fhir');
			const state = await waitFor(d, convState, 30000, 'the converted tab, validated');
			if (await tabCount() !== before + 1) throw new Error('no new tab');
			return state;
		};

		await r.check('an ADT converts into a new FHIR tab that validates with 0 errors', async () => {
			const s = await convert(HL7_V23);
			if (s.tab !== 'ADT^A01 → FHIR') throw new Error(`tab ${s.tab}`);
			if (s.map !== 'ADT_A01 · IG v2-to-FHIR 1.0.0') throw new Error(`header ${s.map}`);
			if (s.errors !== 0 || s.validationErrors !== '0') throw new Error(`${s.summary}; validation panel ${s.validationErrors}`);
			if (!s.chips.some((c) => c.startsWith('Patient')) || !s.chips.some((c) => c.startsWith('Encounter'))) throw new Error(s.chips.join(', '));
			const format = await js(d, `return [...document.querySelectorAll('*')].find((x) => x.children.length === 0 && /FHIR JSON/.test(x.textContent))?.textContent.trim() ?? ''`);
			if (!format) throw new Error('the new tab is not read as FHIR');
			// EVN-1 goes nowhere in the guide's ADT map: the panel says so.
			if (!s.rows.includes('EVN-1')) throw new Error(`rows ${s.rows.join(' ')}`);
			return `${s.tab}: ${s.summary}; ${s.chips.join(', ')}`;
		});

		const oru = readFileSync(new URL('../../src-tauri/resources/samples/oru_r01_cbc_v2.5.1.hl7', import.meta.url), 'utf8');
		await r.check('an ORU converts with its Patient, DiagnosticReport and Observations, 0 errors', async () => {
			const s = await convert(oru);
			if (s.tab !== 'ORU^R01 → FHIR') throw new Error(`tab ${s.tab}`);
			if (s.errors !== 0 || s.validationErrors !== '0') throw new Error(s.summary);
			for (const type of ['Patient', 'DiagnosticReport', 'Observation']) {
				if (!s.chips.some((c) => c.startsWith(`${type} `))) throw new Error(`no ${type}: ${s.chips.join(', ')}`);
			}
			return `${s.summary}; ${s.chips.join(', ')}`;
		});

		await r.check('a value not converted is listed, and a click selects its field in the message', async () => {
			// MSH-12 (the version) is mapped nowhere: it has a row, technical
			// values (MSH-1, the Set IDs) do not until asked for.
			const rows = await js(d, `return [...document.querySelectorAll('.conversion-panel .conv-row')].map((r) => r.querySelector('.conv-place').textContent.trim())`);
			if (!rows.includes('MSH-12') || rows.includes('MSH-1') || rows.includes('OBX-1')) throw new Error(rows.join(' '));
			await js(d, `[...document.querySelectorAll('.conversion-panel .conv-row')].find((r) => r.querySelector('.conv-place').textContent.trim() === 'MSH-12').click()`);
			const at = await waitFor(d, `
				const tab = document.querySelector('.tab.active .tab-label')?.textContent.trim() ?? '';
				const node = document.querySelector('.tree-node.selected')?.dataset.nodeId ?? null;
				return !/→ FHIR/.test(tab) && node === 'seg0.f12' ? { tab, node } : null;`, 10000, 'the source tab with MSH-12 selected');
			return `${at.tab}: ${at.node}`;
		});

		await r.check('Community: the upgrade dialog, and no tab', async () => {
			// The licence check is the backend's (Rust unit tests cover it for
			// every tier); a fresh profile is a trial, so the refusal a
			// Community licence gets is answered here in its place, as the
			// backend words it.
			await paste(d, HL7_V23);
			const before = await tabCount();
			await js(d, `
				const real = window.fetch;
				window.__blConvertStub = real;
				window.fetch = function (input, init) {
					const url = decodeURIComponent(typeof input === 'string' ? input : input.url);
					if (url.endsWith('/convert_v2_to_fhir')) {
						const refusal = { code: 'upgrade_required', params: {}, message: 'UPGRADE_REQUIRED:v2_to_fhir:Professional:This feature requires the Professional edition. Upgrade at Settings → Activation or contact info@techemv.it.' };
						return Promise.resolve(new Response(JSON.stringify(refusal), { status: 200, headers: { 'Content-Type': 'application/json', 'Tauri-Response': 'error' } }));
					}
					return real.apply(this, arguments);
				};`);
			try {
				await tools(d, 'convert to fhir');
				const text = await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]')?.textContent ?? null`, 10000, 'the upgrade dialog');
				if (!/requires the Professional edition/.test(text) || !/See prices/.test(text)) throw new Error(text.slice(0, 160));
				// Close, not See prices: that opens the browser.
				await js(d, `[...document.querySelectorAll('.dialog-footer .btn')].find((b) => !b.classList.contains('btn-primary'))?.click()`);
				await sleep(400);
				if (await tabCount() !== before) throw new Error('a tab opened');
				return 'upgrade dialog, no tab';
			} finally {
				await js(d, `if (window.__blConvertStub) { window.fetch = window.__blConvertStub; delete window.__blConvertStub; }`);
			}
		});

		// ---- communication ----------------------------------------------
		// The peers are servers of this process on 127.0.0.1: the app's
		// backend connects to them as to any other.
		console.log('\n=== communication ===');
		const openComm = async () => {
			const modal = await js(d, `return document.querySelector('.modal-overlay, .modal-backdrop, [aria-modal="true"]')?.textContent.trim().slice(0, 80) ?? null`);
			if (modal) throw new Error(`a dialog is open, so Ctrl+K does nothing: ${modal}`);
			if (!(await js(d, `return !!document.querySelector('.comm-panel')`))) {
				await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true }))`);
			}
			await waitFor(d, `return !!document.querySelector('.comm-panel') || null`, 5000, 'the Communication panel');
			await js(d, `[...document.querySelectorAll('.panel-tab')].find((b) => b.textContent.trim() === 'Communication')?.click()`);
		};
		const closeComm = () => js(d, `if (document.querySelector('.comm-panel')) window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true }))`);
		const commTab = (label) => js(d, `const [label] = arguments; [...document.querySelectorAll('.comm-tab')].find((b) => b.textContent.trim().startsWith(label))?.click()`, label);
		/** Type `value` into the form control `selector` as the user would:
		 *  Svelte's bindings listen to input and change. */
		const setCommField = (selector, value) => js(d, `
			const el = document.querySelector(${JSON.stringify(selector)});
			if (!el) throw new Error('no ' + ${JSON.stringify(selector)});
			const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : el instanceof HTMLSelectElement ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
			Object.getOwnPropertyDescriptor(proto, 'value').set.call(el, ${JSON.stringify(String(value))});
			el.dispatchEvent(new Event('input', { bubbles: true }));
			el.dispatchEvent(new Event('change', { bubbles: true }));`);
		const listening = (server) => new Promise((done) => server.listen(0, '127.0.0.1', () => done(server.address().port)));

		await r.check("an HTTP profile saved without headers does not send the headers of the profile chosen before", async () => {
			// Profile A carries a token; profile B none. Choosing A then B
			// left A's Authorization header in the form, and B's server got it.
			const seen = [];
			const server = createHttpServer((req, res) => {
				req.resume();
				req.on('end', () => { seen.push({ path: req.url, auth: req.headers.authorization ?? null }); res.end('ok'); });
			});
			const port = await listening(server);
			const url = 'input[placeholder="https://server/fhir/Patient"]';
			const headers = 'textarea[placeholder="Content-Type: application/json"]';
			const name = '.comm-form input[placeholder="Profile name…"]';
			const save = `[...document.querySelectorAll('.comm-form .btn-sm')].find((b) => b.textContent.trim() === 'Save')?.click()`;
			const optionOf = `const [profile] = arguments; return [...document.querySelectorAll('#http-profile option')].find((o) => o.textContent.trim() === profile)?.value || null`;
			try {
				await openComm();
				await commTab('HTTP');
				await waitFor(d, `return document.querySelector(${JSON.stringify(url)}) ? true : null`, 5000, 'the HTTP form');
				await setCommField('#http-method', 'GET');
				await setCommField(url, `http://127.0.0.1:${port}/a`);
				await setCommField(headers, 'Authorization: Bearer E2E-SECRET-A');
				await setCommField(name, 'E2E profile A');
				await js(d, save);
				const a = await waitFor(d, optionOf, 5000, 'profile A saved', 'E2E profile A');
				await setCommField(url, `http://127.0.0.1:${port}/b`);
				await setCommField(headers, '');
				await setCommField(name, 'E2E profile B');
				await js(d, save);
				const b = await waitFor(d, optionOf, 5000, 'profile B saved', 'E2E profile B');
				await setCommField('#http-profile', a);
				await waitFor(d, `return document.querySelector(${JSON.stringify(headers)}).value.includes('E2E-SECRET-A') || null`, 5000, "profile A's headers");
				await setCommField('#http-profile', b);
				const form = await waitFor(d, `const u = document.querySelector(${JSON.stringify(url)}).value; return u.endsWith('/b') ? { url: u, headers: document.querySelector(${JSON.stringify(headers)}).value } : null`, 5000, "profile B's URL");
				if (form.headers !== '') throw new Error(`Headers box with profile B: ${JSON.stringify(form.headers)}`);
				await js(d, `document.querySelector('.comm-form .btn-primary').click()`);
				await waitFor(d, `return document.querySelector('.comm-form .result') ? true : null`, 15000, 'the reply');
				const got = seen.find((x) => x.path === '/b');
				if (!got) throw new Error(`requests seen: ${JSON.stringify(seen)}`);
				if (got.auth) throw new Error(`profile B's server got Authorization: ${got.auth}`);
				return `profile B: headers empty, its server got no Authorization`;
			} finally {
				server.close();
				await closeComm();
			}
		});

		await r.check('a token typed under Authentication is not sent to the server of another profile', async () => {
			// No profile saves the user, password or token under
			// Authentication; they stayed in the form when another profile
			// was chosen, and the token typed for A went to B's server.
			const seen = [];
			const serve = (name) => createHttpServer((req, res) => {
				req.resume();
				req.on('end', () => { seen.push({ server: name, auth: req.headers.authorization ?? null }); res.end('ok'); });
			});
			const serverA = serve('A');
			const serverB = serve('B');
			const portA = await listening(serverA);
			const portB = await listening(serverB);
			const url = 'input[placeholder="https://server/fhir/Patient"]';
			const headers = 'textarea[placeholder="Content-Type: application/json"]';
			const name = '.comm-form input[placeholder="Profile name…"]';
			const save = `[...document.querySelectorAll('.comm-form .btn-sm')].find((b) => b.textContent.trim() === 'Save')?.click()`;
			const optionOf = `const [profile] = arguments; return [...document.querySelectorAll('#http-profile option')].find((o) => o.textContent.trim() === profile)?.value || null`;
			/** Send, and the request server `to` got from it. */
			const send = async (to) => {
				const before = seen.filter((x) => x.server === to).length;
				await waitFor(d, `return document.querySelector('.comm-form .btn-primary:not(:disabled)') ? true : null`, 15000, 'the Send button');
				await js(d, `document.querySelector('.comm-form .btn-primary').click()`);
				for (let i = 0; i < 150 && seen.filter((x) => x.server === to).length === before; i++) await sleep(100);
				const got = seen.filter((x) => x.server === to)[before];
				if (!got) throw new Error(`no request reached server ${to}: ${JSON.stringify(seen)}`);
				return got;
			};
			try {
				await openComm();
				await commTab('HTTP');
				await waitFor(d, `return document.querySelector(${JSON.stringify(url)}) ? true : null`, 5000, 'the HTTP form');
				await setCommField('#http-method', 'GET');
				await setCommField(headers, '');
				await setCommField(url, `http://127.0.0.1:${portA}/a`);
				await setCommField(name, 'E2E auth A');
				await js(d, save);
				const a = await waitFor(d, optionOf, 5000, 'profile A saved', 'E2E auth A');
				await setCommField(url, `http://127.0.0.1:${portB}/b`);
				await setCommField(name, 'E2E auth B');
				await js(d, save);
				const b = await waitFor(d, optionOf, 5000, 'profile B saved', 'E2E auth B');
				await setCommField('#http-profile', a);
				await waitFor(d, `return document.querySelector(${JSON.stringify(url)}).value.endsWith('/a') || null`, 5000, "profile A's URL");
				if (!(await js(d, `return !!document.querySelector('#http-auth')`))) await js(d, `document.querySelector('.comm-form .toggle-advanced').click()`);
				await waitFor(d, `return document.querySelector('#http-auth') ? true : null`, 5000, 'the advanced HTTP settings');
				await setCommField('#http-auth', 'bearer');
				await waitFor(d, `return document.querySelector('#http-token') ? true : null`, 5000, 'the token box');
				await setCommField('#http-token', 'E2E-TOKEN-A');
				const toA = await send('A');
				if (toA.auth !== 'Bearer E2E-TOKEN-A') throw new Error(`profile A's server got Authorization: ${toA.auth}`);
				await setCommField('#http-profile', b);
				const form = await waitFor(d, `const u = document.querySelector(${JSON.stringify(url)}).value; return u.endsWith('/b') ? { token: document.querySelector('#http-token')?.value ?? null } : null`, 5000, "profile B's URL");
				if (form.token !== '') throw new Error(`token box with profile B: ${JSON.stringify(form.token)}`);
				const toB = await send('B');
				if (toB.auth) throw new Error(`profile B's server got Authorization: ${toB.auth}`);
				return 'A got its token; choosing B emptied the token box, and B got no Authorization';
			} finally {
				serverA.close();
				serverB.close();
				await closeComm();
			}
		});

		await r.check('an MSA-1 that only looks like AA is not an acknowledgement: amber reply, no badge, under No ACK', async () => {
			// Cyrillic "АА" read as an answer: a plain "Response", a neutral
			// badge in the History, and a row under no filter but All.
			const server = createTcpServer((socket) => {
				let got = '';
				socket.setEncoding('utf8');
				socket.on('data', (chunk) => {
					got += chunk;
					if (!got.includes('\x1c')) return;
					const msh = got.replace(/^\x0b/, '').split('\r')[0].split('|');
					const ack = `MSH|^~\\&|PEER|PEER|${msh[2] ?? ''}|${msh[3] ?? ''}|20260101120000||ACK|E2EACK|P|2.5\rMSA|\u0410\u0410|${msh[9] ?? ''}\r`;
					socket.end(`\x0b${ack}\x1c\r`);
				});
				socket.on('error', () => {});
			});
			const port = await listening(server);
			try {
				await paste(d, 'MSH|^~\\&|E2E|FAC|PEER|FAC|20260101120000||ADT^A01|E2ELOOK|P|2.5\rPID|1||42^^^FAC^MR||Lookalike^Ack\r');
				await openComm();
				await commTab('MLLP');
				await waitFor(d, `return document.querySelector('#mllp-host') ? true : null`, 5000, 'the MLLP form');
				await setCommField('#mllp-host', '127.0.0.1');
				await setCommField('#mllp-port', port);
				await js(d, `[...document.querySelectorAll('.comm-form .btn-primary')].find((b) => b.textContent.trim() === 'Send via MLLP')?.click()`);
				const result = await waitFor(d, `const r = [...document.querySelectorAll('.comm-form .result')].at(-1);
					return r && r.querySelector('.result-label') ? {
						cls: r.className, label: r.querySelector('.result-label').textContent.trim(),
						warning: r.querySelector('.result-warning')?.textContent.trim() ?? '',
					} : null`, 15000, 'the reply');
				if (/\bsuccess\b/.test(result.cls) || !/\bwarning\b/.test(result.cls)) throw new Error(`reply shown as ${result.cls}`);
				if (!/is not an HL7 acknowledgement code/.test(result.warning)) throw new Error(`warning: ${result.warning}`);
				if (result.label !== 'Response') throw new Error(`label: ${result.label}`);
				await commTab('History');
				const target = `127.0.0.1:${port}`;
				const rowOf = `[...document.querySelectorAll('.history-row')].find((x) => x.querySelector('.h-target')?.textContent.trim() === arguments[0])`;
				const row = await waitFor(d, `const x = ${rowOf}; return x ? { badge: x.querySelector('.c-ack')?.textContent ?? null } : null`, 10000, 'the History row', target);
				if (row.badge !== null) throw new Error(`History badge ${row.badge}`);
				await js(d, `[...document.querySelectorAll('.history-toolbar .ack-chip')].find((b) => b.textContent.trim().startsWith('No ACK'))?.click()`);
				await waitFor(d, `return [...document.querySelectorAll('.history-toolbar .ack-chip')].find((b) => b.classList.contains('active'))?.textContent.trim().startsWith('No ACK') || null`, 5000, 'No ACK chosen');
				if (!(await js(d, `return !!${rowOf}`, target))) throw new Error('the row is not listed under No ACK');
				await js(d, `[...document.querySelectorAll('.history-toolbar .ack-chip')].find((b) => b.textContent.trim().startsWith('All'))?.click()`);
				return `${result.label}, amber: ${result.warning.slice(0, 60)}…; History: no badge, under No ACK`;
			} finally {
				server.close();
				await closeComm();
			}
		});

		// ---- content security policy ------------------------------------
		// The CSP in tauri.conf.json is what makes "the app only talks to
		// api.github.com on its own" true of the webview, not just of the
		// code. Monaco, the tree and the dialogs above already ran under it.
		console.log('\n=== content security policy ===');
		// Resolves with the violated directive, or 'none' once the request
		// settled without one (a network failure or the 3 s abort offline is
		// not a violation).
		const probe = (url) => d.executeAsyncScript(`
			const done = arguments[arguments.length - 1];
			let seen = null;
			const on = (e) => { seen = e.violatedDirective; };
			document.addEventListener('securitypolicyviolation', on);
			const end = () => setTimeout(() => {
				document.removeEventListener('securitypolicyviolation', on);
				done(seen || 'none');
			}, 300);
			// A CSP refusal is immediate; cap the network attempt so an
			// air-gapped or black-holed network cannot stall the probe.
			const ctl = new AbortController();
			setTimeout(() => ctl.abort(), 3000);
			fetch(${JSON.stringify(url)}, { method: 'HEAD', signal: ctl.signal }).then(end, end);
		`);
		await r.check('a connection to any other host is blocked', async () => {
			const v = await probe('https://example.com/');
			if (!String(v).startsWith('connect-src')) throw new Error(`violation: ${v}`);
			return v;
		});
		await r.check('the update-check host is allowed', async () => {
			const v = await probe('https://api.github.com/');
			if (v !== 'none') throw new Error(`violation: ${v}`);
			return 'no violation';
		});
		await r.check('inline styles still apply', async () => {
			const color = await js(d, `
				const s = document.createElement('style');
				s.textContent = '#bl-csp-probe { color: rgb(1, 2, 3); }';
				document.head.appendChild(s);
				const el = document.createElement('div');
				el.id = 'bl-csp-probe';
				document.body.appendChild(el);
				const c = getComputedStyle(el).color;
				el.remove(); s.remove();
				return c;`);
			if (color !== 'rgb(1, 2, 3)') throw new Error(`computed ${color}`);
			return color;
		});

		// ---- windows and navigation --------------------------------------
		// Last: the first can leave the page elsewhere if it fails, and the
		// second ends the app.
		console.log('\n=== windows and navigation ===');
		await r.check('the window refuses to load a page that is not the app', async () => {
			// A link the webview followed by itself (a middle click, its own
			// "Open Link") replaced the app. The backend now refuses every
			// navigation away from the app's pages; web and e-mail links go
			// to the browser or mail client, an unknown scheme nowhere.
			const before = await js(d, `return location.href`);
			await js(d, `setTimeout(() => { location.href = 'bl-e2e-nowhere:test'; }, 0)`);
			await sleep(2000);
			const after = await js(d, `return { href: location.href, shell: !!document.querySelector('.menu-trigger') }`).catch((e) => ({ error: String(e) }));
			if (after.href !== before || !after.shell) throw new Error(`before ${before}; after ${JSON.stringify(after)}`);
			return `still at ${after.href}`;
		});
		await r.check('with the database in memory, closing the window asks about unsaved tabs first', async () => {
			// A database in memory (its file could not be opened, or a second
			// window) keeps no session: with restore on, the window closed
			// and the unsaved tabs were gone at the next launch, unasked.
			await paste(d, HL7_V23);
			await stubIpc(['database_in_memory'], { database_in_memory: true });
			try {
				await js(d, `window.__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'main' }).catch(() => {})`);
				const question = await waitFor(d, `return document.querySelector('.dialog[role="alertdialog"]')?.textContent ?? null`, 10000, 'the question');
				const asked = (await ipcCalls()).filter((c) => c.cmd === 'database_in_memory').length;
				await js(d, `[...document.querySelectorAll('.dialog[role="alertdialog"] .dialog-footer .btn')].find((b) => !b.classList.contains('btn-primary'))?.click()`);
				await sleep(800);
				if (!(await js(d, `return !!document.querySelector('.menu-trigger')`))) throw new Error('the window closed after Cancel');
				if (!asked) throw new Error('the backend was not asked where the session goes');
				return `asked (“${question.replace(/\s+/g, ' ').trim().slice(0, 90)}”); kept open after Cancel`;
			} finally {
				await unstubIpc();
			}
		});
		await r.check('closing the main window ends the app, the manual window included', async () => {
			// Left running with only the manual, the app kept the MLLP
			// listener bound, and every later launch, a double-clicked file
			// too, went to a main window that was gone: nothing appeared.
			const main = await d.getWindowHandle();
			await js(d, `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F1', bubbles: true }))`);
			let handles = [];
			for (const end = Date.now() + 15000; handles.length < 2 && Date.now() < end;) {
				await sleep(500);
				handles = await d.getAllWindowHandles();
			}
			if (handles.length < 2) throw new Error('the manual window did not open');
			await d.switchTo().window(main);
			// The close request the title-bar button sends. Session restore
			// is on in a fresh profile, so the tabs are saved, not asked about.
			await js(d, `window.__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'main' }).catch(() => {})`).catch(() => {});
			// Ended: the driver has no windows left, or no session.
			const answer = () => Promise.race([
				d.getAllWindowHandles().then((h) => h.length, () => 0),
				sleep(3000).then(() => null),
			]);
			let left = null;
			for (const end = Date.now() + 20000; left !== 0 && Date.now() < end;) {
				await sleep(500);
				left = await answer();
			}
			if (left === null) throw new Error('WebDriver stopped answering: check by hand that no BridgeLab process is left');
			if (left !== 0) throw new Error(`${left} window(s) still open 20 s after the main window was closed`);
			return 'no window left: the app has ended';
		});
	} finally {
		await d.quit().catch(() => {});
	}
	return r;
}

if (import.meta.url === `file://${process.argv[1]}`) {
	const r = await appSuite();
	process.exit(r.finish() ? 0 : 1);
}
