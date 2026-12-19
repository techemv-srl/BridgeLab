<script lang="ts">
	import {
		mllpSend, httpRequest, generateAck,
		getRequestHistory, clearRequestHistory,
		saveConnectionProfile, getConnectionProfiles, deleteConnectionProfile,
		type MllpSendResult, type HttpResult, type HistoryEntry,
		type ConnectionProfile,
		HISTORY_KEPT, mllpWireSize,
	} from '#lib/ipc/communication.ts';
	import { parseUpgradeError } from '#lib/ipc/licensing.ts';
	import { ackFamily, basicAuthorization, historyMatches, httpBodyFor, httpFormWithProfile, isLocalBindAddress, listenHost, listenSettingsProblem, methodSendsMessage, proxyText, replyLabel, replyProblemText, sendErrorText, soapFormWithProfile, unfollowedRedirectText, wireSize } from './comm-helpers';
	import { formatSize, maySendMessage, utf8Length } from '#lib/large-content.ts';
	import { soapEnvelopeSize, soapSend, type SoapResult } from '#lib/pro/soap/ipc.ts';
	import { listenerStore, consoleMatches, ACK_FILTERS, CONSOLE_CAP, type AckFilter } from '#lib/stores/listener.svelte.ts';
	import { t, subscribeLocale } from '#lib/i18n/index.ts';
	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }

	interface Props {
		currentMessage?: string;
		activeTabLabel?: string;
		/** Charset the active tab's file was read in (null for UTF-8). */
		activeTabCharset?: string | null;
		/** Open generated content (e.g. an ACK) in a new tab with a label. */
		onOpenGenerated?: (content: string, label: string) => void;
		/** How many more pixels the panel needs to show its tab without a
		 *  scrollbar; called when it opens and when the tab changes. */
		onWantsHeight?: (extraPx: number) => void;
		/** The message to send, read at the moment of sending, when
		 *  `currentMessage` may be an earlier version of it (the current
		 *  message of a text read one message at a time, after an edit).
		 *  Null: there is none, and nothing is sent. */
		freshMessage?: () => Promise<string | null>;
	}

	let { currentMessage = '', activeTabLabel = '', activeTabCharset = null, onOpenGenerated, onWantsHeight, freshMessage }: Props = $props();

	/** What a send or the ACK generator works on: the message as it is now. */
	async function messageNow(): Promise<string | null> {
		return freshMessage ? freshMessage() : currentMessage;
	}

	// Open showing everything: the panel asks the shell for the height its
	// content needs, so connection, send and result fit without scrolling
	// (a scrollbar appears only if the user makes the panel smaller).
	let contentEl = $state<HTMLElement | null>(null);
	$effect(() => {
		void activeSubTab;
		const el = contentEl;
		if (!el || !onWantsHeight) return;
		requestAnimationFrame(() => {
			const extra = el.scrollHeight - el.clientHeight;
			if (extra > 0) onWantsHeight(extra);
		});
	});

	// --- ACK generator (for the message currently in the editor) ---
	let ackGenCode = $state('AA');
	let ackGenError = $state('');

	/** MSH-10 of `message`, read with the separator MSH-1 declares; the
	 *  header may follow a byte-order mark or blank lines. */
	function controlIdOf(message: string): string {
		const msh = message.replace(/^\uFEFF/, '').split(/[\r\n]/).find((seg) => seg.startsWith('MSH')) ?? '';
		const sep = msh.length > 3 ? msh[3] : '|';
		return msh.split(sep)[9]?.trim() ?? '';
	}

	async function handleGenerateAck() {
		ackGenError = '';
		const message = await messageNow();
		if (message === null) return;
		const controlId = controlIdOf(message);
		if (!controlId) {
			ackGenError = tr('comm.ackNoControlId');
			return;
		}
		try {
			const ack = await generateAck(ackGenCode, message);
			onOpenGenerated?.(ack, `ACK ${controlId}`);
		} catch (e) {
			ackGenError = String(e);
		}
	}

	let activeSubTab = $state<'mllp' | 'http' | 'soap' | 'history'>('mllp');

	// MLLP state
	let mllpHost = $state('localhost');
	let mllpPort = $state(2575);
	let mllpTimeout = $state(30);
	let mllpResult = $state<MllpSendResult | null>(null);
	let mllpSending = $state(false);
	let mllpShowAdvanced = $state(false);

	// --- MLLP listener ---
	// The listener, its console and the opening of received messages live
	// in listenerStore for the app's lifetime: they keep working while this
	// panel is closed. The form shows the settings the listener was last
	// started with, so closing and reopening the panel does not reset them.
	const lastListen = listenerStore.lastConfig;
	let mllpListenPort = $state(lastListen?.port ?? 2576);
	// Loopback by default: other machines can connect only after the user
	// picks 0.0.0.0 (or a specific interface) on purpose.
	let listenBindAddress = $state(lastListen?.bind_address ?? '127.0.0.1');
	const listenBindIsLocal = $derived(isLocalBindAddress(listenBindAddress));
	let listenAckCode = $state(lastListen?.ack_code ?? 'AA');
	let listenReadTimeout = $state(lastListen?.read_timeout_secs ?? 30);
	// 'auto': MSH-18 when it names a charset, else UTF-8, else Latin-1.
	let listenEncoding = $state(lastListen?.encoding ?? 'auto');
	let listenShowSettings = $state(false);
	/** Why the settings cannot start the listener, said next to them. */
	let listenFormError = $state('');
	// The store reads the status at startup; read it again in case the
	// listener stopped while the panel was closed.
	$effect(() => { void listenerStore.refreshStatus(); });

	// --- Outcome filters: the same chips over the listener console and the
	// send history, each with a live count so a bad batch stands out
	// ("AE 12") before anyone scrolls. The console counts are the store's:
	// every row since the console was cleared, not only the rows kept.
	let consoleFilter = $state<AckFilter>('all');
	let historyFilter = $state<AckFilter>('all');

	function filterLabel(f: AckFilter, forHistory: boolean): string {
		switch (f) {
			case 'all': return tr('comm.filterAll');
			case 'noack': return tr('comm.filterNoAck');
			case 'fail': return forHistory ? tr('comm.filterFailed') : tr('comm.filterErrors');
			default: return f;
		}
	}

	let visibleConsole = $derived(listenerStore.entries.filter((e) => consoleMatches(e, consoleFilter)));
	// More rows arrived than the console keeps: the counts cover them all,
	// the list and its filters only the newest CONSOLE_CAP.
	let consoleCapped = $derived(listenerStore.counts.all > listenerStore.entries.length);

	// MLLP advanced options
	let mllpResponseTimeout = $state(30);
	// Also the listener's auto-ACK (the listener settings show it too).
	let mllpAutoAck = $state(lastListen?.auto_ack ?? true);
	// 'auto': MSH-18, else the charset the tab's file was read in, else UTF-8.
	let mllpEncoding = $state('auto');
	let mllpStartChar = $state('0x0B');
	let mllpEndChar1 = $state('0x1C');
	let mllpEndChar2 = $state('0x0D');
	let mllpRetries = $state(0);
	let mllpRetryDelay = $state(2);

	// HTTP state
	let httpUrl = $state('http://localhost:8080/fhir');
	let httpMethod = $state('POST');
	let httpHeadersText = $state('Content-Type: application/hl7-v2\nAccept: application/hl7-v2');
	let httpBody = $state('');
	let httpResult = $state<HttpResult | null>(null);
	/** Whether 'Follow redirects' was on for the request httpResult answers:
	 *  a redirect it shows unfollowed was not followed for that reason. */
	let httpResultFollowed = $state(true);
	let httpSending = $state(false);
	let httpShowAdvanced = $state(false);
	// HTTP advanced options
	let httpTimeout = $state(30);
	let httpFollowRedirects = $state(true);
	let httpAuth = $state('none');
	let httpAuthUser = $state('');
	let httpAuthPass = $state('');

	// SOAP state (Enterprise — the backend feature-gates the actual send)
	let soapEndpoint = $state('http://localhost:8080/hl7Service');
	let soapVersion = $state('1.1');
	let soapAction = $state('');
	let soapBody = $state('');
	let soapResult = $state<SoapResult | null>(null);
	let soapSending = $state(false);
	let soapShowAdvanced = $state(false);
	// SOAP advanced options
	let soapTimeout = $state(30);
	let soapUseWsSecurity = $state(false);
	let soapWsUser = $state('');
	let soapWsPass = $state('');
	let soapWsAddressing = $state(false);
	let soapTemplate = $state('');

	// History state
	let history = $state<HistoryEntry[]>([]);
	let selectedHistoryId = $state<string | null>(null);
	let historyCounts = $derived(
		Object.fromEntries(ACK_FILTERS.map((f) => [f, history.filter((e) => historyMatches(e, f)).length])) as Record<AckFilter, number>
	);
	let visibleHistory = $derived(history.filter((e) => historyMatches(e, historyFilter)));

	// --- Connection profiles ---
	// The backend (DB table + save/get/delete commands) predates this UI;
	// until now the feature was documented in the manual but unreachable.
	let profiles = $state<ConnectionProfile[]>([]);
	let mllpProfileId = $state('');
	let httpProfileId = $state('');
	let soapProfileId = $state('');
	let mllpProfileName = $state('');
	let httpProfileName = $state('');
	let soapProfileName = $state('');

	let mllpProfiles = $derived(profiles.filter((p) => p.profile_type === 'mllp'));
	let httpProfiles = $derived(profiles.filter((p) => p.profile_type === 'http'));
	let soapProfiles = $derived(profiles.filter((p) => p.profile_type === 'soap'));

	async function loadProfiles() {
		try { profiles = await getConnectionProfiles(); } catch { /* web mode */ }
	}
	$effect(() => { loadProfiles(); });

	function applyMllpProfile(id: string) {
		const p = profiles.find((pp) => pp.id === id);
		if (!p) return;
		mllpHost = p.host;
		mllpPort = p.port;
		mllpTimeout = p.timeout_secs;
		mllpAutoAck = p.auto_ack;
	}

	function applyHttpProfile(id: string) {
		const p = profiles.find((pp) => pp.id === id);
		if (!p) return;
		// Every field the profile saves is replaced, an empty one too: the
		// previous profile's headers stayed and went to this server. The
		// credentials under Authentication are emptied for another server.
		const form = httpFormWithProfile({ url: httpUrl, headers: httpHeadersText, timeoutSecs: httpTimeout, authUser: httpAuthUser, authPass: httpAuthPass }, p);
		httpUrl = form.url;
		httpHeadersText = form.headers;
		httpTimeout = form.timeoutSecs;
		httpAuthUser = form.authUser;
		httpAuthPass = form.authPass;
	}

	function applySoapProfile(id: string) {
		const p = profiles.find((pp) => pp.id === id);
		if (!p) return;
		// SOAP profiles reuse the free-text `headers` column for the action.
		const form = soapFormWithProfile({ endpoint: soapEndpoint, action: soapAction, timeoutSecs: soapTimeout, wsUser: soapWsUser, wsPass: soapWsPass }, p);
		soapEndpoint = form.endpoint;
		soapAction = form.action;
		soapTimeout = form.timeoutSecs;
		soapWsUser = form.wsUser;
		soapWsPass = form.wsPass;
	}

	async function saveProfile(kind: 'mllp' | 'http' | 'soap') {
		const name = (kind === 'mllp' ? mllpProfileName : kind === 'http' ? httpProfileName : soapProfileName).trim();
		if (!name) return;
		// Same name + type overwrites (upsert) instead of piling up duplicates.
		const existing = profiles.find((p) => p.name === name && p.profile_type === kind);
		const profile: ConnectionProfile = kind === 'mllp'
			? {
				id: existing?.id ?? crypto.randomUUID(),
				name, profile_type: 'mllp',
				host: mllpHost, port: mllpPort, timeout_secs: mllpTimeout,
				url: null, headers: null, auto_ack: mllpAutoAck,
			}
			: kind === 'http'
			? {
				id: existing?.id ?? crypto.randomUUID(),
				name, profile_type: 'http',
				host: '', port: 0, timeout_secs: httpTimeout,
				url: httpUrl, headers: httpHeadersText, auto_ack: false,
			}
			: {
				id: existing?.id ?? crypto.randomUUID(),
				name, profile_type: 'soap',
				host: '', port: 0, timeout_secs: soapTimeout,
				url: soapEndpoint, headers: soapAction, auto_ack: false,
			};
		try {
			await saveConnectionProfile(profile);
			await loadProfiles();
			if (kind === 'mllp') { mllpProfileId = profile.id; mllpProfileName = ''; }
			else if (kind === 'http') { httpProfileId = profile.id; httpProfileName = ''; }
			else { soapProfileId = profile.id; soapProfileName = ''; }
		} catch { /* web mode */ }
	}

	async function deleteProfile(kind: 'mllp' | 'http' | 'soap') {
		const id = kind === 'mllp' ? mllpProfileId : kind === 'http' ? httpProfileId : soapProfileId;
		if (!id) return;
		try {
			await deleteConnectionProfile(id);
			if (kind === 'mllp') mllpProfileId = '';
			else if (kind === 'http') httpProfileId = '';
			else soapProfileId = '';
			await loadProfiles();
		} catch { /* web mode */ }
	}

	// Derived
	let hasMessage = $derived(currentMessage.trim().length > 0);
	let messagePreview = $derived(currentMessage.trim().substring(0, 60) + (currentMessage.length > 60 ? '...' : ''));

	/** Turn a raw IPC error into a user-facing message; feature-gate errors
	 *  become the localized upgrade prompt instead of the raw
	 *  "UPGRADE_REQUIRED:feature:tier:..." string. */
	function friendlyError(e: unknown): string {
		const upgrade = parseUpgradeError(e);
		return upgrade ? tr('upgrade.required', { tier: upgrade.tier }) : String(e);
	}

	// --- MLLP ---
	async function handleMllpSend() {
		if (!hasMessage || mllpSending) return;
		// Busy before the question, so a second click cannot send it twice.
		mllpSending = true;
		// What is sent is fixed now: a message the listener opens in a tab
		// during the question, or between retries, changes the active tab.
		const charset = activeTabCharset;
		const label = activeTabLabel || undefined;
		const message = await messageNow();
		if (message === null || !message.trim()) {
			mllpSending = false;
			return;
		}
		const options = {
			timeoutSecs: mllpTimeout,
			responseTimeoutSecs: mllpResponseTimeout,
			encoding: mllpEncoding,
			sourceCharset: charset,
			startChar: mllpStartChar,
			endChar1: mllpEndChar1,
			endChar2: mllpEndChar2,
			profileName: label,
		};
		const host = mllpHost;
		const port = mllpPort;
		// In the encoding the send uses: Latin-1 text is half its UTF-8 size.
		const bytes = await mllpWireSize(message, mllpEncoding, charset).catch(() => wireSize(message));
		if (!(await maySendMessage(bytes))) {
			mllpSending = false;
			return;
		}
		mllpResult = null;

		// Retries: 0 = single attempt. Each retry waits mllpRetryDelay seconds.
		// A cleared number input binds as undefined/NaN — coerce so Send never
		// silently does nothing because `attempt < NaN` is false.
		const retries = Number.isFinite(mllpRetries) ? Math.max(0, Math.min(10, Math.trunc(mllpRetries))) : 0;
		const retryDelaySecs = Number.isFinite(mllpRetryDelay) ? Math.max(1, mllpRetryDelay) : 1;
		const attempts = 1 + retries;
		for (let attempt = 0; attempt < attempts; attempt++) {
			if (attempt > 0) {
				await new Promise((r) => setTimeout(r, retryDelaySecs * 1000));
			}
			try {
				mllpResult = await mllpSend(host, port, message, options);
			} catch (e) {
				mllpResult = { success: false, response: '', response_time_ms: 0, error: friendlyError(e) };
				if (parseUpgradeError(e)) break; // retrying won't change the license
			}
			if (mllpResult?.success) break;
		}
		mllpSending = false;
		loadHistory();
	}

	async function handleListenStart() {
		const problem = listenSettingsProblem(mllpListenPort, listenReadTimeout);
		listenFormError = problem ? tr(problem) : '';
		if (problem) {
			// The read timeout lives under Settings: open them to show it.
			if (problem === 'comm.listenReadTimeoutInvalid') listenShowSettings = true;
			return;
		}
		try {
			await listenerStore.start({
				port: mllpListenPort,
				// Empty is this computer only, as the hint under it says.
				bind_address: listenBindAddress.trim() || '127.0.0.1',
				auto_ack: mllpAutoAck,
				ack_code: listenAckCode,
				read_timeout_secs: listenReadTimeout,
				encoding: listenEncoding,
			});
		} catch (e) {
			listenerStore.error = friendlyError(e);
		}
	}

	async function handleListenStop() {
		try {
			await listenerStore.stop();
		} catch (e) {
			listenerStore.error = String(e);
		}
	}

	// --- HTTP ---
	async function handleHttpSend() {
		// GET and DELETE carry a body only when one is typed: the active
		// message is not sent along with a query.
		if (httpSending) return;
		httpSending = true;
		const message = await messageNow();
		if (message === null) {
			httpSending = false;
			return;
		}
		const body = httpBodyFor(httpMethod, httpBody, message);
		// The tab's label is fixed now too: the listener may open another
		// tab during the question.
		const label = activeTabLabel || undefined;
		if (body && !(await maySendMessage(utf8Length(body)))) {
			httpSending = false;
			return;
		}
		httpResult = null;
		try {
			const headers: Record<string, string> = {};
			for (const line of httpHeadersText.split('\n')) {
				const idx = line.indexOf(':');
				if (idx > 0) headers[line.substring(0, idx).trim()] = line.substring(idx + 1).trim();
			}
			// Authentication from Advanced settings. An explicit Authorization
			// header in the Headers box wins over the dropdown.
			const hasExplicitAuth = Object.keys(headers).some((k) => k.toLowerCase() === 'authorization');
			if (!hasExplicitAuth) {
				if (httpAuth === 'basic' && httpAuthUser) {
					headers['Authorization'] = basicAuthorization(httpAuthUser, httpAuthPass);
				} else if (httpAuth === 'bearer' && httpAuthUser) {
					headers['Authorization'] = 'Bearer ' + httpAuthUser;
				}
			}
			const follow = httpFollowRedirects;
			httpResult = await httpRequest(
				httpUrl, httpMethod, headers, body,
				httpTimeout, follow, label,
			);
			httpResultFollowed = follow;
		} catch (e) {
			httpResult = { success: false, status_code: 0, status_text: '', headers: {}, body: '', response_time_ms: 0, error: friendlyError(e) };
		}
		httpSending = false;
		loadHistory();
	}

	// --- SOAP ---
	async function handleSoapSend() {
		if (!(soapBody.trim() || currentMessage).trim() || soapSending) return;
		// Busy before measuring and asking, so a second click cannot send it twice.
		soapSending = true;
		const message = soapBody.trim() ? '' : await messageNow();
		const payload = soapBody.trim() || message || '';
		if (!payload.trim()) {
			soapSending = false;
			return;
		}
		// What is sent is fixed now: the listener may open another tab
		// during the question.
		const label = activeTabLabel || undefined;
		const request = {
			endpoint: soapEndpoint,
			soap_version: soapVersion,
			action: soapAction,
			payload,
			envelope_template: soapTemplate.trim() || null,
			ws_security: soapUseWsSecurity && soapWsUser
				? { username: soapWsUser, password: soapWsPass }
				: null,
			ws_addressing: soapWsAddressing,
			timeout_secs: soapTimeout,
		};
		// The envelope, not the payload: escaping, a custom template and the
		// WS-* headers can make it several times larger. Measured by the
		// backend, which builds it; when it cannot be built the send says why.
		const envelopeBytes = await soapEnvelopeSize(request).catch(() => 0);
		if (!(await maySendMessage(envelopeBytes))) {
			soapSending = false;
			return;
		}
		soapResult = null;
		try {
			soapResult = await soapSend(request, label);
		} catch (e) {
			soapResult = { success: false, status_code: 0, fault: null, body: null, response_time_ms: 0, error: friendlyError(e), template_doctype: false };
		}
		soapSending = false;
		loadHistory();
	}

	// --- History ---
	async function loadHistory() {
		try { history = await getRequestHistory(HISTORY_KEPT); } catch { /* web mode */ }
	}
	async function handleClearHistory() {
		try { await clearRequestHistory(); history = []; selectedHistoryId = null; } catch { /* */ }
	}
	// On opening, and after each message the listener receives (it is
	// logged in the History).
	$effect(() => { void listenerStore.received; loadHistory(); });

	let selectedHistory = $derived(history.find(h => h.id === selectedHistoryId));

	function formatBytes(n: number | undefined): string {
		return n ? formatSize(n) : '';
	}

	/** A request the server answered with an error status or a fault. */
	function isErrorStatus(status: string): boolean {
		return status === 'FAILED' || /^[45]\d\d/.test(status) || status.startsWith('FAULT');
	}

	function formatTimestamp(ts: string): string {
		try {
			const d = new Date(ts);
			return d.toLocaleTimeString() + ' ' + d.toLocaleDateString();
		} catch { return ts; }
	}
