<script lang="ts">
	import { t, subscribeLocale, setLocale, getLocale, type Locale } from '#lib/i18n/index.ts';
	import { getPreference, setPreference } from '#lib/ipc/database.ts';
	import { PREF_STARTUP_CHECK, getUpdatePolicy, effectivePreference, policyProblemDetail, policyProblemKey, type PolicyProblem } from '#lib/updates.ts';
	import {
		listPlugins, reloadPlugins, setPluginEnabled, pluginStateProblem,
		openPluginsFolder, getPluginsDir, type PluginInfo,
	} from '#lib/ipc/plugins.ts';
	import {
		checkLicense, getHardwareIdInfo, deactivateLicense, getAvailableFeatures, parseUpgradeError,
		getTelemetrySettings, setTelemetryEnabled, sendTelemetryNow, getTelemetryPreview,
		type LicenseStatus, type TelemetrySettings, type HardwareIdInfo,
	} from '#lib/ipc/licensing.ts';
	import ShortcutsEditor from '#lib/components/layout/ShortcutsEditor.svelte';
	import { clampSetting } from '#lib/settings-limits.ts';
	import { displayKeys } from '#lib/stores/shortcuts.svelte.ts';
	import { featureName } from '#lib/licensing/feature-names.ts';
	import { pluginError, pluginWarnings } from '#lib/plugin-notices.ts';
	import {
		DEFAULT_CONVERT_SETTINGS, convertPreferences, loadConvertSettings, localZone, parseOffset, type ConvertSettings,
	} from '#lib/convert/settings.ts';

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }
	function feature(tag: string): string { void localeVersion; return featureName(tag); }
	// A pack's problems in the user's language (the backend's are English).
	function errorOf(p: PluginInfo): string { void localeVersion; return pluginError(p) ?? ''; }
	function warningsOf(p: PluginInfo): string[] { void localeVersion; return pluginWarnings(p); }
	function fmtDate(rfc3339: string): string {
		// App-selected locale, reactive to language switches (see tr()).
		void localeVersion;
		const d = new Date(rfc3339);
		return isNaN(d.getTime()) ? rfc3339 : d.toLocaleDateString(getLocale());
	}

	interface Props {
		theme: string;
		onClose: () => void;
		onThemeChange: (theme: string) => void;
		onShowActivation?: () => void;
		/** Keeps the host's session-autosave gate in sync — without this the
		 *  shell keeps (or stops) autosaving based on the stale startup value. */
		onRestoreSessionChange?: (enabled: boolean) => void;
		/** Fired after editor preferences are persisted so the host reloads
		 *  them into Monaco (live, no tab reopen needed). */
		onEditorOptionsChange?: () => void;
		/** Section to open on (e.g. 'shortcuts' from Help → Keyboard Shortcuts). */
		initialSection?: string;
	}

	let { theme, onClose, onThemeChange, onShowActivation, onRestoreSessionChange, onEditorOptionsChange, initialSection }: Props = $props();

	// svelte-ignore state_referenced_locally
	let activeSection = $state(initialSection ?? 'editor');

	// Editor settings
	let fontSize = $state(13);
	let fontFamily = $state("'JetBrains Mono', 'Fira Code', 'Consolas', monospace");
	let wordWrap = $state('on');
	let minimap = $state(true);
	let lineNumbers = $state(true);
	let tabSize = $state(4);
	let smoothScrolling = $state(true);
	let cursorBlinking = $state('smooth');
	let renderWhitespace = $state('none');
	let bracketPairColorization = $state(false);
	let wordSuggestions = $state<'off' | 'currentDocument' | 'allDocuments'>('currentDocument');
	let occurrencesHighlight = $state(true);
	let links = $state(true);
	let stickyScroll = $state(false);

	// Parser settings
	let truncationThreshold = $state(100);
	let autoParseDelay = $state(500);
	let autoParse = $state(true);
	let listAutoOpen = $state(true);

	// Display settings
	let currentTheme = $state(theme);
	let currentLocale = $state<Locale>(getLocale());

	// Session settings
	let restoreSession = $state(true);

	// FHIR conversion (Tools → Convert to FHIR R4)
	let conv = $state<ConvertSettings>({ ...DEFAULT_CONVERT_SETTINGS });
	/** The time zone of times without an offset: the computer's, or a
	 *  fixed offset typed in `convOffset`. */
	let convZoneMode = $state<'local' | 'fixed'>('local');
	let convOffset = $state('+00:00');
	let convOffsetValid = $derived(parseOffset(convOffset) !== null);
	const zone = localZone();

	// Load saved settings
	let loaded = false;
	$effect(() => {
		if (loaded || typeof window === 'undefined') return;
		loaded = true;
		loadSettings();
	});

	async function loadSettings() {
		try {
			const fs = await getPreference('editor_font_size');
			if (fs) fontSize = parseInt(fs) || 13;
			const ff = await getPreference('editor_font_family');
			if (ff) fontFamily = ff;
			const ww = await getPreference('editor_word_wrap');
			if (ww) wordWrap = ww;
			const mm = await getPreference('editor_minimap');
			if (mm) minimap = mm === 'true';
			const ln = await getPreference('editor_line_numbers');
			if (ln) lineNumbers = ln === 'true';
			const ts = await getPreference('editor_tab_size');
			if (ts) tabSize = parseInt(ts) || 4;
			const tt = await getPreference('truncation_threshold');
			if (tt !== null) truncationThreshold = clampSetting('foldThreshold', tt);
			const apd = await getPreference('auto_parse_delay');
			if (apd) autoParseDelay = clampSetting('autoParseDelay', apd);
			const ap = await getPreference('auto_parse');
			if (ap !== null) autoParse = ap !== 'false';
			const lao = await getPreference('message_list_auto_open');
			if (lao !== null) listAutoOpen = lao !== 'false';
			const ss = await getPreference('editor_smooth_scrolling');
			if (ss !== null) smoothScrolling = ss !== 'false';
			const bc = await getPreference('editor_bracket_colors');
			if (bc !== null) bracketPairColorization = bc === 'true';
			const wsg = await getPreference('editor_word_suggestions');
			if (wsg === 'off' || wsg === 'currentDocument' || wsg === 'allDocuments') wordSuggestions = wsg;
			const occ = await getPreference('editor_occurrences');
			if (occ !== null) occurrencesHighlight = occ !== 'false';
			const lk = await getPreference('editor_links');
			if (lk !== null) links = lk !== 'false';
			const st = await getPreference('editor_sticky_scroll');
			if (st !== null) stickyScroll = st === 'true';
			const rw = await getPreference('editor_render_whitespace');
			if (rw) renderWhitespace = rw;
			const rs = await getPreference('restore_session');
			if (rs !== null) restoreSession = rs !== 'false';
		} catch { /* web mode */ }
		conv = await loadConvertSettings(getPreference);
		convZoneMode = conv.timezone === 'local' ? 'local' : 'fixed';
		if (conv.timezone !== 'local') convOffset = conv.timezone;
	}

	async function saveAndClose() {
		// The inputs' min/max do not stop a typed 400 or an empty box.
		fontSize = clampSetting('fontSize', fontSize);
		tabSize = clampSetting('tabSize', tabSize);
		truncationThreshold = clampSetting('foldThreshold', truncationThreshold);
		autoParseDelay = clampSetting('autoParseDelay', autoParseDelay);
		try {
			await setPreference('editor_font_size', String(fontSize));
			await setPreference('editor_font_family', fontFamily);
			await setPreference('editor_word_wrap', wordWrap);
			await setPreference('editor_minimap', String(minimap));
			await setPreference('editor_line_numbers', String(lineNumbers));
			await setPreference('editor_tab_size', String(tabSize));
			await setPreference('truncation_threshold', String(truncationThreshold));
			await setPreference('auto_parse_delay', String(autoParseDelay));
			await setPreference('auto_parse', String(autoParse));
			await setPreference('message_list_auto_open', String(listAutoOpen));
			await setPreference('editor_smooth_scrolling', String(smoothScrolling));
			await setPreference('editor_bracket_colors', String(bracketPairColorization));
			await setPreference('editor_word_suggestions', wordSuggestions);
			await setPreference('editor_occurrences', String(occurrencesHighlight));
			await setPreference('editor_links', String(links));
			await setPreference('editor_sticky_scroll', String(stickyScroll));
			await setPreference('editor_render_whitespace', renderWhitespace);
			await setPreference('restore_session', String(restoreSession));
			await setPreference('theme', currentTheme);
			await setPreference('language', currentLocale);
			// A fixed offset that is not one keeps the zone stored before.
			const timezone = convZoneMode === 'local' ? 'local' : convOffset.trim();
			for (const [key, value] of convertPreferences({ ...conv, timezone })) await setPreference(key, value);
		} catch { /* web mode */ }
		onRestoreSessionChange?.(restoreSession);
		onEditorOptionsChange?.();
		if (currentTheme !== theme) onThemeChange(currentTheme);
		if (currentLocale !== getLocale()) setLocale(currentLocale);
		onClose();
	}

	// Session cleanup — wipes the saved tab set (backend command existed but
	// was unreachable from the UI until this button). Also switches restore
	// off (locally, in prefs, and in the host shell): with restore enabled
	// the debounced autosave would immediately recreate what we just wiped.
	let sessionCleared = $state(false);
	async function handleClearSession() {
		try {
			const { clearSession } = await import('#lib/ipc/database.ts');
			await clearSession();
			restoreSession = false;
			await setPreference('restore_session', 'false');
			onRestoreSessionChange?.(false);
			sessionCleared = true;
		} catch { /* web mode */ }
	}

	// License state
	let licenseStatus = $state<LicenseStatus | null>(null);
	let hardwareId = $state('');
	/** Set when the ID is the host-and-user fallback, which may change. */
	let hardwareIdInfo = $state<HardwareIdInfo | null>(null);
	let availableFeatures = $state<string[]>([]);
	let licenseLoaded = $state(false);

	async function loadLicenseInfo() {
		try {
			licenseStatus = await checkLicense();
			const hw = await getHardwareIdInfo();
			hardwareId = hw.id;
			hardwareIdInfo = hw;
			availableFeatures = await getAvailableFeatures();
		} catch { /* web mode */ }
		licenseLoaded = true;
	}

	async function handleDeactivate() {
		try {
			licenseStatus = await deactivateLicense();
			availableFeatures = await getAvailableFeatures();
		} catch { /* */ }
	}

	$effect(() => {
		if (activeSection === 'license' && !licenseLoaded) {
			void loadLicenseInfo();
		}
	});

	// Plugins state
	let plugins = $state<PluginInfo[]>([]);
	let pluginsDir = $state('');
	let pluginsLoading = $state(false);
	let pluginsLoaded = $state(false);
	let pluginsError = $state<string | null>(null);
	/** Why .state.json could not be read: a pack switched off may be running. */
	let pluginsStateProblem = $state<string | null>(null);

	async function refreshPluginStateProblem() {
		try { pluginsStateProblem = await pluginStateProblem(); } catch { pluginsStateProblem = null; }
	}

	async function loadPluginsInfo() {
		pluginsLoading = true;
		pluginsError = null;
		try {
			plugins = await listPlugins();
			pluginsDir = await getPluginsDir();
			await refreshPluginStateProblem();
		} catch (e) {
			pluginsError = String(e);
		} finally {
			pluginsLoading = false;
			pluginsLoaded = true;
		}
	}

	async function handleReloadPlugins() {
		pluginsLoading = true;
		pluginsError = null;
		try {
			plugins = await reloadPlugins();
			await refreshPluginStateProblem();
		} catch (e) {
			pluginsError = String(e);
		} finally {
			pluginsLoading = false;
		}
	}

	async function handleTogglePlugin(p: PluginInfo, e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const nextEnabled = !p.enabled;
		pluginsError = null;
		try {
			await setPluginEnabled(p.key, nextEnabled);
		} catch (e) {
			const cap = /^PLUGIN_CAP:(\d+):/.exec(String(e));
			pluginsError = cap ? tr('plugins.capReached', { max: cap[1] }) : String(e);
		}
		// Refresh either way: gated flags shift when a slot frees up, and a
		// refused switch must show the pack as it really is.
		try { plugins = await listPlugins(); } catch { /* keep the old list */ }
		// A saved choice replaces an unreadable state file.
		await refreshPluginStateProblem();
		// The checkbox's own state changed on click; when the switch was
		// refused the list value did not, so Svelte leaves it ticked.
		input.checked = !!plugins.find((x) => x.path === p.path)?.enabled;
	}

	async function handleOpenPluginsFolder() {
		// No file manager could be started (Linux without xdg-open or gio):
		// say so, and where the folder is, so it can be opened by hand.
		try { await openPluginsFolder(); } catch (e) {
			pluginsError = tr('plugins.openFolderFailed', { path: pluginsDir || (await getPluginsDir().catch(() => '')) });
			console.warn('open_plugins_folder:', e);
		}
	}

	$effect(() => {
		if (activeSection === 'plugins' && !pluginsLoaded && !pluginsLoading) {
			void loadPluginsInfo();
		}
	});

	// Privacy / telemetry state
	let telemetry = $state<TelemetrySettings | null>(null);
	let telemetryLoaded = $state(false);
	let telemetryPreview = $state<string | null>(null);
	let telemetrySendResult = $state('');

	async function loadTelemetry() {
		try { telemetry = await getTelemetrySettings(); } catch { /* web mode */ }
		try {
			const [pref, policy] = await Promise.all([
				getPreference(PREF_STARTUP_CHECK).catch(() => null),
				getUpdatePolicy().catch(() => null),
			]);
			// Unticked until the first-run question is answered: nothing is
			// requested before the user decides.
			const decided = effectivePreference(policy, pref).value;
			updateCheck = decided != null && decided !== 'false';
			updatePolicySource = policy?.disabled_by_policy ? (policy.policy_source ?? '') : null;
			policyProblem = policy?.policy_problem ?? null;
		} catch { /* web mode */ }
		telemetryLoaded = true;
	}

	// Update check at startup: on unless explicitly turned off. Persists
	// immediately, like the telemetry toggle.
	let updateCheck = $state(true);
	/** Set when a machine policy turns the check off; the checkbox is then locked. */
	let updatePolicySource = $state<string | null>(null);
	/** A policy.json that is there but was ignored: said so, or an
	 *  administrator would believe a policy is in force when it is not. */
	let policyProblem = $state<PolicyProblem | null>(null);
	async function handleUpdateCheckToggle(e: Event) {
		updateCheck = (e.currentTarget as HTMLInputElement).checked;
		try { await setPreference(PREF_STARTUP_CHECK, String(updateCheck)); } catch { /* web mode */ }
	}

	// The toggle persists immediately — it must not depend on Save & Close.
	async function handleTelemetryToggle(e: Event) {
		const enabled = (e.currentTarget as HTMLInputElement).checked;
		try {
			await setTelemetryEnabled(enabled);
			if (telemetry) telemetry = { ...telemetry, enabled };
			telemetrySendResult = '';
		} catch { /* web mode */ }
	}

	async function handleTelemetryPreview() {
		if (telemetryPreview !== null) { telemetryPreview = null; return; }
		try {
			telemetryPreview = JSON.stringify(await getTelemetryPreview(), null, 2);
		} catch (e) {
			telemetryPreview = String(e);
		}
	}

	async function handleTelemetrySendNow() {
		telemetrySendResult = '…';
		try {
			const sent = await sendTelemetryNow();
			telemetrySendResult = tr('settings.telemetrySent');
			// If the preview panel is open, replace it with the payload that
			// was ACTUALLY transmitted — the privacy promise is literal.
			if (telemetryPreview !== null) {
				telemetryPreview = JSON.stringify(sent.payload, null, 2);
			}
			telemetry = await getTelemetrySettings();
		} catch {
			// Never alarm the user over telemetry — isolated sites are a
			// normal deployment. Neutral wording, no technical detail.
			telemetrySendResult = tr('settings.telemetryOffline');
		}
	}

	$effect(() => {
		if (activeSection === 'privacy' && !telemetryLoaded) {
			void loadTelemetry();
		}
	});

	const sections = [
		{ id: 'editor', label: tr('settings.editor'), icon: '\u270E' },
		{ id: 'display', label: tr('settings.display'), icon: '\u2600' },
		{ id: 'shortcuts', label: tr('settings.shortcuts'), icon: '\u2328' },
		{ id: 'parser', label: tr('settings.parser'), icon: '\u2699' },
		{ id: 'memory', label: tr('settings.performance'), icon: '\u26A1' },
		{ id: 'conversion', label: tr('settings.conv.title'), icon: '\u21C4' },
		{ id: 'plugins', label: tr('plugins.title'), icon: '\u2699' },
		{ id: 'privacy', label: tr('settings.privacy'), icon: '\ud83d\udee1' },
		{ id: 'license', label: tr('act.title'), icon: '\ud83d\udd11' },
	];

	const fontFamilies = [
		"'JetBrains Mono', 'Fira Code', 'Consolas', monospace",
		"'Fira Code', 'Consolas', monospace",
		"'Consolas', 'Courier New', monospace",
		"'Cascadia Code', 'Consolas', monospace",
		"'Source Code Pro', monospace",
		"monospace",
	];

	function fontLabel(f: string): string {
		return f.split(',')[0].replace(/'/g, '').trim();
	}
</script>

<div class="settings-modal">
	<div class="settings-header">
		<span>{tr('settings.title')}</span>
		<button class="close-btn" onclick={onClose}>&times;</button>
	</div>

	<div class="settings-body">
		<!-- Sidebar -->
		<div class="settings-nav">
			{#each sections as sec}
				<button
					class="nav-item"
					class:active={activeSection === sec.id}
					onclick={() => { activeSection = sec.id; }}
				>
					<span class="nav-icon">{sec.icon}</span>
					{sec.label}
				</button>
			{/each}
		</div>

		<!-- Content -->
		<div class="settings-content">
			{#if activeSection === 'editor'}
				<h3>{tr('settings.editor')}</h3>

				<div class="setting-row">
					<label for="s-fontsize">{tr('settings.fontSize')}</label>
					<input id="s-fontsize" type="number" min={8} max={32} bind:value={fontSize} class="input-sm" />
					<span class="hint">px</span>
				</div>

				<div class="setting-row">
					<label for="s-fontfamily">{tr('settings.fontFamily')}</label>
					<select id="s-fontfamily" bind:value={fontFamily}>
						{#each fontFamilies as ff}
							<option value={ff}>{fontLabel(ff)}</option>
						{/each}
					</select>
				</div>

				<div class="setting-row">
					<label for="s-tabsize">{tr('settings.tabSize')}</label>
					<input id="s-tabsize" type="number" min={1} max={8} bind:value={tabSize} class="input-xs" />
				</div>

				<div class="setting-row">
					<label for="s-wordwrap">{tr('settings.wordWrap')}</label>
					<select id="s-wordwrap" bind:value={wordWrap}>
						<option value="on">{tr('settings.wrapOn')}</option>
						<option value="off">{tr('settings.wrapOff')}</option>
						<option value="wordWrapColumn">{tr('settings.wrapColumn')}</option>
					</select>
				</div>

				<div class="setting-row">
					<label for="s-whitespace">{tr('settings.renderWhitespace')}</label>
					<select id="s-whitespace" bind:value={renderWhitespace}>
						<option value="none">{tr('settings.whitespaceNone')}</option>
						<option value="boundary">{tr('settings.whitespaceBoundary')}</option>
						<option value="all">{tr('settings.whitespaceAll')}</option>
					</select>
				</div>

				<div class="setting-check">
					<label><input type="checkbox" bind:checked={minimap} /> {tr('settings.showMinimap')}</label>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={lineNumbers} /> {tr('settings.showLineNumbers')}</label>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={smoothScrolling} /> {tr('settings.smoothScrolling')}</label>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={bracketPairColorization} /> {tr('settings.bracketColors')}</label>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={occurrencesHighlight} /> {tr('settings.occurrences')}</label>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={links} /> {tr('settings.links', { key: displayKeys('Ctrl') })}</label>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={stickyScroll} /> {tr('settings.stickyScroll')}</label>
				</div>
				<div class="setting-row">
					<label for="s-wordsugg">{tr('settings.wordSuggestions')}</label>
					<select id="s-wordsugg" bind:value={wordSuggestions}>
						<option value="currentDocument">{tr('settings.wordSuggestionsCurrent')}</option>
						<option value="allDocuments">{tr('settings.wordSuggestionsAll')}</option>
						<option value="off">{tr('settings.wordSuggestionsOff')}</option>
					</select>
				</div>
				<p class="hint">{tr('settings.wordSuggestionsHint')}</p>

			{:else if activeSection === 'display'}
				<h3>{tr('settings.display')}</h3>

				<div class="setting-row">
					<label>{tr('settings.theme')}</label>
					<div class="theme-options">
						<button
							class="theme-btn"
							class:active={currentTheme === 'dark'}
							onclick={() => { currentTheme = 'dark'; }}
						>
							<div class="theme-preview dark-preview"></div>
							{tr('menu.view.theme.dark')}
						</button>
						<button
							class="theme-btn"
							class:active={currentTheme === 'light'}
							onclick={() => { currentTheme = 'light'; }}
						>
							<div class="theme-preview light-preview"></div>
							{tr('menu.view.theme.light')}
						</button>
					</div>
				</div>

				<div class="setting-row">
					<label for="s-locale">{tr('settings.language')}</label>
					<select id="s-locale" bind:value={currentLocale}>
						<option value="en">English</option>
						<option value="it">Italiano</option>
						<option value="fr">Français</option>
						<option value="es">Español</option>
						<option value="de">Deutsch</option>
					</select>
				</div>

			{:else if activeSection === 'shortcuts'}
				<h3>{tr('settings.shortcuts')}</h3>
				<ShortcutsEditor />

			{:else if activeSection === 'parser'}
				<h3>{tr('settings.parserTitle')}</h3>

				<div class="setting-row">
					<label for="s-trunc">{tr('settings.truncThreshold')}</label>
					<input id="s-trunc" type="number" min={0} max={100000} step={50} bind:value={truncationThreshold} class="input-sm" />
					<span class="hint">{tr('settings.truncHint')}</span>
				</div>

				<div class="setting-row">
					<label for="s-autoparsedelay">{tr('settings.autoParseDelay')}</label>
					<input id="s-autoparsedelay" type="number" min={100} max={5000} step={100} bind:value={autoParseDelay} class="input-sm" disabled={!autoParse} />
					<span class="hint">{tr('settings.autoParseDelayHint')}</span>
				</div>

				<div class="setting-check">
					<label><input type="checkbox" bind:checked={autoParse} /> {tr('settings.autoParse')}</label>
				</div>

				<div class="setting-check">
					<label><input type="checkbox" bind:checked={listAutoOpen} /> {tr('settings.parser.listAutoOpen')}</label>
				</div>

			{:else if activeSection === 'conversion'}
				<h3>{tr('settings.conv.heading')}</h3>
				<p class="hint conv-intro">{tr('settings.conv.intro')}</p>

				<div class="setting-row">
					<label for="s-conv-bundle">{tr('settings.conv.bundleType')}</label>
					<select id="s-conv-bundle" bind:value={conv.bundleType}>
						<option value="message">{tr('settings.conv.bundleMessage')}</option>
						<option value="collection">{tr('settings.conv.bundleCollection')}</option>
						<option value="transaction">{tr('settings.conv.bundleTransaction')}</option>
					</select>
				</div>

				<div class="setting-row">
					<label for="s-conv-zone">{tr('settings.conv.timezone')}</label>
					<select id="s-conv-zone" bind:value={convZoneMode}>
						<option value="local">{zone.name ? tr('settings.conv.zoneLocalNamed', { name: zone.name, offset: zone.offset }) : tr('settings.conv.zoneLocal', { offset: zone.offset })}</option>
						<option value="fixed">{tr('settings.conv.zoneFixed')}</option>
					</select>
					{#if convZoneMode === 'fixed'}
						<input id="s-conv-offset" class="input-xs" bind:value={convOffset} placeholder="+01:00" aria-invalid={!convOffsetValid} aria-label={tr('settings.conv.zoneFixed')} />
					{/if}
				</div>
				{#if convZoneMode === 'fixed' && !convOffsetValid}
					<p class="conv-invalid" role="alert">{tr('settings.conv.offsetInvalid')}</p>
				{/if}
				<p class="hint">{tr('settings.conv.timezoneHint')}</p>

				<div class="setting-row">
					<label for="s-conv-dg1">{tr('settings.conv.dg1')}</label>
					<select id="s-conv-dg1" bind:value={conv.dg1Context}>
						<option value="patient">{tr('settings.conv.dg1Patient')}</option>
						<option value="encounter">{tr('settings.conv.dg1Encounter')}</option>
						<option value="episode_of_care">{tr('settings.conv.dg1Episode')}</option>
					</select>
				</div>

				<div class="setting-check">
					<label><input type="checkbox" bind:checked={conv.deterministicIds} /> {tr('settings.conv.deterministicIds')}</label>
					<div class="hint">{tr('settings.conv.deterministicIdsHint')}</div>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={conv.provenance} /> {tr('settings.conv.provenance')}</label>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={conv.serviceRequest} /> {tr('settings.conv.serviceRequest')}</label>
					<div class="hint">{tr('settings.conv.serviceRequestHint')}</div>
				</div>
				<div class="setting-check">
					<label><input type="checkbox" bind:checked={conv.embedSource} disabled={!conv.provenance} /> {tr('settings.conv.embedSource')}</label>
					{#if !conv.provenance}
						<div class="hint">{tr('settings.conv.embedSourceNeedsProvenance')}</div>
					{/if}
					<div class="hint conv-phi">⚠ {tr('settings.conv.embedSourceHint')}</div>
				</div>

			{:else if activeSection === 'memory'}
				<h3>{tr('settings.performance')}</h3>

				<h3>{tr('settings.session')}</h3>

				<div class="setting-check">
					<label>
						<input type="checkbox" bind:checked={restoreSession} />
						{tr('settings.restoreSession')}
					</label>
					<div class="hint">
						{tr('settings.restoreSessionHint')}
					</div>
				</div>

				<div class="setting-check">
					<button class="btn" onclick={handleClearSession} disabled={sessionCleared}>
						{sessionCleared ? tr('settings.sessionCleared') : tr('settings.clearSession')}
					</button>
					<div class="hint">
						{tr('settings.clearSessionHint')}
					</div>
				</div>

				<div class="info-block">
					<strong>{tr('settings.memoryTips')}</strong>
					<ul>
						<li>{tr('settings.memTip1')}</li>
						<li>{tr('settings.memTip2')}</li>
						<li>{tr('settings.memTip4')}</li>
					</ul>
				</div>

			{:else if activeSection === 'plugins'}
				<h3>{tr('plugins.title')}</h3>

				<p class="hint" style="margin-bottom: 8px;">
					{tr('plugins.description')}
				</p>

				<div class="plugins-toolbar">
					<button class="btn" onclick={handleReloadPlugins} disabled={pluginsLoading}>
						{pluginsLoading ? tr('plugins.loading') : tr('plugins.reload')}
					</button>
					<button class="btn" onclick={handleOpenPluginsFolder}>{tr('plugins.openFolder')}</button>
					<code class="plugins-path" title={pluginsDir}>{pluginsDir}</code>
				</div>

				{#if pluginsError}
					<div class="plugin-error">{pluginsError}</div>
				{/if}
				{#if pluginsStateProblem}
					<div class="plugin-warning">⚠ {tr('plugins.stateUnreadable', { file: '.state.json', error: pluginsStateProblem })}</div>
				{/if}

				{#if !pluginsLoading && pluginsLoaded && plugins.length === 0}
					<div class="info-block">
						{tr('plugins.noPlugins')}
					</div>
				{/if}

				{#each plugins as p (p.path)}
					<div class="plugin-row" class:errored={!!p.error}>
						<div class="plugin-main">
							<div class="plugin-title">
								<strong>{p.name}</strong>
								<span class="plugin-kind">{tr('plugins.kind.' + p.kind)}</span>
								<span class="plugin-version">v{p.version}</span>
							</div>
							{#if p.description}
								<div class="plugin-desc">{p.description}</div>
							{/if}
							<div class="plugin-meta">
								<span>{tr(p.rule_count === 1 ? 'plugins.rule' : 'plugins.rules', { count: p.rule_count })}</span>
								{#if p.author}<span>{tr('plugins.by', { author: p.author })}</span>{/if}
								<span class="plugin-filepath" title={p.path}>{p.path}</span>
							</div>
							{#if p.error}
								<div class="plugin-error">{tr('plugins.parseError', { error: errorOf(p) })}</div>
							{/if}
							{#each warningsOf(p) as w}
								<div class="plugin-warning">⚠ {w}</div>
							{/each}
							{#if p.gated}
								<div class="plugin-gated">{tr('plugins.gated')}</div>
							{/if}
						</div>
						<label class="plugin-toggle">
							<input
								type="checkbox"
								checked={p.enabled}
								disabled={!!p.error}
								onchange={(e) => handleTogglePlugin(p, e)}
							/>
							{p.enabled ? tr('plugins.enabled') : tr('plugins.disabled')}
						</label>
					</div>
				{/each}

			{:else if activeSection === 'privacy'}
				<h3>{tr('settings.privacy')}</h3>

				{#if policyProblem}
					<div class="policy-problem" role="alert">
						⚠ {tr(policyProblemKey(policyProblem.kind), { path: policyProblem.path })}
						<div class="hint">{policyProblemDetail(policyProblem, tr)}</div>
					</div>
				{/if}

				<div class="setting-check">
					<label>
						<input type="checkbox" checked={updateCheck} onchange={handleUpdateCheckToggle} disabled={updatePolicySource !== null} />
						{tr('settings.updateCheck')}
					</label>
					<div class="hint">{tr('settings.updateCheckHint')}</div>
					{#if updatePolicySource !== null}
						<div class="hint">{tr('settings.updateCheckPolicy', { source: updatePolicySource })}</div>
					{/if}
				</div>

				<div class="setting-check">
					<label>
						<input
							type="checkbox"
							checked={telemetry?.enabled ?? false}
							onchange={handleTelemetryToggle}
							disabled={telemetry?.disabled_by_policy ?? false}
						/>
						{tr('settings.telemetryEnabled')}
					</label>
					{#if telemetry?.disabled_by_policy}
						<div class="hint">{tr('settings.telemetryPolicy', { source: telemetry.policy_source ?? '' })}</div>
					{/if}
					<div class="hint">{tr('settings.telemetryHelp')}</div>
				</div>

				<div class="setting-check">
					<button class="btn" onclick={handleTelemetryPreview}>
						{tr('settings.telemetryPreview')}
					</button>
					{#if telemetry?.enabled}
						<button class="btn" onclick={handleTelemetrySendNow}>
							{tr('settings.telemetrySendNow')}
						</button>
					{/if}
					{#if telemetrySendResult}
						<span class="hint">{telemetrySendResult}</span>
					{/if}
				</div>

				{#if telemetryPreview !== null}
					<pre class="telemetry-preview">{telemetryPreview}</pre>
				{/if}

				{#if telemetry}
					<div class="hint">
						{tr('settings.installationId')}: <code>{telemetry.installation_id}</code>
					</div>
				{/if}

			{:else if activeSection === 'license'}
				<h3>{tr('act.title')}</h3>

				{#if licenseStatus}
					<dl class="license-info">
						<dt>{tr('act.currentStatus')}</dt>
						<dd class="license-type-badge" class:trial={licenseStatus.license_type === 'trial'} class:pro={licenseStatus.license_type === 'professional'} class:ent={licenseStatus.license_type === 'enterprise'} class:expired={licenseStatus.license_type === 'expired'}>
							{tr('act.type.' + licenseStatus.license_type)}
							{#if licenseStatus.days_remaining !== null}
								({tr(licenseStatus.days_remaining === 1 ? 'act.dayRemaining' : 'act.daysRemaining', { days: licenseStatus.days_remaining })})
							{/if}
						</dd>

						{#if licenseStatus.expires_at}
							<dt>{tr('act.expiry')}</dt>
							<dd>{fmtDate(licenseStatus.expires_at)}</dd>
						{/if}

						<dt>{tr('act.hardwareId')}</dt>
						<dd>
							<code>{hardwareId}</code>
							{#if hardwareIdInfo?.fallback}
								<div class="hw-fallback">{tr('act.hwFallback', { sources: hardwareIdInfo.sources.join(', ') })}</div>
							{/if}
						</dd>

						{#if licenseStatus.licensee}
							<dt>{tr('act.nameCompany')}</dt>
							<dd>{licenseStatus.licensee}</dd>
						{/if}

						<dt>{tr('act.features')}</dt>
						<dd class="feature-chips">
							{#each availableFeatures as feat}
								<span class="chip" title={feat}>{feature(feat)}</span>
							{/each}
						</dd>
					</dl>

					<div class="license-actions">
						<button class="btn btn-primary" onclick={() => { onClose(); onShowActivation?.(); }}>
							{tr('act.activate')}
						</button>
						{#if licenseStatus.has_license}
							<button class="btn" onclick={handleDeactivate}>
								{tr('act.deactivate')}
							</button>
						{/if}
					</div>
				{:else}
					<p>{tr('plugins.loading')}</p>
				{/if}
			{/if}
		</div>
	</div>

	<div class="settings-footer">
		<button class="btn" onclick={onClose}>{tr('dialog.cancel')}</button>
		<button class="btn btn-primary" onclick={saveAndClose}>{tr('settings.save')}</button>
	</div>
</div>

<style>
	.settings-modal { display: flex; flex-direction: column; max-height: 80vh; width: 100%; }
	.settings-header { display: flex; justify-content: space-between; align-items: center; padding: 12px 16px; border-bottom: 1px solid var(--color-border); font-weight: 700; font-size: 14px; }
	.close-btn { background: none; border: none; color: var(--color-text-secondary); cursor: pointer; font-size: 20px; }

	.settings-body { display: flex; flex: 1; overflow: hidden; min-height: 350px; }

	/* Nav sidebar */
	.settings-nav { width: 140px; border-right: 1px solid var(--color-border); padding: 8px 0; flex-shrink: 0; }
	.nav-item { display: flex; align-items: center; gap: 8px; width: 100%; padding: 8px 16px; background: none; border: none; color: var(--color-text-secondary); font-size: 12px; font-family: inherit; cursor: pointer; text-align: left; }
	.nav-item:hover { background: var(--color-bg-tertiary); }
	.nav-item.active { background: var(--color-bg-tertiary); color: var(--color-text-primary); border-right: 2px solid var(--color-accent); }
	.nav-icon { font-size: 14px; width: 18px; text-align: center; }

	/* Content */
	.settings-content { flex: 1; overflow-y: auto; padding: 16px 20px; }
	.settings-content h3 { margin: 0 0 12px; font-size: 14px; color: var(--color-text-primary); }

	.setting-row { display: flex; align-items: center; gap: 8px; margin-bottom: 10px; }
	.setting-row label { width: 150px; flex-shrink: 0; font-size: 12px; color: var(--color-text-secondary); }
	.setting-row input, .setting-row select { padding: 4px 8px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 12px; font-family: inherit; }
	.input-sm { width: 80px; }
	.input-xs { width: 55px; }
	.hint { font-size: 10px; color: var(--color-text-secondary); opacity: 0.7; }
	.conv-intro { margin: -4px 0 12px; }
	.conv-invalid { margin: -6px 0 8px; font-size: 11px; color: var(--color-error); }
	.conv-phi { color: var(--color-warning); opacity: 1; }

	.setting-check { margin-bottom: 8px; }
	.setting-check label { font-size: 12px; color: var(--color-text-primary); display: flex; align-items: center; gap: 6px; cursor: pointer; }
	.setting-check input[type="checkbox"] { accent-color: var(--color-accent); }

	/* Theme selector */
	.theme-options { display: flex; gap: 10px; }
	.theme-btn { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 8px 16px; border: 2px solid var(--color-border); border-radius: 6px; background: none; color: var(--color-text-primary); font-size: 11px; font-family: inherit; cursor: pointer; }
	.theme-btn.active { border-color: var(--color-accent); }
	.theme-preview { width: 48px; height: 30px; border-radius: 4px; border: 1px solid var(--color-border); }
	.dark-preview { background: linear-gradient(135deg, #1e1e2e 50%, #313244 50%); }
	.light-preview { background: linear-gradient(135deg, #eff1f5 50%, #dce0e8 50%); }

	.info-block { margin-top: 12px; padding: 10px 12px; background: var(--color-bg-tertiary); border-radius: 4px; font-size: 11px; color: var(--color-text-secondary); }

	.plugins-toolbar { display: flex; align-items: center; gap: 8px; margin-bottom: 12px; flex-wrap: wrap; }
	.plugins-path { font-size: 10px; color: var(--color-text-secondary); word-break: break-all; }
	.plugin-row { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; padding: 10px; border: 1px solid var(--color-border); border-radius: 4px; margin-bottom: 8px; }
	.plugin-row.errored { border-color: var(--color-error); }
	.plugin-main { flex: 1; min-width: 0; }
	.plugin-title { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 13px; }
	.plugin-kind { font-size: 10px; padding: 1px 6px; border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-secondary); text-transform: uppercase; }
	.plugin-version { font-size: 10px; color: var(--color-text-secondary); }
	.plugin-desc { font-size: 12px; color: var(--color-text-secondary); margin: 4px 0; }
	.plugin-meta { display: flex; gap: 10px; flex-wrap: wrap; font-size: 10px; color: var(--color-text-secondary); }
	.plugin-filepath { font-family: 'JetBrains Mono', monospace; opacity: 0.7; overflow: hidden; text-overflow: ellipsis; }
	.plugin-error { color: var(--color-error); font-size: 11px; margin-top: 4px; }
	.plugin-warning { color: var(--color-warning); font-size: 11px; margin-top: 2px; }
	.policy-problem { color: var(--color-warning); font-size: 12px; margin-bottom: 12px; overflow-wrap: anywhere; }
	.hw-fallback { color: var(--color-warning); font-size: 11px; margin-top: 4px; }
	.plugin-gated { color: var(--color-warning); font-size: 11px; margin-top: 4px; }
	.plugin-toggle { display: flex; align-items: center; gap: 6px; font-size: 11px; color: var(--color-text-secondary); white-space: nowrap; }

	.license-info { display: grid; grid-template-columns: max-content 1fr; gap: 8px 14px; margin: 16px 0; font-size: 13px; }
	.license-info dt { color: var(--color-text-secondary); font-weight: 600; }
	.license-info dd { margin: 0; }
	.license-info code { font-family: 'JetBrains Mono', monospace; font-size: 11px; background: var(--color-bg-tertiary); padding: 2px 6px; border-radius: 3px; user-select: all; }
	.license-type-badge { font-weight: 700; text-transform: capitalize; }
	.license-type-badge.trial { color: var(--color-warning, #f9e2af); }
	.license-type-badge.pro { color: var(--color-accent, #89b4fa); }
	.license-type-badge.ent { color: var(--color-success, #a6e3a1); }
	.license-type-badge.expired { color: var(--color-error, #f38ba8); }
	.feature-chips { display: flex; flex-wrap: wrap; gap: 4px; }
	.chip { font-size: 10px; padding: 2px 8px; border-radius: 10px; background: var(--color-bg-tertiary); color: var(--color-text-secondary); }
	.license-actions { display: flex; gap: 8px; margin-top: 16px; }
	.info-block ul { margin: 6px 0 0; padding-left: 16px; }
	.info-block li { margin-bottom: 4px; }

	/* Footer */
	.settings-footer { display: flex; justify-content: flex-end; gap: 8px; padding: 12px 16px; border-top: 1px solid var(--color-border); }
	.btn { padding: 6px 16px; border: 1px solid var(--color-border); border-radius: 4px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 12px; font-family: inherit; cursor: pointer; }
	.btn:hover { background: var(--color-border); }
	.btn-primary { background: var(--color-accent); color: var(--color-bg-primary); border-color: var(--color-accent); }
	.btn-primary:hover { opacity: 0.9; }
	.telemetry-preview {
		background: var(--color-bg-tertiary);
		border: 1px solid var(--color-border);
		border-radius: 4px;
		padding: 8px 10px;
		font-family: 'JetBrains Mono', monospace;
		font-size: 10px;
		line-height: 1.5;
		max-height: 260px;
		overflow: auto;
		white-space: pre;
		user-select: text;
	}
</style>
