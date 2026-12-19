import { describe, it, expect, beforeEach, vi } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

vi.mock('#lib/ipc/parser.ts', () => ({
	fileStat: vi.fn(async () => null),
	allowSaveWithExtension: vi.fn(async (picked: string, ext: string) => `${picked}.${ext}`),
	checkExportTarget: vi.fn(async () => undefined),
}));

vi.mock('@tauri-apps/plugin-fs', () => ({
	writeTextFile: vi.fn(async () => undefined),
}));

import { allowSaveWithExtension, checkExportTarget, fileStat } from '#lib/ipc/parser.ts';
import { writeTextFile } from '@tauri-apps/plugin-fs';
import { dialogStore } from '#lib/stores/dialog.svelte.ts';
import { saveTarget, writeExportText } from './save-target';

beforeEach(() => {
	vi.restoreAllMocks();
	vi.mocked(fileStat).mockReset().mockResolvedValue(null);
	vi.mocked(allowSaveWithExtension).mockReset().mockImplementation(async (picked, ext) => `${picked}.${ext}`);
	vi.mocked(checkExportTarget).mockReset().mockResolvedValue(undefined);
	vi.mocked(writeTextFile).mockReset().mockResolvedValue(undefined);
});

describe('saveTarget', () => {
	it('asks the backend to allow the name with the extension the Linux dialog left out', async () => {
		// The dialog only let the frontend write "/home/u/report": without
		// the grant, writeTextFile refused "/home/u/report.json".
		expect(await saveTarget('/home/u/report', 'json')).toBe('/home/u/report.json');
		expect(allowSaveWithExtension).toHaveBeenCalledWith('/home/u/report', 'json');
		expect(await saveTarget('/tmp/out', 'csv')).toBe('/tmp/out.csv');
		expect(allowSaveWithExtension).toHaveBeenLastCalledWith('/tmp/out', 'csv');
	});

	it('uses the path the backend allowed', async () => {
		vi.mocked(allowSaveWithExtension).mockResolvedValue('/real/report.xsd');
		expect(await saveTarget('/home/u/report', 'xsd')).toBe('/real/report.xsd');
	});

	it('needs no grant when the name already has the extension', async () => {
		expect(await saveTarget('/home/u/report.json', 'json')).toBe('/home/u/report.json');
		expect(allowSaveWithExtension).not.toHaveBeenCalled();
	});

	it('needs no grant when the backend writes the file (test-case pack)', async () => {
		expect(await saveTarget('/p/cases', 'bltests.json', { alsoAccept: ['json'], backendWrites: true })).toBe('/p/cases.bltests.json');
		expect(await saveTarget('/p/cases.json', 'bltests.json', { alsoAccept: ['json'], backendWrites: true })).toBe('/p/cases.json');
		expect(allowSaveWithExtension).not.toHaveBeenCalled();
	});

	it('asks before replacing an existing file, and grants nothing when declined', async () => {
		vi.mocked(fileStat).mockResolvedValue({ modified_ms: 1, size: 2 });
		const confirm = vi.spyOn(dialogStore, 'confirm').mockResolvedValue(false);
		expect(await saveTarget('/home/u/report', 'json')).toBeNull();
		expect(confirm).toHaveBeenCalledOnce();
		expect(allowSaveWithExtension).not.toHaveBeenCalled();

		confirm.mockResolvedValue(true);
		expect(await saveTarget('/home/u/report', 'json')).toBe('/home/u/report.json');
	});

	it('rejects when the backend refuses, so the caller shows why', async () => {
		vi.mocked(allowSaveWithExtension).mockRejectedValue('File error: /home/u/report already exists');
		await expect(saveTarget('/home/u/report', 'json')).rejects.toMatch('already exists');
	});
});

describe('writeExportText', () => {
	it('writes the export once the backend found a file or a new name there', async () => {
		await writeExportText('/home/u/report.json', '{}');
		expect(checkExportTarget).toHaveBeenCalledWith('/home/u/report.json');
		expect(writeTextFile).toHaveBeenCalledWith('/home/u/report.json', '{}');
	});

	it('writes nothing onto a named pipe, a device or a folder, and rejects with why', async () => {
		// The fs plugin opened a named pipe and waited for a reader, then
		// wrote the export into it; /dev/null took it without a word.
		vi.mocked(checkExportTarget).mockRejectedValue('File error: not a regular file: /tmp/fifo.csv');
		await expect(writeExportText('/tmp/fifo.csv', 'a,b')).rejects.toMatch('not a regular file');
		expect(writeTextFile).not.toHaveBeenCalled();
	});

	it('is the only way the frontend writes a file through the fs plugin', () => {
		// Export JSON / CSV, the conversion report, the XSD dialog and the
		// batch CSV each called writeTextFile on the path they were given.
		const sources = (dir: string): string[] =>
			fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
				const p = path.join(dir, e.name);
				if (e.isDirectory()) return sources(p);
				return /\.(svelte|ts)$/.test(p) && !p.endsWith('.test.ts') ? [p] : [];
			});
		const root = path.resolve(__dirname, '..');
		const writers = sources(root)
			.filter((f) => /@tauri-apps\/plugin-fs/.test(fs.readFileSync(f, 'utf8')))
			.map((f) => path.relative(root, f).split(path.sep).join('/'));
		expect(writers).toEqual(['lib/save-target.ts']);
	});
});