</script>

{#snippet ackFilterChips(filters: AckFilter[], current: AckFilter, counts: Record<AckFilter, number>, forHistory: boolean, pick: (f: AckFilter) => void)}
	<div class="ack-filters" role="group">
		{#each filters as f (f)}
			<button
				class="ack-chip"
				class:active={current === f}
				class:ok={f === 'AA'}
				class:err={f === 'AE' || f === 'AR' || f === 'fail'}
				disabled={f !== 'all' && counts[f] === 0 && current !== f}
				onclick={() => pick(f)}
			>
				{filterLabel(f, forHistory)}<span class="n">{counts[f]}</span>
			</button>
		{/each}
	</div>
{/snippet}

<div class="comm-panel">
	<!-- Sub-tabs -->
	<div class="comm-tabs">
		<button class="comm-tab" class:active={activeSubTab === 'mllp'} onclick={() => { activeSubTab = 'mllp'; }}>MLLP</button>
		<button class="comm-tab" class:active={activeSubTab === 'http'} onclick={() => { activeSubTab = 'http'; }}>HTTP</button>
		<button class="comm-tab" class:active={activeSubTab === 'soap'} onclick={() => { activeSubTab = 'soap'; }}>SOAP</button>
		<button class="comm-tab" class:active={activeSubTab === 'history'} onclick={() => { activeSubTab = 'history'; loadHistory(); }}>
			{tr('comm.history')} {history.length > 0 ? `(${history.length})` : ''}
		</button>
		<!-- Active message indicator -->
		<div class="tab-message-info">
			{#if hasMessage}
				<span class="msg-indicator" title={messagePreview}>
					{activeTabLabel || tr('tab.untitled')}
				</span>
			{:else}
				<span class="msg-indicator empty">{tr('comm.noMessageShort')}</span>
			{/if}
		</div>
	</div>

	<div class="comm-content" bind:this={contentEl}>
		<!-- ==================== MLLP ==================== -->
		{#if activeSubTab === 'mllp'}
			<div class="comm-form">
				<div class="section-label">{tr('comm.connection')}</div>
				<div class="form-row">
					<label for="mllp-host">{tr('comm.host')}</label>
					<input id="mllp-host" bind:value={mllpHost} placeholder="localhost" class="input-grow" />
					<label for="mllp-port">{tr('comm.port')}</label>
					<input id="mllp-port" type="number" bind:value={mllpPort} class="input-sm" />
					<label for="mllp-timeout">{tr('comm.connectTimeout')}</label>
					<input id="mllp-timeout" type="number" bind:value={mllpTimeout} class="input-xs" />
					<span class="hint">s</span>
				</div>
				<div class="form-row">
					<label for="mllp-profile">{tr('comm.profile')}</label>
					<select id="mllp-profile" bind:value={mllpProfileId}
						onchange={() => applyMllpProfile(mllpProfileId)}
						style="min-width: 130px; padding: 4px 6px;">
						<option value="">—</option>
						{#each mllpProfiles as p (p.id)}
							<option value={p.id}>{p.name}</option>
						{/each}
					</select>
					{#if mllpProfileId}
						<button class="btn btn-sm" onclick={() => deleteProfile('mllp')}>{tr('comm.profileDelete')}</button>
					{/if}
					<input class="input-grow" bind:value={mllpProfileName}
						placeholder={tr('comm.profileNamePlaceholder')} />
					<button class="btn btn-sm" onclick={() => saveProfile('mllp')} disabled={!mllpProfileName.trim()}>
						{tr('comm.profileSave')}
					</button>
				</div>

				<button class="toggle-advanced" onclick={() => { mllpShowAdvanced = !mllpShowAdvanced; }}>
					{mllpShowAdvanced ? '\u25BC' : '\u25B6'} {tr('comm.advancedMllp')}
				</button>
				{#if mllpShowAdvanced}
					<div class="advanced-section">
						<div class="form-row">
							<label for="mllp-resptimeout">{tr('comm.responseTimeout')}</label>
							<input id="mllp-resptimeout" type="number" min={1} max={600} bind:value={mllpResponseTimeout} class="input-xs" />
							<span class="hint">s</span>
							<label for="mllp-encoding">{tr('comm.encoding')}</label>
							<select id="mllp-encoding" bind:value={mllpEncoding}
								style="min-width: 150px; padding: 4px 6px;">
								<option value="auto">{tr('comm.encAutoSend')}</option>
								<option value="UTF-8">UTF-8 ({tr('comm.encUnicode')})</option>
								<option value="ISO-8859-1">ISO-8859-1 ({tr('comm.encLatin1')})</option>
								<option value="ISO-8859-2">ISO-8859-2 ({tr('comm.encLatin2')})</option>
								<option value="ISO-8859-15">ISO-8859-15 ({tr('comm.encLatin9')})</option>
								<option value="windows-1252">windows-1252 ({tr('comm.encWesternEU')})</option>
								<option value="windows-1250">windows-1250 ({tr('comm.encCentralEU')})</option>
								<option value="windows-1251">windows-1251 ({tr('comm.encCyrillic')})</option>
								<option value="ASCII">ASCII (US)</option>
							</select>
						</div>
						<div class="form-row">
							<label for="mllp-startchar">{tr('comm.startBlock')}</label>
							<input id="mllp-startchar" bind:value={mllpStartChar} class="input-sm" title={tr('comm.startByteHint')} />
							<label for="mllp-endchar1">{tr('comm.endBlock')}</label>
							<input id="mllp-endchar1" bind:value={mllpEndChar1} class="input-sm" title={tr('comm.endByte1Hint')} />
							<label for="mllp-endchar2">{tr('comm.endCr')}</label>
							<input id="mllp-endchar2" bind:value={mllpEndChar2} class="input-sm" title={tr('comm.endByte2Hint')} />
						</div>
						<div class="form-row">
							<label for="mllp-retries">{tr('comm.retries')}</label>
							<input id="mllp-retries" type="number" min={0} max={10} bind:value={mllpRetries} class="input-xs" />
							<label for="mllp-retrydelay">{tr('comm.retryDelay')}</label>
							<input id="mllp-retrydelay" type="number" min={1} max={60} bind:value={mllpRetryDelay} class="input-xs" />
							<span class="hint">s</span>
						</div>
						<div class="setting-check">
							<label><input type="checkbox" bind:checked={mllpAutoAck} /> {tr('comm.listenAutoAck')}</label>
						</div>
					</div>
				{/if}

				<div class="section-label">{tr('comm.send')}</div>
				{#if !hasMessage}
					<div class="info-box">{tr('comm.noMessage')}</div>
				{:else}
					<div class="info-box ok">{tr('comm.willSend', { tab: activeTabLabel || tr('editor.untitled'), size: wireSize(currentMessage) })}</div>
				{/if}
				<div class="form-actions">
					<button class="btn btn-primary" onclick={handleMllpSend} disabled={mllpSending || !hasMessage}>
						{mllpSending ? tr('comm.sending') : tr('comm.sendViaMllp')}
					</button>
				</div>

				<div class="section-label">{tr('comm.ackGen')}</div>
				<div class="form-row">
					<label for="mllp-ackgen-code">{tr('comm.listenAckCode')}</label>
					<select id="mllp-ackgen-code" bind:value={ackGenCode}
						style="min-width: 130px; padding: 4px 6px;">
						<option value="AA">{tr('comm.listenAckAA')}</option>
						<option value="AE">{tr('comm.listenAckAE')}</option>
						<option value="AR">{tr('comm.listenAckAR')}</option>
					</select>
					<button class="btn" onclick={handleGenerateAck} disabled={!hasMessage}>
						{tr('comm.ackGenerate')}
					</button>
				</div>
				{#if ackGenError}
					<div class="info-box error">{ackGenError}</div>
				{/if}

				<div class="section-label">{tr('comm.listen')}</div>
				<div class="form-row">
					{#if !listenerStore.status.running}
						<button class="btn" onclick={handleListenStart}>
							{tr('comm.startListening')}
						</button>
						<label for="mllp-listen-port">{tr('comm.port')}</label>
						<input id="mllp-listen-port" type="number" min={0} max={65535} bind:value={mllpListenPort} class="input-sm"
							title={tr('comm.listenPortHint')} />
						<label for="mllp-listen-bind">{tr('comm.bind')}</label>
						<input id="mllp-listen-bind" type="text" bind:value={listenBindAddress} class="input-sm" placeholder="127.0.0.1" />
						<button class="btn-link" onclick={() => listenShowSettings = !listenShowSettings}>
							{listenShowSettings ? tr('comm.listenHideSettings') + ' ▲' : tr('comm.listenSettings') + ' ▼'}
						</button>
					{:else}
						<button class="btn btn-danger" onclick={handleListenStop}>
							{tr('comm.stopListening')}
						</button>
						<!-- The backend's status: with port 0 asked for, the port the
						     system gave, which is where a peer must connect. -->
						<span class="status-pill running">
							{tr('comm.listenStatus', {
								addr: listenHost(listenerStore.status.bind_address),
								port: listenerStore.status.port ?? '',
								count: listenerStore.received,
							})}
						</span>
					{/if}
				</div>

				{#if !listenerStore.status.running}
					<div class="form-row listen-bind-hint">
						{#if listenBindIsLocal}
							<span class="hint">{tr('comm.bindLocalHint')}</span>
							<button class="btn-link" onclick={() => (listenBindAddress = '0.0.0.0')}>
								{tr('comm.bindAllInterfaces')}
							</button>
						{:else}
							<span class="hint">{tr('comm.bindNetworkHint')}</span>
						{/if}
					</div>
				{/if}

				{#if listenFormError && !listenerStore.status.running}
					<div class="info-box error">{listenFormError}</div>
				{/if}

				{#if listenShowSettings && !listenerStore.status.running}
					<div class="advanced-options">
						<div class="form-row">
							<label for="mllp-listen-ack-code">{tr('comm.listenAckCode')}</label>
							<select id="mllp-listen-ack-code" bind:value={listenAckCode}
								style="min-width: 130px; padding: 4px 6px;">
								<option value="AA">{tr('comm.listenAckAA')}</option>
								<option value="AE">{tr('comm.listenAckAE')}</option>
								<option value="AR">{tr('comm.listenAckAR')}</option>
							</select>
						</div>
						<div class="form-row">
							<label for="mllp-listen-encoding">{tr('comm.encoding')}</label>
							<select id="mllp-listen-encoding" bind:value={listenEncoding}
								style="min-width: 150px; padding: 4px 6px;">
								<option value="auto">{tr('comm.encAutoListen')}</option>
								<option value="UTF-8">UTF-8 ({tr('comm.encUnicode')})</option>
								<option value="ISO-8859-1">ISO-8859-1 ({tr('comm.encLatin1')})</option>
								<option value="ISO-8859-2">ISO-8859-2 ({tr('comm.encLatin2')})</option>
								<option value="ISO-8859-15">ISO-8859-15 ({tr('comm.encLatin9')})</option>
								<option value="windows-1252">windows-1252 ({tr('comm.encWesternEU')})</option>
								<option value="windows-1250">windows-1250 ({tr('comm.encCentralEU')})</option>
								<option value="windows-1251">windows-1251 ({tr('comm.encCyrillic')})</option>
								<option value="ASCII">ASCII (US)</option>
							</select>
						</div>
						<div class="form-row">
							<label for="mllp-listen-read-timeout">{tr('comm.listenReadTimeout')}</label>
							<input id="mllp-listen-read-timeout" type="number" min={1} max={600}
								bind:value={listenReadTimeout} class="input-xs" />
							<span class="hint">s</span>
						</div>
						<div class="setting-check">
							<label><input type="checkbox" bind:checked={mllpAutoAck} /> {tr('comm.listenAutoAck')}</label>
						</div>
						<div class="setting-check">
							<label><input type="checkbox" bind:checked={listenerStore.autoOpen} /> {tr('comm.consoleAutoOpen')}</label>
						</div>
					</div>
				{/if}

				{#if listenerStore.error}
					<div class="result error">
						<div class="result-header"><span>{tr('comm.listenError')}</span></div>
						<div class="result-body">{listenerStore.error}</div>
					</div>
				{/if}

				<!-- Listener console: live log of received messages / errors -->
				{#if listenerStore.status.running || listenerStore.entries.length > 0}
					<div class="console">
						<div class="console-header">
							<span class="console-title">{tr('comm.console')}</span>
							<span class="console-count">{listenerStore.entries.length}</span>
							{@render ackFilterChips(ACK_FILTERS, consoleFilter, listenerStore.counts, false, (f) => { consoleFilter = f; })}
							<button class="btn btn-sm" onclick={() => listenerStore.clear()} disabled={listenerStore.entries.length === 0}>
								{tr('comm.consoleClear')}
							</button>
						</div>
						{#if consoleCapped}
							<div class="console-capped">{tr('comm.consoleCapped', { cap: CONSOLE_CAP, total: listenerStore.counts.all })}</div>
						{/if}
						{#if listenerStore.entries.length === 0}
							<div class="console-empty">{tr('comm.consoleEmpty')}</div>
						{:else}
							<div class="console-list">
								{#each visibleConsole as entry (entry.id)}
									{#if entry.kind === 'msg'}
										<button
											class="console-row"
											class:no-content={!entry.content}
											disabled={!entry.content}
											title={entry.content ? tr('comm.consoleOpenHint') : tr('comm.consoleEvicted')}
											onclick={() => entry.content && listenerStore.open(entry.content)}
										>
											<span class="c-time">{entry.time}</span>
											<span class="c-peer">{entry.peer}</span>
											<span class="c-bytes">{entry.bytes} B</span>
											<span class="c-ack" class:ack-ok={entry.ack === 'AA'} class:ack-err={entry.ack === 'AE' || entry.ack === 'AR'}>
												{entry.ack ?? '—'}
											</span>
											<span class="c-enc">{entry.encoding}</span>
											<span class="c-snippet">{entry.snippet}</span>
										</button>
									{:else if entry.kind === 'note'}
										<div class="console-row console-note">
											<span class="c-time">{entry.time}</span>
											<span class="c-note-text">{entry.text}</span>
										</div>
									{:else}
										<div class="console-row console-error">
											<span class="c-time">{entry.time}</span>
											<span class="c-err-text">{entry.text}</span>
										</div>
									{/if}
								{/each}
							</div>
						{/if}
					</div>
				{/if}

				{#if mllpResult}
					<!-- "OK" is the transport: the peer answered. A reply that is
					     not HL7, or the ACK of another message, accepts nothing
					     sent, and is not shown as a success. -->
					<div class="result" class:success={mllpResult.success && !mllpResult.reply_problem}
						class:warning={mllpResult.success && !!mllpResult.reply_problem}
						class:error={!mllpResult.success}>
						<div class="result-header">
							<span>{mllpResult.success ? 'OK' : 'FAILED'}</span>
							<span>{mllpHost}:{mllpPort}</span>
							{#if mllpResult.encoding}<span>{mllpResult.encoding}</span>{/if}
							<span>{mllpResult.response_time_ms}ms</span>
						</div>
						{#if mllpResult.error}
							<div class="result-error">{mllpResult.error}</div>
						{/if}
						{#if mllpResult.reply_problem}
							<div class="result-warning">{replyProblemText(mllpResult.reply_problem, tr)}</div>
						{/if}
						{#if mllpResult.response}
							<div class="result-label">{replyLabel(mllpResult.ack_code, mllpResult.reply_problem, tr)}</div>
							<pre class="result-body">{mllpResult.response}</pre>
						{/if}
					</div>
				{/if}
			</div>

		<!-- ==================== HTTP ==================== -->
		{:else if activeSubTab === 'http'}
			<div class="comm-form">
				<div class="section-label">{tr('comm.request')}</div>
				<div class="form-row">
					<select id="http-method" bind:value={httpMethod} class="input-method">
						<option>GET</option><option>POST</option><option>PUT</option><option>DELETE</option><option>PATCH</option>
					</select>
					<input bind:value={httpUrl} placeholder="https://server/fhir/Patient" class="input-grow" />
				</div>
				<div class="form-row">
					<label for="http-profile">{tr('comm.profile')}</label>
					<select id="http-profile" bind:value={httpProfileId}
						onchange={() => applyHttpProfile(httpProfileId)}
						style="min-width: 130px; padding: 4px 6px;">
						<option value="">—</option>
						{#each httpProfiles as p (p.id)}
							<option value={p.id}>{p.name}</option>
						{/each}
					</select>
					{#if httpProfileId}
						<button class="btn btn-sm" onclick={() => deleteProfile('http')}>{tr('comm.profileDelete')}</button>
					{/if}
					<input class="input-grow" bind:value={httpProfileName}
						placeholder={tr('comm.profileNamePlaceholder')} />
					<button class="btn btn-sm" onclick={() => saveProfile('http')} disabled={!httpProfileName.trim()}>
						{tr('comm.profileSave')}
					</button>
				</div>

				<button class="toggle-advanced" onclick={() => { httpShowAdvanced = !httpShowAdvanced; }}>
					{httpShowAdvanced ? '\u25BC' : '\u25B6'} {tr('comm.advancedHttp')}
				</button>
				{#if httpShowAdvanced}
					<div class="advanced-section">
						<div class="form-row">
							<label for="http-timeout">{tr('comm.timeout')}</label>
							<input id="http-timeout" type="number" min={1} max={300} bind:value={httpTimeout} class="input-xs" />
							<span class="hint">s</span>
						</div>
						<div class="setting-check">
							<label><input type="checkbox" bind:checked={httpFollowRedirects} /> {tr('comm.followRedirects')}</label>
						</div>
						<div class="form-row">
							<label for="http-auth">{tr('comm.auth')}</label>
							<select id="http-auth" bind:value={httpAuth} class="input-method">
								<option value="none">{tr('comm.authNone')}</option>
								<option value="basic">{tr('comm.authBasic')}</option>
								<option value="bearer">{tr('comm.authBearer')}</option>
							</select>
						</div>
						{#if httpAuth === 'basic'}
							<div class="form-row">
								<label for="http-user">{tr('comm.username')}</label>
								<input id="http-user" bind:value={httpAuthUser} class="input-grow" />
								<label for="http-pass">{tr('comm.password')}</label>
								<input id="http-pass" type="password" bind:value={httpAuthPass} class="input-grow" />
							</div>
						{:else if httpAuth === 'bearer'}
							<div class="form-row">
								<label for="http-token">{tr('comm.token')}</label>
								<input id="http-token" bind:value={httpAuthUser} placeholder={tr('comm.tokenPlaceholder')} class="input-grow" />
							</div>
						{/if}
					</div>
				{/if}

				<div class="section-label">{tr('comm.headers')}</div>
				<textarea bind:value={httpHeadersText} rows={2} placeholder="Content-Type: application/json" class="input-area"></textarea>
				<div class="section-label">{tr('comm.body')} <span class="hint">{tr('comm.bodyHint')}</span></div>
				<textarea bind:value={httpBody} rows={2} placeholder={tr('comm.bodyPlaceholder')} class="input-area"></textarea>

				{#if !httpBody.trim() && !methodSendsMessage(httpMethod)}
					<div class="info-box">{tr('comm.noBodyForMethod', { method: httpMethod })}</div>
				{:else if !httpBody.trim() && hasMessage}
					<div class="info-box ok">{tr('comm.willSend', { tab: activeTabLabel || tr('editor.untitled'), size: wireSize(currentMessage) })}</div>
				{:else if !httpBody.trim() && !hasMessage}
					<div class="info-box">{tr('comm.noBodyNoMessage')}</div>
				{/if}

				<div class="form-actions">
					<button class="btn btn-primary" onclick={handleHttpSend} disabled={httpSending}>
						{httpSending ? tr('comm.sending') : `${httpMethod} ${tr('comm.request')}`}
					</button>
				</div>

				{#if httpResult}
					{@const unfollowed = unfollowedRedirectText(httpResult.status_code, httpResult.headers['location'], httpResultFollowed, tr)}
					<div class="result" class:success={httpResult.success} class:error={!httpResult.success}>
						<div class="result-header">
							<span>{httpResult.status_code} {httpResult.status_text}</span>
							<span>{httpResult.response_time_ms}ms</span>
						</div>
						{#if httpResult.proxies?.length}
							<div class="result-proxy">{proxyText(httpResult.proxies, tr)}</div>
						{/if}
						{#if httpResult.final_url}
							<div class="result-redirect">{tr('comm.redirectedTo', { url: httpResult.final_url })}</div>
						{/if}
						{#if unfollowed}
							<div class="result-redirect">{unfollowed}</div>
						{/if}
						{#if httpResult.error}
							<div class="result-error">{sendErrorText(httpResult.error, httpResult.failure, tr)}</div>
						{/if}
						{#if Object.keys(httpResult.headers).length > 0}
							<details class="result-details">
								<summary>Response Headers ({Object.keys(httpResult.headers).length})</summary>
								<div class="result-headers">
									{#each Object.entries(httpResult.headers) as [k, v]}
										<div class="header-row"><span class="hk">{k}:</span> <span class="hv">{v}</span></div>
									{/each}
								</div>
							</details>
						{/if}
						{#if httpResult.body}
							<pre class="result-body">{httpResult.body.substring(0, 5000)}{httpResult.body.length > 5000 ? '\n...truncated...' : ''}</pre>
						{/if}
					</div>
				{/if}
			</div>

		<!-- ==================== SOAP ==================== -->
		{:else if activeSubTab === 'soap'}
			<div class="comm-form">
				<div class="section-label">{tr('comm.request')} <span class="hint">{tr('comm.soapEnterpriseHint')}</span></div>
				<div class="form-row">
					<select id="soap-version" bind:value={soapVersion} class="input-method" title={tr('comm.soapVersion')}>
						<option value="1.1">SOAP 1.1</option>
						<option value="1.2">SOAP 1.2</option>
					</select>
					<input bind:value={soapEndpoint} placeholder="http://server/hl7Service" class="input-grow" />
				</div>
				<div class="form-row">
					<label for="soap-action">{tr('comm.soapAction')}</label>
					<input id="soap-action" bind:value={soapAction} placeholder="urn:sendHL7Message" class="input-grow" />
				</div>
				<div class="form-row">
					<label for="soap-profile">{tr('comm.profile')}</label>
					<select id="soap-profile" bind:value={soapProfileId}
						onchange={() => applySoapProfile(soapProfileId)}
						style="min-width: 130px; padding: 4px 6px;">
						<option value="">—</option>
						{#each soapProfiles as p (p.id)}
							<option value={p.id}>{p.name}</option>
						{/each}
					</select>
					{#if soapProfileId}
						<button class="btn btn-sm" onclick={() => deleteProfile('soap')}>{tr('comm.profileDelete')}</button>
					{/if}
					<input class="input-grow" bind:value={soapProfileName}
						placeholder={tr('comm.profileNamePlaceholder')} />
					<button class="btn btn-sm" onclick={() => saveProfile('soap')} disabled={!soapProfileName.trim()}>
						{tr('comm.profileSave')}
					</button>
				</div>

				<button class="toggle-advanced" onclick={() => { soapShowAdvanced = !soapShowAdvanced; }}>
					{soapShowAdvanced ? '▼' : '▶'} {tr('comm.advancedSoap')}
				</button>
				{#if soapShowAdvanced}
					<div class="advanced-section">
						<div class="form-row">
							<label for="soap-timeout">{tr('comm.timeout')}</label>
							<input id="soap-timeout" type="number" min={1} max={300} bind:value={soapTimeout} class="input-xs" />
							<span class="hint">s</span>
						</div>
						<div class="setting-check">
							<label><input type="checkbox" bind:checked={soapUseWsSecurity} /> {tr('comm.soapWsSecurity')}</label>
						</div>
						{#if soapUseWsSecurity}
							<div class="form-row">
								<label for="soap-ws-user">{tr('comm.username')}</label>
								<input id="soap-ws-user" bind:value={soapWsUser} class="input-grow" />
								<label for="soap-ws-pass">{tr('comm.password')}</label>
								<input id="soap-ws-pass" type="password" bind:value={soapWsPass} class="input-grow" />
							</div>
						{/if}
						<div class="setting-check">
							<label><input type="checkbox" bind:checked={soapWsAddressing} /> {tr('comm.soapWsAddressing')}</label>
						</div>
						<div class="section-label">{tr('comm.soapTemplate')} <span class="hint">{tr('comm.soapTemplateHint')}</span></div>
						<textarea bind:value={soapTemplate} rows={3}
							placeholder={'<soap:Envelope ...><soap:Body>{payload}</soap:Body></soap:Envelope>'}
							class="input-area"></textarea>
					</div>
				{/if}

				<div class="section-label">{tr('comm.body')} <span class="hint">{tr('comm.bodyHint')}</span></div>
				<textarea bind:value={soapBody} rows={2} placeholder={tr('comm.bodyPlaceholder')} class="input-area"></textarea>

				{#if !soapBody.trim() && hasMessage}
					<div class="info-box ok">{tr('comm.willSend', { tab: activeTabLabel || tr('editor.untitled'), size: wireSize(currentMessage) })}</div>
				{:else if !soapBody.trim() && !hasMessage}
					<div class="info-box">{tr('comm.noBodyNoMessage')}</div>
				{/if}

				<div class="form-actions">
					<button class="btn btn-primary" onclick={handleSoapSend} disabled={soapSending || (!soapBody.trim() && !hasMessage)}>
						{soapSending ? tr('comm.sending') : tr('comm.sendViaSoap')}
					</button>
				</div>

				{#if soapResult}
					<div class="result" class:success={soapResult.success} class:error={!soapResult.success}>
						<div class="result-header">
							<span>{soapResult.status_code > 0 ? `HTTP ${soapResult.status_code}` : 'FAILED'}</span>
							<span>{soapResult.response_time_ms}ms</span>
						</div>
						{#if soapResult.proxy}
							<div class="result-proxy">{proxyText([soapResult.proxy], tr)}</div>
						{/if}
						{#if soapResult.template_doctype}
							<div class="result-warning">{tr('comm.soapTemplateDoctype')}</div>
						{/if}
						{#if soapResult.error}
							<div class="result-error">{sendErrorText(soapResult.error, soapResult.failure, tr)}</div>
						{/if}
						{#if soapResult.fault}
							<div class="result-label">{tr('comm.soapFault')}</div>
							<div class="result-error">{soapResult.fault.code}{soapResult.fault.code && soapResult.fault.reason ? ' — ' : ''}{soapResult.fault.reason}</div>
						{/if}
						{#if soapResult.body}
							<div class="result-label">{tr('comm.soapResponseBody')}</div>
							<pre class="result-body">{soapResult.body.substring(0, 5000)}{soapResult.body.length > 5000 ? '\n...truncated...' : ''}</pre>
						{/if}
					</div>
				{/if}
			</div>

		<!-- ==================== HISTORY ==================== -->
		{:else if activeSubTab === 'history'}
			<div class="history-container">
				<div class="history-list">
					{#if history.length === 0}
						<div class="comm-empty">{tr('comm.noHistory')}</div>
					{:else}
						<div class="history-toolbar">
							<span class="history-count">{tr('comm.entries', { count: history.length })}</span>
							{@render ackFilterChips(ACK_FILTERS, historyFilter, historyCounts, true, (f) => { historyFilter = f; })}
							<button class="btn btn-sm" onclick={handleClearHistory}>{tr('comm.clearHistory')}</button>
						</div>
						{#each visibleHistory as entry (entry.id)}
							<button
								class="history-row"
								class:selected={selectedHistoryId === entry.id}
								onclick={() => { selectedHistoryId = selectedHistoryId === entry.id ? null : entry.id; }}
							>
								<span class="h-type">{entry.profile_type.toUpperCase()}</span>
								<span class="h-dir">{entry.direction === 'send' ? '\u2191' : '\u2193'}</span>
								<span class="h-status" class:ok={entry.status.startsWith('OK') || entry.status.startsWith('2')} class:fail={isErrorStatus(entry.status)}>{entry.status}</span>
								{#if ackFamily(entry.ack_code)}
									<span class="c-ack" class:ack-ok={ackFamily(entry.ack_code) === 'AA'} class:ack-err={ackFamily(entry.ack_code) === 'AE' || ackFamily(entry.ack_code) === 'AR'}>{entry.ack_code}</span>
								{/if}
								<span class="h-target">{entry.target || entry.profile_name}</span>
								<span class="h-size">{formatBytes(entry.size_bytes)}</span>
								<span class="h-time">{entry.response_time_ms}ms</span>
								<span class="h-ts">{formatTimestamp(entry.timestamp)}</span>
							</button>
						{/each}
					{/if}
				</div>
				{#if selectedHistory}
					<div class="history-detail">
						<div class="detail-header">{tr('comm.requestDetail')}</div>
						<div class="detail-grid">
							<span class="dl">{tr('comm.protocol')}</span><span class="dv">{selectedHistory.profile_type.toUpperCase()}</span>
							<span class="dl">{tr('comm.direction')}</span><span class="dv">{selectedHistory.direction === 'send' ? tr('comm.outgoing') : tr('comm.incoming')}</span>
							<span class="dl">{tr('comm.target')}</span><span class="dv">{selectedHistory.target || selectedHistory.profile_name}</span>
							{#if selectedHistory.target && selectedHistory.direction === 'send' && selectedHistory.profile_name !== selectedHistory.target}
								<span class="dl">{tr('comm.historyTab')}</span><span class="dv">{selectedHistory.profile_name}</span>
							{/if}
							{#if selectedHistory.size_bytes}
								<span class="dl">{tr('comm.size')}</span><span class="dv">{tr('comm.sizeBytes', { size: selectedHistory.size_bytes })}</span>
							{/if}
							<span class="dl">{tr('comm.status')}</span><span class="dv">{selectedHistory.status}{ackFamily(selectedHistory.ack_code) ? ` · ACK ${selectedHistory.ack_code}` : ''}</span>
							<span class="dl">{tr('comm.responseTime')}</span><span class="dv">{selectedHistory.response_time_ms}ms</span>
							<span class="dl">{tr('comm.timestamp')}</span><span class="dv">{formatTimestamp(selectedHistory.timestamp)}</span>
						</div>
						{#if selectedHistory.request || selectedHistory.response}
							{#if selectedHistory.content_preview}
								<div class="detail-header">{tr('comm.contentPreview')}</div>
								<pre class="detail-body">{selectedHistory.content_preview}</pre>
							{/if}
							<div class="detail-header">{tr('comm.request')}</div>
							<pre class="detail-body">{(selectedHistory.request ?? '').replace(/\r(?!\n)/g, '\n')}</pre>
							<div class="detail-header">{tr('comm.historyResponse')}</div>
							<pre class="detail-body">{(selectedHistory.response ?? '').replace(/\r(?!\n)/g, '\n')}</pre>
						{:else}
							<!-- Entries from older versions kept only a preview. -->
							<div class="detail-header">{tr('comm.contentPreview')}</div>
							<pre class="detail-body">{selectedHistory.content_preview}</pre>
						{/if}
					</div>
				{/if}
			</div>
		{/if}
	</div>
</div>

<style>
	.comm-panel { display: flex; flex-direction: column; height: 100%; background: var(--color-bg-secondary); font-size: 12px; overflow: hidden; }

	/* Tabs */
	.comm-tabs { display: flex; align-items: center; border-bottom: 1px solid var(--color-border); flex-shrink: 0; padding-right: 8px; }
	.comm-tab { padding: 5px 14px; background: none; border: none; color: var(--color-text-secondary); font-size: 11px; font-family: inherit; cursor: pointer; border-bottom: 2px solid transparent; }
	.comm-tab.active { color: var(--color-text-primary); border-bottom-color: var(--color-accent); }
	.tab-message-info { margin-left: auto; font-size: 10px; }
	.msg-indicator { background: var(--color-bg-tertiary); padding: 2px 8px; border-radius: 10px; color: var(--color-success); }
	.msg-indicator.empty { color: var(--color-text-secondary); opacity: 0.5; }

	/* Content */
	.comm-content { flex: 1; overflow-y: auto; padding: 8px 10px; }
	.comm-form { display: flex; flex-direction: column; gap: 5px; }
	.section-label { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.5px; color: var(--color-text-secondary); margin-top: 4px; }
	.section-label .hint { font-weight: 400; text-transform: none; letter-spacing: 0; opacity: 0.6; }

	/* Form elements */
	.form-row { display: flex; gap: 6px; align-items: center; }
	.form-row label { font-size: 10px; color: var(--color-text-secondary); white-space: nowrap; }
	.form-row input, .form-row select, .input-area { padding: 4px 6px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-family: 'JetBrains Mono', monospace; font-size: 11px; }
	.input-grow { flex: 1; }
	.input-sm { width: 80px; }
	.input-xs { width: 55px; }
	.input-method { width: 80px; }
	.input-area { width: 100%; resize: vertical; font-size: 11px; }
	.info-box { padding: 4px 8px; border-radius: 3px; font-size: 11px; background: var(--color-bg-tertiary); color: var(--color-text-secondary); border-left: 3px solid var(--color-border); }
	.info-box.ok { border-left-color: var(--color-success); color: var(--color-text-primary); }
	.info-box.error { border-left-color: var(--color-error); color: var(--color-error); }
	.form-actions { display: flex; gap: 6px; align-items: center; margin-top: 2px; }
	.separator { color: var(--color-border); margin: 0 2px; }

	/* Buttons */
	.btn { padding: 4px 10px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 11px; font-family: inherit; cursor: pointer; white-space: nowrap; }
	.btn:hover { background: var(--color-border); }
	.btn:disabled { opacity: 0.4; cursor: not-allowed; }
	.btn-primary { background: var(--color-accent); color: var(--color-bg-primary); border-color: var(--color-accent); }
	.btn-primary:hover:not(:disabled) { opacity: 0.9; }
	.btn-sm { padding: 2px 8px; font-size: 10px; }

	/* Results */
	.result { margin-top: 6px; border: 1px solid var(--color-border); border-radius: 4px; overflow: hidden; }
	.result.success { border-color: var(--color-success); }
	.result.error { border-color: var(--color-error); }
	.result-header { display: flex; justify-content: space-between; padding: 4px 8px; background: var(--color-bg-tertiary); font-weight: 600; font-size: 11px; gap: 12px; }
	.result.success .result-header { color: var(--color-success); }
	.result.error .result-header { color: var(--color-error); }
	.result.warning { border-color: var(--color-warning); }
	.result.warning .result-header { color: var(--color-warning); }
	.result-warning { padding: 4px 8px; color: var(--color-warning); font-size: 11px; }
	.result-redirect { font-size: 11px; color: var(--color-warning); padding: 2px 8px; word-break: break-all; }
	.result-proxy { font-size: 11px; color: var(--color-text-secondary); padding: 2px 8px; word-break: break-all; }
	.result-error { padding: 4px 8px; color: var(--color-error); font-size: 11px; }
	.result-label { padding: 3px 8px; font-size: 10px; font-weight: 600; text-transform: uppercase; color: var(--color-text-secondary); background: var(--color-bg-primary); }
	.result-body { padding: 4px 8px; margin: 0; font-size: 11px; font-family: 'JetBrains Mono', monospace; white-space: pre-wrap; word-break: break-all; max-height: 150px; overflow-y: auto; color: var(--color-text-primary); }
	.result-details { border-top: 1px solid var(--color-border); }
	.result-details summary { padding: 3px 8px; font-size: 10px; cursor: pointer; color: var(--color-text-secondary); }
	.result-headers { padding: 2px 8px 4px; }
	.header-row { font-size: 10px; font-family: 'JetBrains Mono', monospace; }
	.hk { color: var(--color-accent); }
	.hv { color: var(--color-text-secondary); }

	/* History */
	.history-container { display: flex; flex-direction: column; gap: 6px; height: 100%; }
	.history-list { flex: 1; overflow-y: auto; }
	.history-toolbar { display: flex; justify-content: space-between; align-items: center; padding: 2px 0; }
	.history-count { font-size: 10px; color: var(--color-text-secondary); }
	.history-row { display: flex; gap: 6px; align-items: center; width: 100%; padding: 4px 6px; background: none; border: none; border-bottom: 1px solid var(--color-border); font-size: 11px; font-family: inherit; text-align: left; cursor: pointer; color: var(--color-text-primary); }
	.history-row:hover { background: var(--color-bg-tertiary); }
	.history-row.selected { background: var(--color-bg-tertiary); border-left: 2px solid var(--color-accent); }
	.h-type { font-weight: 700; width: 36px; flex-shrink: 0; color: var(--color-accent); font-family: 'JetBrains Mono', monospace; font-size: 10px; }
	.h-dir { width: 14px; flex-shrink: 0; }
	.h-status { width: 70px; flex-shrink: 0; font-weight: 600; font-family: 'JetBrains Mono', monospace; font-size: 10px; }
	.h-status.ok { color: var(--color-success); }
	.h-status.fail { color: var(--color-error); }
	.h-target { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--color-text-secondary); }
	.h-size { width: 56px; flex-shrink: 0; text-align: right; color: var(--color-text-secondary); font-family: 'JetBrains Mono', monospace; font-size: 10px; }
	.h-time { width: 50px; flex-shrink: 0; text-align: right; color: var(--color-text-secondary); font-family: 'JetBrains Mono', monospace; font-size: 10px; }
	.h-ts { width: 130px; flex-shrink: 0; text-align: right; font-size: 10px; color: var(--color-text-secondary); }

	/* History detail */
	.history-detail { border-top: 1px solid var(--color-border); padding-top: 6px; flex-shrink: 0; max-height: 50%; overflow-y: auto; }
	.detail-header { font-size: 10px; font-weight: 700; text-transform: uppercase; color: var(--color-text-secondary); margin-bottom: 4px; }
	.detail-grid { display: grid; grid-template-columns: 100px 1fr; gap: 2px 8px; font-size: 11px; margin-bottom: 8px; }
	.dl { color: var(--color-text-secondary); }
	.dv { color: var(--color-text-primary); font-family: 'JetBrains Mono', monospace; }
	.detail-body { font-size: 11px; font-family: 'JetBrains Mono', monospace; white-space: pre-wrap; word-break: break-all; margin: 0; padding: 4px; background: var(--color-bg-primary); border-radius: 3px; max-height: 160px; overflow-y: auto; color: var(--color-text-primary); }
	.comm-empty { padding: 16px; text-align: center; color: var(--color-text-secondary); font-style: italic; }

	/* Outcome filter chips (console + history) */
	.ack-filters { display: flex; gap: 3px; flex-wrap: wrap; }
	.ack-chip { display: inline-flex; align-items: center; gap: 4px; padding: 0 6px; border: 1px solid var(--color-border); border-radius: 9px; background: none; color: var(--color-text-secondary); font-family: 'JetBrains Mono', monospace; font-size: 10px; line-height: 16px; cursor: pointer; }
	.ack-chip:hover { background: var(--color-bg-tertiary); }
	.ack-chip.active { background: var(--color-bg-primary); color: var(--color-text-primary); border-color: var(--color-accent); }
	.ack-chip.ok { color: var(--color-success); }
	.ack-chip.err { color: var(--color-error); }
	.ack-chip:disabled { opacity: 0.45; cursor: default; }
	.ack-chip .n { opacity: 0.8; }

	/* Listener console */
	.console { margin-top: 6px; border: 1px solid var(--color-border); border-radius: 4px; overflow: hidden; }
	.console-header { display: flex; align-items: center; gap: 8px; padding: 4px 8px; background: var(--color-bg-tertiary); }
	.console-title { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.5px; color: var(--color-text-secondary); }
	.console-count { font-size: 10px; color: var(--color-text-secondary); background: var(--color-bg-primary); padding: 0 6px; border-radius: 8px; }
	.console-header .btn-sm { margin-left: auto; }
	.console-empty { padding: 10px; text-align: center; font-style: italic; font-size: 11px; color: var(--color-text-secondary); }
	.console-capped { padding: 3px 8px; font-size: 10px; color: var(--color-text-secondary); border-bottom: 1px solid var(--color-border); }
	.console-list { max-height: 180px; overflow-y: auto; }
	.console-row { display: flex; align-items: center; gap: 8px; width: 100%; padding: 3px 8px; background: none; border: none; border-bottom: 1px solid var(--color-border); font-family: 'JetBrains Mono', monospace; font-size: 10px; text-align: left; cursor: pointer; color: var(--color-text-primary); white-space: nowrap; overflow: hidden; }
	.console-row:hover { background: var(--color-bg-tertiary); }
	.console-row:last-child { border-bottom: none; }
	.c-time { flex-shrink: 0; color: var(--color-text-secondary); }
	.c-peer { flex-shrink: 0; color: var(--color-accent); min-width: 110px; }
	.c-bytes { flex-shrink: 0; color: var(--color-text-secondary); min-width: 50px; text-align: right; }
	.c-ack { flex-shrink: 0; min-width: 26px; text-align: center; font-weight: 700; color: var(--color-text-secondary); border: 1px solid var(--color-border); border-radius: 3px; padding: 0 3px; }
	.c-ack.ack-ok { color: var(--color-success); border-color: var(--color-success); }
	.c-ack.ack-err { color: var(--color-error); border-color: var(--color-error); }
	.c-enc { flex-shrink: 0; color: var(--color-text-secondary); opacity: 0.7; }
	.c-snippet { overflow: hidden; text-overflow: ellipsis; color: var(--color-text-secondary); }
	.console-row.no-content { cursor: default; opacity: 0.55; }
	.console-error { cursor: default; }
	.c-err-text { color: var(--color-error); overflow: hidden; text-overflow: ellipsis; }
	.console-note { cursor: default; }
	.c-note-text { color: var(--color-text-secondary); overflow: hidden; text-overflow: ellipsis; }

	/* Advanced toggle */
	.toggle-advanced { background: none; border: none; color: var(--color-accent); font-size: 11px; font-family: inherit; cursor: pointer; padding: 3px 0; text-align: left; }
	.toggle-advanced:hover { text-decoration: underline; }
	.advanced-section { padding: 6px 0 6px 12px; border-left: 2px solid var(--color-accent); margin: 2px 0; display: flex; flex-direction: column; gap: 5px; }
	.setting-check { margin: 2px 0; }
	.setting-check label { font-size: 11px; color: var(--color-text-primary); display: flex; align-items: center; gap: 5px; cursor: pointer; }
	.setting-check input[type="checkbox"] { accent-color: var(--color-accent); }
</style>
