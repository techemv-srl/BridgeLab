<script lang="ts">
	import {
		activateLicense, activateLicenseOnline, deactivateLicense, getHardwareIdInfo,
		isActivationCode, looksLikeActivationCode, type LicenseStatus, type HardwareIdInfo,
	} from '#lib/ipc/licensing.ts';
	import { t, subscribeLocale, getLocale } from '#lib/i18n/index.ts';
	import { openPricing } from '#lib/licensing/pricing.ts';
	import { featureName } from '#lib/licensing/feature-names.ts';
	import { activationNetworkError } from '#lib/licensing/activation-errors.ts';

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }
	function feature(tag: string): string { void localeVersion; return featureName(tag); }

	interface Props {
		currentStatus: LicenseStatus;
		onClose: () => void;
		onStatusChange: (status: LicenseStatus) => void;
	}

	let { currentStatus, onClose, onStatusChange }: Props = $props();

	function fmtDate(rfc3339: string): string {
		// Format with the app's selected UI language, not the host locale
		// (a French UI on an en-US machine must not show month/day dates);
		// reading localeVersion re-renders the date on language switch.
		void localeVersion;
		const d = new Date(rfc3339);
		return isNaN(d.getTime()) ? rfc3339 : d.toLocaleDateString(getLocale());
	}

	let licenseKey = $state('');
	let hardwareId = $state('');
	/** Set when the ID is the host-and-user fallback, which may change. */
	let hardwareIdInfo = $state<HardwareIdInfo | null>(null);
	let error = $state('');
	let activating = $state(false);
	let activatingOnline = $state(false);
	let offlineDetails = $state<HTMLDetailsElement | null>(null);

	// Instant hint: is the input an online activation code? (The Rust-side
	// check is authoritative and re-run on submit.)
	let inputIsCode = $derived(looksLikeActivationCode(licenseKey));

	// Live-decode the pasted key to preview licensee + email.
	// Activation codes are not Base64 payloads — guard first so they never throw.
	let keyPreview = $derived.by<{ licensee: string; email: string; type: string; features: string[] } | null>(() => {
		try {
			const trimmed = licenseKey.trim();
			if (!trimmed || trimmed.length < 20) return null;
			if (looksLikeActivationCode(trimmed)) return null;
			const json = atob(trimmed);
			const parsed = JSON.parse(json);
			const p = parsed.payload;
			if (p && p.licensee) {
				return {
					licensee: p.licensee,
					email: p.email || '',
					type: (p.license_type || '').replace('_', ' '),
					features: p.features || [],
				};
			}
		} catch { /* not valid Base64/JSON yet */ }
		return null;
	});

	let loaded = false;
	$effect(() => {
		if (loaded || typeof window === 'undefined') return;
		loaded = true;
		getHardwareIdInfo().then(info => { hardwareId = info.id; hardwareIdInfo = info; }).catch(() => {});
	});

	// Steal focus from Monaco when the dialog mounts. Without this the
	// editor below keeps keyboard focus, so Ctrl+V on the licence textarea
	// pastes into the active message tab instead of the licence input.
	//
	// .focus() alone wasn't enough on Windows when Monaco had a tab open:
	// Monaco installs global keyboard handlers that intercept Ctrl+V before
	// the textarea sees it. Explicitly blur the current activeElement first,
	// then steal focus on the next animation frame so the dialog overlay
	// is painted before we move keyboard control.
	let keyTextarea = $state<HTMLTextAreaElement | null>(null);
	$effect(() => {
		if (keyTextarea) {
			if (document.activeElement instanceof HTMLElement
			    && document.activeElement !== keyTextarea) {
				document.activeElement.blur();
			}
			requestAnimationFrame(() => keyTextarea?.focus());
		}
	});

	async function pasteFromClipboard() {
		try {
			const text = await navigator.clipboard.readText();
			licenseKey = text;
			error = '';
			// Refocus the textarea so Enter/edit keystrokes go to it
			keyTextarea?.focus();
		} catch (e) {
			error = tr('activation.clipboardFailed', { error: String(e) });
		}
	}

	async function handleActivate() {
		if (!licenseKey.trim()) {
			error = tr('act.key') + ' is required';
			return;
		}
		error = '';
		activating = true;
		try {
			// The Rust-side detection decides the path: activation codes go
			// online, everything else is the legacy offline signed key.
			let online = false;
			try { online = await isActivationCode(licenseKey); }
			catch { online = looksLikeActivationCode(licenseKey); }

			let status: LicenseStatus;
			if (online) {
				activatingOnline = true;
				status = await activateLicenseOnline(licenseKey.trim());
			} else {
				// Licensee and email are embedded in the signed key payload;
				// we pass empty strings since the backend extracts them from the key.
				status = await activateLicense(licenseKey.trim(), '', '');
			}
			if (status.is_valid) {
				onStatusChange(status);
				onClose();
			} else {
				error = status.message;
			}
		} catch (e) {
			const msg = String(e);
			const network = activationNetworkError(msg, tr);
			if (network) {
				// No answer from the license server (unreachable, or its
				// certificate refused): a localized message pointing at the
				// offline-key flow, with the disclosure opened so the
				// Hardware ID is immediately visible.
				error = network;
				if (offlineDetails) offlineDetails.open = true;
			} else {
				error = msg;
			}
		}
		activating = false;
		activatingOnline = false;
	}

	// One-click renewal pickup: re-activate with the stored code (the seat
	// is reused, never consumed twice) and show the new expiry in place.
	let refreshing = $state(false);
	async function handleRefresh() {
		if (!currentStatus.activation_code) return;
		error = '';
		refreshing = true;
		try {
			const status = await activateLicenseOnline(currentStatus.activation_code);
			onStatusChange(status);
		} catch (e) {
			const msg = String(e);
			error = activationNetworkError(msg, tr) ?? msg;
		}
		refreshing = false;
	}

	async function handleDeactivate() {
		try {
			const status = await deactivateLicense();
			onStatusChange(status);
		} catch (e) {
			error = String(e);
		}
	}

	// A license file is installed, in force or not. Deactivate is offered for
	// an expired license, one for another machine or one that no longer
	// verifies too: it frees the seat and is the way back to the trial or to
	// Community.
	let isActive = $derived(
		!!currentStatus.has_license ||
		currentStatus.license_type === 'professional' ||
		currentStatus.license_type === 'enterprise'
	);
