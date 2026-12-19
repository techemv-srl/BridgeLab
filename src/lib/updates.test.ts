import { describe, it, expect } from 'vitest';
import {
	isNewerVersion, startupCheckDue, shouldNotify, effectivePreference, needsFirstRunQuestion, CHECK_INTERVAL_MS,
	releasePageUrl, policyProblemKey, policyProblemDetail, RELEASES_PAGE,
} from './updates';

describe('isNewerVersion', () => {
	it('compares numerically per part', () => {
		expect(isNewerVersion('1.10.0', '1.9.9')).toBe(true);
		expect(isNewerVersion('1.7.0', '1.7.0')).toBe(false);
		expect(isNewerVersion('1.6.9', '1.7.0')).toBe(false);
		expect(isNewerVersion('2.0', '1.99.99')).toBe(true);
	});
	it('sees a major release as newer than every 1.x', () => {
		expect(isNewerVersion('2.0.0', '1.8.1')).toBe(true);
		expect(isNewerVersion('2.0.0', '1.8.0')).toBe(true);
		expect(isNewerVersion('v2.0.0', '1.8.9')).toBe(true);
		expect(isNewerVersion('1.8.1', '2.0.0')).toBe(false);
		expect(isNewerVersion('2.0.0', '2.0.0')).toBe(false);
	});
	it('sees a minor release as newer than the previous one', () => {
		expect(isNewerVersion('2.1.0', '2.0.0')).toBe(true);
		expect(isNewerVersion('2.0.0', '2.1.0')).toBe(false);
		expect(isNewerVersion('2.10.0', '2.9.0')).toBe(true);
		expect(isNewerVersion('2.2.0', '2.1.0')).toBe(true);
		expect(isNewerVersion('2.1.0', '2.2.0')).toBe(false);
	});
	it('does not compare as strings', () => {
		expect(isNewerVersion('1.10.0', '1.9.0')).toBe(true);
		expect(isNewerVersion('1.9.0', '1.10.0')).toBe(false);
		expect(isNewerVersion('2.0.10', '2.0.9')).toBe(true);
	});
	it('ignores a leading v', () => {
		expect(isNewerVersion('v1.8.0', '1.7.0')).toBe(true);
	});
});

describe('startupCheckDue', () => {
	const now = 1_800_000_000_000;
	it('is on by default and when never checked', () => {
		expect(startupCheckDue(null, null, now)).toBe(true);
		expect(startupCheckDue('true', '', now)).toBe(true);
	});
	it('is off only for an explicit "false"', () => {
		expect(startupCheckDue('false', null, now)).toBe(false);
	});
	it('runs at most once a day', () => {
		expect(startupCheckDue(null, String(now - 60_000), now)).toBe(false);
		expect(startupCheckDue(null, String(now - CHECK_INTERVAL_MS), now)).toBe(true);
	});
	it('treats garbage or a future timestamp as never checked', () => {
		expect(startupCheckDue(null, 'yesterday', now)).toBe(true);
		expect(startupCheckDue(null, String(now + 3_600_000), now)).toBe(true);
	});
});

describe('shouldNotify', () => {
	it('notifies only for a newer, not skipped version', () => {
		expect(shouldNotify('1.8.0', '1.7.0', null)).toBe(true);
		expect(shouldNotify('1.8.0', '1.7.0', '1.8.0')).toBe(false);
		expect(shouldNotify('1.9.0', '1.7.0', '1.8.0')).toBe(true);
		expect(shouldNotify('1.7.0', '1.7.0', null)).toBe(false);
		expect(shouldNotify('1.8.0', '', null)).toBe(false);
		expect(shouldNotify('2.0.0', '1.8.1', null)).toBe(true);
		expect(shouldNotify('1.10.0', '1.9.0', null)).toBe(true);
		expect(shouldNotify('2.0.0', '1.8.1', '2.0.0')).toBe(false);
	});
});

describe('effectivePreference', () => {
	const none = { disabled_by_policy: false, policy_source: null, installer_choice: null };
	it('lets a machine policy win over everything', () => {
		const policy = { ...none, disabled_by_policy: true, policy_source: '/etc/bridgelab/policy.json' };
		expect(effectivePreference(policy, 'true').value).toBe('false');
	});
	it('keeps the user choice over the installer choice', () => {
		expect(effectivePreference({ ...none, installer_choice: false }, 'true')).toEqual({ value: 'true', seedFromInstaller: false });
	});
	it('seeds from the installer the first time', () => {
		expect(effectivePreference({ ...none, installer_choice: false }, null)).toEqual({ value: 'false', seedFromInstaller: true });
	});
	it('falls back to the default (on) when nobody chose', () => {
		expect(effectivePreference(none, null)).toEqual({ value: null, seedFromInstaller: false });
		expect(effectivePreference(null, null).value).toBeNull();
	});
});

