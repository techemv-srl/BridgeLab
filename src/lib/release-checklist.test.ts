import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(__dirname, '../..');

/** Every crate version in the repository's lockfiles, by crate name. */
function lockedVersions(): Map<string, string[]> {
	const locks = ['src-tauri', ...fs.readdirSync(path.join(root, 'tools')).map((d) => path.join('tools', d))]
		.map((d) => path.join(root, d, 'Cargo.lock'))
		.filter((f) => fs.existsSync(f));
	const versions = new Map<string, string[]>();
	for (const lock of locks) {
		for (const m of fs.readFileSync(lock, 'utf8').matchAll(/^name = "([^"]+)"\nversion = "([^"]+)"/gm)) {
			versions.set(m[1], [...(versions.get(m[1]) ?? []), m[2]]);
		}
	}
	return versions;
}

describe('README release checklist', () => {
	it('names as advisories with no fix only crates a lockfile still holds, at that version', () => {
		const readme = fs.readFileSync(path.join(root, 'README.md'), 'utf8');
		const start = readme.indexOf('- **Dependency advisories**');
		expect(start).toBeGreaterThan(0);
		const item = readme.slice(start, readme.indexOf('\n- **', start + 1));
		const named = [...item.matchAll(/`([a-z0-9_-]+)` (\d+(?:\.\d+)*)/g)];
		expect(named.length).toBeGreaterThan(0);
		const versions = lockedVersions();
		expect(versions.size).toBeGreaterThan(100);
		for (const [, crate, version] of named) {
			const held = versions.get(crate) ?? [];
			expect(held.some((v) => v === version || v.startsWith(`${version}.`)), `${crate} ${version}: locked ${held.join(', ') || 'nowhere'}`).toBe(true);
		}
	});
});