</script>

<div class="activation-dialog">
	<div class="dialog-header">
		<span>{tr('act.title')}</span>
		<button class="close-btn" onclick={onClose}>&times;</button>
	</div>

	<div class="dialog-body">
		<!-- Current status -->
		<div class="status-section">
			<div class="status-label">{tr('act.currentStatus')}</div>
			<div class="status-value" class:valid={currentStatus.is_valid} class:invalid={!currentStatus.is_valid}>
				{tr('act.type.' + currentStatus.license_type).toUpperCase()}
				{#if currentStatus.days_remaining !== null}
					- {tr(currentStatus.days_remaining === 1 ? 'act.dayRemaining' : 'act.daysRemaining', { days: currentStatus.days_remaining })}
				{/if}
			</div>
			{#if currentStatus.licensee}
				<div class="status-detail">{currentStatus.licensee}</div>
			{/if}
			{#if currentStatus.email}
				<div class="status-detail">{currentStatus.email}</div>
			{/if}
			{#if currentStatus.expires_at}
				<div class="status-detail">{tr('act.expiresOn', { date: fmtDate(currentStatus.expires_at) })}</div>
			{/if}
			{#if currentStatus.activation_code}
				<div class="status-detail activated-with">{tr('act.activatedWith', { code: currentStatus.activation_code })}</div>
			{/if}
		</div>

		{#if isActive}
			<!-- Active license info -->
			<div class="active-section">
				<div class="feature-list">
					<div class="status-label">{tr('act.features')}</div>
					{#each currentStatus.features as tag}
						<span class="feature-tag" title={tag}>{feature(tag)}</span>
					{/each}
				</div>
				{#if error}
					<div class="error-msg">{error}</div>
				{/if}
				<div class="active-actions">
					{#if currentStatus.activation_code}
						<button class="btn btn-primary" onclick={handleRefresh} disabled={refreshing}>
							{refreshing ? tr('act.refreshing') : tr('act.refreshLicense')}
						</button>
					{/if}
					<button class="btn btn-danger" onclick={handleDeactivate}>
						{currentStatus.activation_code ? tr('act.deactivateOnline') : tr('act.deactivate')}
					</button>
				</div>
			</div>
			<!-- Hardware ID (support requests, offline re-issues) -->
			<div class="hw-section">
				<div class="status-label">{tr('act.hardwareId')}</div>
				<div class="hw-id">{hardwareId || '...'}</div>
				{#if hardwareIdInfo?.fallback}
					<div class="hw-hint hw-fallback">{tr('act.hwFallback', { sources: hardwareIdInfo.sources.join(', ') })}</div>
				{/if}
			</div>
		{:else}
			{#if currentStatus.activation_code}
				<!-- Expired online license: one-click renewal pickup with the
				     stored code, no manual re-entry needed. -->
				<div class="renew-hint">
					<span>{tr('act.renewHint')}</span>
					<button class="btn btn-primary" onclick={handleRefresh} disabled={refreshing}>
						{refreshing ? tr('act.refreshing') : tr('act.refreshLicense')}
					</button>
				</div>
			{/if}
			<!-- Activation form: one input for both code and offline key -->
			<div class="form-section">
				<div class="status-label">{tr('act.activate')}</div>
				<div class="online-hint">{tr('act.onlineHint')}</div>
				<div class="form-row key-row">
					<label for="act-key">{tr('act.key')}</label>
					<button class="btn btn-paste" onclick={pasteFromClipboard} title={tr('act.pasteFromClipboard')}>
						📋 {tr('act.paste')}
					</button>
					<textarea id="act-key" bind:value={licenseKey}
						bind:this={keyTextarea}
						placeholder={tr('act.keyPlaceholder')}
						rows="4"
						class="input-full key-input"></textarea>
				</div>

				{#if inputIsCode}
					<div class="key-hint code-hint">{tr('act.codeDetected')}</div>
				{/if}

				{#if keyPreview}
					<div class="key-preview">
						<div class="preview-row">
							<label>{tr('act.nameCompany')}</label>
							<input type="text" value={keyPreview.licensee} readonly class="input-full readonly" />
						</div>
						<div class="preview-row">
							<label>{tr('act.email')}</label>
							<input type="text" value={keyPreview.email} readonly class="input-full readonly" />
						</div>
						<div class="preview-row">
							<label>{tr('act.features')}</label>
							<div class="preview-features">
								{#each keyPreview.features as feat}
									<span class="feature-tag" title={feat}>{feature(feat)}</span>
								{/each}
							</div>
						</div>
					</div>
				{/if}

				{#if error}
					<div class="error-msg">{error}</div>
				{/if}

				<button class="btn btn-primary" onclick={handleActivate} disabled={activating}>
					{activatingOnline ? tr('act.activatingOnline') : activating ? tr('act.activating') : tr('activate')}
				</button>
			</div>

			<!-- Offline key path: hardware ID + contact, collapsed by default -->
			<details class="offline-help" bind:this={offlineDetails}>
				<summary>{tr('act.offlineKeyHelp')}</summary>
				<div class="hw-section">
					<div class="contact-prompt">
						{tr('act.contactPrompt')}
						<a href="mailto:info@techemv.it">info@techemv.it</a>
					</div>
					<div class="status-label">{tr('act.hardwareId')}</div>
					<div class="hw-id">{hardwareId || '...'}</div>
					<div class="hw-hint">{tr('act.hwHint')}</div>
					{#if hardwareIdInfo?.fallback}
						<div class="hw-hint hw-fallback">{tr('act.hwFallback', { sources: hardwareIdInfo.sources.join(', ') })}</div>
					{/if}
				</div>
			</details>

			<div class="license-types">
				<div class="status-label">{tr('act.licenseTypes')}</div>
				<div class="type-grid">
					<div class="type-card">
						<div class="type-name">Community</div>
						<div class="type-desc">{tr('act.communityDesc')}</div>
						<div class="type-price">{tr('act.free')}</div>
					</div>
					<div class="type-card highlight">
						<div class="type-name">Professional</div>
						<div class="type-desc">{tr('act.proDesc')}</div>
						<button class="type-buy" onclick={() => openPricing('activation')}>{tr('act.seePrices')}</button>
					</div>
					<div class="type-card">
						<div class="type-name">Enterprise</div>
						<div class="type-desc">{tr('act.entDesc')}</div>
						<button class="type-buy" onclick={() => openPricing('activation')}>{tr('act.seePrices')}</button>
					</div>
				</div>
				<div class="contact-info">
					{tr('act.buyHint')}
					<button class="link-btn" onclick={() => openPricing('activation')}>{tr('act.buyOnline')}</button>
					&middot; info@techemv.it
				</div>
			</div>
		{/if}
	</div>
</div>

<style>
	.activation-dialog { display: flex; flex-direction: column; max-height: 80vh; }
	.dialog-header { display: flex; justify-content: space-between; align-items: center; padding: 12px 16px; border-bottom: 1px solid var(--color-border); font-weight: 700; font-size: 14px; }
	.close-btn { background: none; border: none; color: var(--color-text-secondary); cursor: pointer; font-size: 20px; }
	.dialog-body { flex: 1; overflow-y: auto; padding: 16px; display: flex; flex-direction: column; gap: 16px; }

	.status-label { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.5px; color: var(--color-text-secondary); margin-bottom: 4px; }
	.status-value { font-size: 14px; font-weight: 700; }
	.status-value.valid { color: var(--color-success); }
	.status-value.invalid { color: var(--color-error); }
	.status-detail { font-size: 12px; color: var(--color-text-secondary); }

	.hw-id { font-family: 'JetBrains Mono', monospace; font-size: 11px; color: var(--color-text-secondary); background: var(--color-bg-tertiary); padding: 6px 10px; border-radius: 3px; user-select: all; }
	.hw-hint { font-size: 10px; color: var(--color-text-secondary); margin-top: 4px; font-style: italic; }
	.hw-fallback { color: var(--color-warning); font-style: normal; }

	.feature-list { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 12px; }
	.feature-tag { padding: 2px 8px; background: var(--color-accent); color: var(--color-bg-primary); border-radius: 10px; font-size: 10px; font-weight: 600; }

	.form-row { display: flex; flex-direction: column; gap: 3px; margin-bottom: 8px; }
	.form-row label { font-size: 11px; color: var(--color-text-secondary); }
	.input-full { width: 100%; padding: 6px 8px; border: 1px solid var(--color-border); border-radius: 4px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-family: 'JetBrains Mono', monospace; font-size: 12px; }
	.key-input { resize: vertical; min-height: 80px; line-height: 1.4; }
	.key-row { flex-wrap: wrap; gap: 6px; }
	.key-row .key-input { flex-basis: 100%; }
	.btn-paste {
		padding: 4px 10px;
		background: var(--color-accent, #89b4fa);
		color: var(--color-bg-primary, #11111b);
		border: 1px solid var(--color-accent, #89b4fa);
		border-radius: 4px;
		font-size: 11px;
		font-weight: 600;
		cursor: pointer;
	}
	.btn-paste:hover { filter: brightness(1.1); }
	.key-hint { font-size: 10px; color: var(--color-text-secondary); font-style: italic; }

	.key-preview { display: flex; flex-direction: column; gap: 6px; padding: 10px; background: var(--color-bg-tertiary); border-radius: 6px; border: 1px solid var(--color-border); }
	.preview-row { display: flex; flex-direction: column; gap: 2px; }
	.preview-row label { font-size: 10px; color: var(--color-text-secondary); font-weight: 600; text-transform: uppercase; letter-spacing: 0.3px; }
	.readonly { opacity: 0.85; cursor: default; background: var(--color-bg-primary); border-color: transparent; }
	.preview-features { display: flex; flex-wrap: wrap; gap: 4px; }

	.error-msg { padding: 6px 10px; background: var(--color-error); color: white; border-radius: 4px; font-size: 11px; margin-bottom: 8px; }

	.btn { padding: 6px 16px; border: 1px solid var(--color-border); border-radius: 4px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 12px; font-family: inherit; cursor: pointer; }
	.btn:disabled { opacity: 0.5; cursor: not-allowed; }
	.btn-primary { background: var(--color-accent); color: var(--color-bg-primary); border-color: var(--color-accent); }
	.btn-danger { background: var(--color-error); color: white; border-color: var(--color-error); }

	.type-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
	.type-card { padding: 10px; border: 1px solid var(--color-border); border-radius: 6px; text-align: center; }
	.type-card.highlight { border-color: var(--color-accent); background: var(--color-bg-tertiary); }
	.type-name { font-weight: 700; font-size: 13px; margin-bottom: 4px; }
	.type-desc { font-size: 10px; color: var(--color-text-secondary); margin-bottom: 6px; }
	.type-price { font-size: 12px; font-weight: 700; color: var(--color-accent); }

	.contact-prompt {
		padding: 10px 14px;
		background: var(--color-bg-tertiary);
		border-radius: 6px;
		border-left: 3px solid var(--color-accent);
		font-size: 12px;
		color: var(--color-text-primary);
		line-height: 1.5;
	}
	.contact-prompt a { color: var(--color-accent); font-weight: 600; }
	.contact-info { text-align: center; font-size: 11px; color: var(--color-text-secondary); margin-top: 12px; }
	.type-buy { margin-top: 6px; padding: 3px 10px; font-size: 11px; font-weight: 700; font-family: inherit; color: var(--color-bg-primary); background: var(--color-accent); border: none; border-radius: 4px; cursor: pointer; }
	.type-buy:hover { filter: brightness(1.1); }
	.link-btn { background: none; border: none; padding: 0; font: inherit; color: var(--color-accent); cursor: pointer; text-decoration: underline; }

	.online-hint { font-size: 11px; color: var(--color-text-secondary); margin-bottom: 6px; }
	.code-hint { color: var(--color-success); font-style: normal; margin-bottom: 8px; }
	.activated-with { font-family: 'JetBrains Mono', monospace; font-size: 11px; }
	.active-actions { display: flex; gap: 8px; flex-wrap: wrap; }
	.renew-hint {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: wrap;
		padding: 10px 14px;
		background: var(--color-bg-tertiary);
		border-radius: 6px;
		border-left: 3px solid var(--color-accent);
		font-size: 12px;
	}

	.offline-help summary {
		cursor: pointer;
		font-size: 11px;
		color: var(--color-text-secondary);
		user-select: none;
	}
	.offline-help summary:hover { color: var(--color-accent); }
	.offline-help .hw-section { margin-top: 8px; display: flex; flex-direction: column; gap: 6px; }
</style>
