import { describe, it, expect, afterEach } from 'vitest';
import { parsePackageLimit, describeInstallError, describeNotLoaded } from './fhirPackages';
import { parseUpgradeError } from './licensing';
import { setLocale, getLocale, t } from '#lib/i18n/index.ts';

// The errors as the backend writes them.
const BYTES =
	'FHIR_PACKAGE_LIMIT:bytes:32: The package was not installed: the definitions kept from it come to more than 32 MB (published packages come to a few MB)';
const ITEMS =
	'FHIR_PACKAGE_LIMIT:items:500000: The package was not installed: the definitions kept from it hold more than 500000 elements';
const TEXT =
	'FHIR_PACKAGE_LIMIT:text:4:url: The package was not installed: one of its texts (url) is 63 MB, and none over 4 KB is kept (package/sd-0.json)';
const META = 'FHIR_PACKAGE_LIMIT:text:4:package.json name: The package was not installed: one of its texts (package.json name) is 5 KB';
const DEFINITIONS =
	'FHIR_PACKAGE_LIMIT:definitions:50000: The package was not installed: it holds more than 50000 StructureDefinitions (published packages hold a few thousand at most)';
const FIXED =
	'FHIR_PACKAGE_LIMIT:fixed:64:element.pattern: The package was not installed: one of its fixed values or patterns (element.pattern) is 65539 bytes, and none over 64 KB is kept (package/F.json)';

describe('package limits', () => {
	afterEach(() => setLocale('en'));

	it('reads the limit an install was refused for', () => {
		expect(parsePackageLimit(BYTES)).toEqual({ kind: 'bytes', limit: 32 });
		expect(parsePackageLimit(ITEMS)).toEqual({ kind: 'items', limit: 500000 });
		expect(parsePackageLimit(TEXT)).toEqual({ kind: 'text', limit: 4, field: 'url' });
		expect(parsePackageLimit(META)).toEqual({ kind: 'text', limit: 4, field: 'package.json name' });
		expect(parsePackageLimit(FIXED)).toEqual({ kind: 'fixed', limit: 64, field: 'element.pattern' });
		expect(parsePackageLimit(DEFINITIONS)).toEqual({ kind: 'definitions', limit: 50000 });
		expect(parsePackageLimit('Corrupt archive entry: unexpected end of file')).toBeNull();
		expect(parsePackageLimit('x FHIR_PACKAGE_LIMIT:bytes:32: not at the start')).toBeNull();
	});

	it('says why a package was refused in the interface language', () => {
		expect(describeInstallError(BYTES, t, parseUpgradeError)).toBe(
			'The package was not installed: the definitions BridgeLab keeps from it take more than 32 MB (published packages take a few MB).',
		);
		setLocale('it');
		expect(describeInstallError(ITEMS, t, parseUpgradeError, getLocale())).toContain('più di 500.000 elementi');
		setLocale('de');
		expect(describeInstallError(TEXT, t, parseUpgradeError, getLocale())).toBe(
			'Das Paket wurde nicht installiert: einer seiner Texte (url) ist länger als 4 KB (kein veröffentlichtes Paket hat einen über 1 KB).',
		);
		setLocale('fr');
		expect(describeInstallError(BYTES, t, parseUpgradeError, getLocale())).toContain('plus de 32 Mo');
		expect(describeInstallError(DEFINITIONS, t, parseUpgradeError, getLocale())).toBe(
			"Le package n'a pas été installé : il contient plus de 50\u202f000 StructureDefinitions (les packages publiés en contiennent quelques milliers au plus).",
		);
		setLocale('it');
		expect(describeInstallError(FIXED, t, parseUpgradeError, getLocale())).toBe(
			'Il package non è stato installato: uno dei suoi valori fissi o pattern (element.pattern) supera 64 KB (nessun package pubblicato ne ha oltre 1 KB).',
		);
	});

	it('leaves other errors as they came, and still offers the upgrade', () => {
		expect(describeInstallError('Corrupt archive entry: x', t, parseUpgradeError)).toBe('Corrupt archive entry: x');
		expect(describeInstallError('UPGRADE_REQUIRED:fhir_profile_validation:pro: needs Pro', t, parseUpgradeError)).toBe(
			t('upgrade.required', { tier: 'pro' }),
		);
	});

	it('names a distilled package left out of the load', () => {
		setLocale('es');
		const text = describeNotLoaded({ file: 'evil#1.0.json', kind: 'bytes', limit: 32, field: null }, t, getLocale());
		expect(text).toContain('evil#1.0.json');
		expect(text).toContain('más de 32 MB');
		setLocale('en');
		expect(describeNotLoaded({ file: 'f#1.0.json', kind: 'fixed', limit: 64, field: 'element.fixed' }, t)).toBe(
			'f#1.0.json in the packages folder was not loaded: one of its fixed values or patterns (element.fixed) is larger than 64 KB (published packages have none over 1 KB). Install the package again, or delete the file.',
		);
	});

	it('every limit has its strings in every language', () => {
		for (const locale of ['en', 'it', 'es', 'de', 'fr'] as const) {
			setLocale(locale);
			for (const key of [
				'fhirPackages.notInstalled',
				'fhirPackages.notLoaded',
				'fhirPackages.limit.bytes',
				'fhirPackages.limit.definitions',
				'fhirPackages.limit.items',
				'fhirPackages.limit.text',
				'fhirPackages.limit.fixed',
			]) {
				const text = t(key, { limit: 1, field: 'url', file: 'f', reason: 'r' });
				expect(text, `${locale} ${key}`).not.toBe(key);
				expect(text, `${locale} ${key}`).not.toMatch(/\{\w+\}/);
			}
		}
	});
});