describe('needsFirstRunQuestion', () => {
	const none = { disabled_by_policy: false, policy_source: null, installer_choice: null };
	it('asks only when nobody has decided', () => {
		expect(needsFirstRunQuestion(none, null)).toBe(true);
		expect(needsFirstRunQuestion(null, null)).toBe(true);
	});
	it('does not ask after the user, the installer or a policy decided', () => {
		expect(needsFirstRunQuestion(none, 'true')).toBe(false);
		expect(needsFirstRunQuestion(none, 'false')).toBe(false);
		expect(needsFirstRunQuestion({ ...none, installer_choice: true }, null)).toBe(false);
		expect(needsFirstRunQuestion({ ...none, disabled_by_policy: true, policy_source: 'env' }, null)).toBe(false);
	});
});

describe('releasePageUrl', () => {
	it('keeps a page of the project releases', () => {
		const tag = 'https://github.com/techemv-srl/BridgeLab/releases/tag/v2.1.1';
		expect(releasePageUrl(tag)).toBe(tag);
		expect(releasePageUrl(RELEASES_PAGE)).toBe(RELEASES_PAGE);
		// Owner and repository names ignore case on GitHub.
		expect(releasePageUrl('https://github.com/TECHEMV-SRL/BridgeLab/releases/tag/v3.0.0'))
			.toBe('https://github.com/TECHEMV-SRL/BridgeLab/releases/tag/v3.0.0');
	});
	it('opens the releases page for any other address', () => {
		for (const url of [
			'https://downloads.evil.example/BridgeLab_2.1.1_x64-setup.exe',
			'http://github.com/techemv-srl/BridgeLab/releases/tag/v2.1.1',
			'https://github.com.evil.example/techemv-srl/BridgeLab/releases',
			'https://github.com@evil.example/techemv-srl/BridgeLab/releases',
			'https://user:pw@github.com/techemv-srl/BridgeLab/releases',
			'https://github.com:8443/techemv-srl/BridgeLab/releases',
			'https://github.com/someone/BridgeLab/releases/tag/v2.1.1',
			'https://github.com/techemv-srl/BridgeLab/releases-evil',
			'https://github.com/techemv-srl/BridgeLab/releases/../../evil/repo/releases',
			'https://github.com/techemv-srl/BridgeLab/archive/main.zip',
			'file:///etc/passwd',
			'not a url',
			'',
		]) {
			expect(releasePageUrl(url), url).toBe(RELEASES_PAGE);
		}
		expect(releasePageUrl(undefined)).toBe(RELEASES_PAGE);
		expect(releasePageUrl(42)).toBe(RELEASES_PAGE);
	});
});

describe('policyProblemKey', () => {
	it('names one sentence per kind of ignored policy file', () => {
		expect(policyProblemKey('invalid_json')).toBe('settings.policyInvalidJson');
		expect(policyProblemKey('unreadable')).toBe('settings.policyUnreadable');
		expect(policyProblemKey('untrusted_owner')).toBe('settings.policyUntrusted');
		expect(policyProblemKey('untrusted_permissions')).toBe('settings.policyUntrustedPermissions');
	});
});

describe('policyProblemDetail', () => {
	it('words a reason BridgeLab knows in the user\'s language', async () => {
		const { setLocale, t } = await import('#lib/i18n/index.ts');
		setLocale('it');
		const detail = policyProblemDetail(
			{ path: 'C:\\ProgramData\\BridgeLab\\policy.json', kind: 'untrusted_permissions', detail: 'PC\\alice can change …', detail_key: 'writableFile', detail_args: { who: 'PC\\alice', path: 'C:\\ProgramData\\BridgeLab\\policy.json' } },
			(k, p) => t(k, p),
		);
		expect(detail).toContain('PC\\alice può modificare');
		setLocale('en');
	});
	it('shows the parser\'s or the system\'s words as they are', () => {
		expect(policyProblemDetail({ path: 'p', kind: 'invalid_json', detail: 'trailing comma at line 2' }, () => 'x')).toBe('trailing comma at line 2');
	});
});
