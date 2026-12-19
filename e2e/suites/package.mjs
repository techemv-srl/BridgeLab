// Package-level checks. These need no display: they read the built artifacts
// and, when the package is installed, what it put on the system.
//
// Run as part of `node e2e/run.mjs`, or on its own with:
//   node e2e/suites/package.mjs <path-to-.deb>

import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { Report } from '../lib.mjs';

const run = (cmd, args) => execFileSync(cmd, args, { encoding: 'utf8' });
// Every character a regular expression reads as syntax, escaped.
const escapeRegExp = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

export async function packageSuite(debPath) {
	const r = new Report('package');
	console.log('\n=== package ===');

	if (!debPath || !existsSync(debPath)) {
		r.record('.deb present', false, `not found: ${debPath}`);
		return r;
	}

	let control = '';
	let contents = '';
	await r.check('.deb is readable', () => {
		control = run('dpkg', ['-I', debPath]);
		contents = run('dpkg', ['-c', debPath]);
		return `${(readFileSync(debPath).length / 1048576).toFixed(1)} MB`;
	});

	await r.check('version matches package.json', () => {
		const want = JSON.parse(readFileSync(new URL('../../package.json', import.meta.url))).version;
		const got = (control.match(/^\s*Version:\s*(\S+)/m) || [])[1];
		if (got !== want) throw new Error(`package.json says ${want}, .deb says ${got}`);
		return got;
	});

	await r.check('runtime dependencies declared exactly once', () => {
		const line = (control.match(/^\s*Depends:\s*(.+)$/m) || [])[1] || '';
		const deps = line.split(',').map((s) => s.trim()).filter(Boolean);
		const dupes = deps.filter((d, i) => deps.indexOf(d) !== i);
		if (dupes.length) throw new Error(`duplicated: ${[...new Set(dupes)].join(', ')}`);
		for (const need of ['libwebkit2gtk-4.1-0', 'libgtk-3-0', 'xdg-utils']) {
			if (!deps.includes(need)) throw new Error(`missing ${need}; have: ${deps.join(', ')}`);
		}
		return deps.join(', ');
	});

	// Releases up to 2.0 were packaged as "bridge-lab": the package must
	// take its place on install, not sit beside it with a second menu entry.
	await r.check('named bridgelab, replacing bridge-lab', () => {
		const field = (name) => ((control.match(new RegExp(`^\\s*${name}:\\s*(.+)$`, 'm')) || [])[1] || '')
			.split(',').map((s) => s.trim());
		const name = field('Package')[0];
		if (name !== 'bridgelab') throw new Error(`Package is ${name}`);
		for (const f of ['Replaces', 'Conflicts', 'Provides']) {
			if (!field(f).includes('bridge-lab')) throw new Error(`${f} does not name bridge-lab`);
		}
		return 'bridgelab; Replaces/Conflicts/Provides bridge-lab';
	});

	await r.check('section and priority set', () => {
		if (!/^\s*Section:\s*utils/m.test(control)) throw new Error('Section is not utils');
		if (!/^\s*Priority:\s*optional/m.test(control)) throw new Error('Priority is not optional');
		return 'utils / optional';
	});

	await r.check('binary, desktop entry and icons shipped', () => {
		for (const path of [
			'usr/bin/bridgelab',
			'usr/share/applications/bridgelab.desktop',
			'usr/share/icons/hicolor/128x128/apps/bridgelab.png',
		]) {
			if (!contents.includes(path)) throw new Error(`missing ${path}`);
		}
		return 'present';
	});

	// The licence and the third-party notices go with the app: beside the
	// binary's resources, where About's "See THIRD-PARTY-NOTICES.md" points,
	// and as package documentation. The notices must be the repository's
	// current file, not a stale copy.
	// Every licence text of the repository's LICENSES/, one by one: the
	// Mozilla root certificates' CDLA-Permissive-2.0 asks for its text to
	// come with the data.
	const licences = readdirSync(new URL('../../LICENSES/', import.meta.url)).sort();
	await r.check('licence and third-party notices shipped', () => {
		for (const path of [
			'usr/lib/bridgelab/LICENSE.txt',
			'usr/lib/bridgelab/THIRD-PARTY-NOTICES.md',
			...licences.map((name) => `usr/lib/bridgelab/LICENSES/${name}`),
			'usr/share/doc/bridgelab/copyright',
			'usr/share/doc/bridgelab/THIRD-PARTY-NOTICES.md',
			...licences.map((name) => `usr/share/doc/bridgelab/LICENSES/${name}`),
		]) {
			if (!new RegExp(`\\s(\\./)?${escapeRegExp(path)}$`, 'm').test(contents)) {
				throw new Error(`missing ${path}`);
			}
		}
		const shipped = execFileSync('sh', ['-c', 'dpkg-deb --fsys-tarfile "$1" | tar -xOf - --wildcards \'*usr/share/doc/bridgelab/THIRD-PARTY-NOTICES.md\'', 'sh', debPath], { encoding: 'utf8' });
		const current = readFileSync(new URL('../../THIRD-PARTY-NOTICES.md', import.meta.url), 'utf8');
		if (shipped !== current) throw new Error('THIRD-PARTY-NOTICES.md in the .deb differs from the repository\'s');
		return `LICENSE.txt, THIRD-PARTY-NOTICES.md and LICENSES/ (${licences.join(', ')}) in /usr/lib/bridgelab and /usr/share/doc/bridgelab`;
	});

	// The desktop entry claiming a MIME type is not enough on its own: without
	// a shared-mime-info definition nothing maps *.hl7 to that type, and
	// double-clicking a message never reaches the app.
	await r.check('MIME definition shipped for the .hl7 association', () => {
		if (!contents.includes('usr/share/mime/packages/')) {
			throw new Error('no /usr/share/mime/packages/ entry — .hl7 will not open BridgeLab');
		}
		return 'shared-mime-info definition present';
	});

	// ---- what installation actually put on this system ------------------
	const installed = existsSync('/usr/share/applications/bridgelab.desktop');
	if (!installed) {
		console.log('  (skipping installed-system checks: package is not installed)');
		return r;
	}

	await r.check('desktop entry declares the MIME type', () => {
		const d = readFileSync('/usr/share/applications/bridgelab.desktop', 'utf8');
		if (!/^MimeType=.*application\/hl7-v2/m.test(d)) throw new Error('MimeType missing');
		if (!/^Exec=bridgelab/m.test(d)) throw new Error('Exec is not bridgelab');
		return 'application/hl7-v2';
	});

	await r.check('third-party notices installed', () => {
		for (const path of [
			'/usr/lib/bridgelab/THIRD-PARTY-NOTICES.md',
			...licences.map((name) => `/usr/lib/bridgelab/LICENSES/${name}`),
			'/usr/share/doc/bridgelab/THIRD-PARTY-NOTICES.md',
			...licences.map((name) => `/usr/share/doc/bridgelab/LICENSES/${name}`),
		]) {
			if (!existsSync(path)) throw new Error(`missing ${path}`);
		}
		return '/usr/lib/bridgelab and /usr/share/doc/bridgelab';
	});

	await r.check('*.hl7 resolves to application/hl7-v2', () => {
		if (!existsSync('/usr/share/mime/globs')) throw new Error('no MIME database on this system');
		const globs = readFileSync('/usr/share/mime/globs', 'utf8');
		if (!globs.includes('application/hl7-v2:*.hl7')) {
			throw new Error('glob not registered — did the shared-mime-info trigger run?');
		}
		return 'application/hl7-v2:*.hl7';
	});

	await r.check('content detection recognises a message without an extension', () => {
		if (!existsSync('/usr/share/mime/magic')) throw new Error('no magic database');
		const magic = readFileSync('/usr/share/mime/magic');
		if (!magic.includes('hl7-v2') || !magic.includes('MSH|')) {
			throw new Error('MSH| magic rule not registered');
		}
		return 'MSH| magic registered';
	});

	return r;
}

if (import.meta.url === `file://${process.argv[1]}`) {
	const r = await packageSuite(process.argv[2]);
	process.exit(r.finish() ? 0 : 1);
}
