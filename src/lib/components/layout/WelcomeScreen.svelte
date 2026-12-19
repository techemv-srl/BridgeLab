<script lang="ts">
	import { t, subscribeLocale } from '#lib/i18n/index.ts';
	import { shortcutStore, displayKeys } from '#lib/stores/shortcuts.svelte.ts';
	import { fileOpsStore } from '#lib/stores/file-ops.svelte.ts';
	// A backslash separates folders only in a Windows path: on Linux and
	// macOS it is part of the name, which the list used to cut there.
	import { baseName } from '#lib/paths.ts';

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }

	interface Props {
		onOpenFile: () => void;
		onNewFromTemplate: () => void;
		onShowSamples: () => void;
		onShowTestCases: () => void;
		onShowHelp: () => void;
		onNewTab: () => void;
		onOpenRecentFile: (path: string) => void;
		/** Discovery cards: open the distinguishing features directly. */
		onShowGenerate: () => void;
		onShowBatchAnonymize: () => void;
		onShowCommunication: () => void;
		onShowSchemaExport: () => void;
	}

	let {
		onOpenFile, onNewFromTemplate, onShowSamples, onShowTestCases, onShowHelp, onNewTab, onOpenRecentFile,
		onShowGenerate, onShowBatchAnonymize, onShowCommunication, onShowSchemaExport,
	}: Props = $props();

	// `pro` means the dialog behind the card cannot be used at all without a
	// licence. XSD export is not one of those: four v2.5 messages export in
	// every tier, and the dialog marks each version and message that needs Pro
	// on the option itself — so a blanket badge here would contradict both the
	// card's own description and what the user sees one click later.
	const discoverCards = [
		{ icon: '⚗', key: 'generator', pro: false, action: () => onShowGenerate() },
		{ icon: '🛡', key: 'anonymize', pro: true, action: () => onShowBatchAnonymize() },
		{ icon: '⇄', key: 'listener', pro: true, action: () => onShowCommunication() },
		{ icon: '⬡', key: 'xsd', pro: false, action: () => onShowSchemaExport() },
	];
</script>

<div class="welcome">
	<div class="welcome-card">
		<div class="welcome-title">{tr('welcome.title')}</div>
		<div class="welcome-subtitle">{tr('welcome.subtitle')}</div>
		<div class="welcome-actions">
			<!-- The key each action has now: none for an action the user
			     left without one (the default would do nothing). -->
			<button class="welcome-action" onclick={onOpenFile}>
				<span class="wa-label">{tr('welcome.open')}</span>
				{#if shortcutStore.get('file.open')}<kbd>{displayKeys(shortcutStore.get('file.open'))}</kbd>{/if}
			</button>
			<button class="welcome-action" onclick={onNewFromTemplate}>
				<span class="wa-label">{tr('welcome.template')}</span>
				{#if shortcutStore.get('file.newFromTemplate')}<kbd>{displayKeys(shortcutStore.get('file.newFromTemplate'))}</kbd>{/if}
			</button>
			<button class="welcome-action" onclick={onShowSamples}>
				<span class="wa-label">{tr('welcome.samples')}</span>
			</button>
			<button class="welcome-action" onclick={onShowTestCases}>
				<span class="wa-label">{tr('welcome.testCases')}</span>
				{#if shortcutStore.get('file.testCases')}<kbd>{displayKeys(shortcutStore.get('file.testCases'))}</kbd>{/if}
			</button>
			<button class="welcome-action" onclick={onShowHelp}>
				<span class="wa-label">{tr('welcome.manual')}</span>
				<kbd>F1</kbd>
			</button>
			<button class="welcome-action" onclick={onNewTab}>
				<span class="wa-label">{tr('welcome.blank')}</span>
			</button>
		</div>
		<div class="welcome-paste-hint">{tr('welcome.pasteHint', { keys: displayKeys('Ctrl+V') })}</div>

		<div class="welcome-discover">
			<div class="welcome-recent-title">{tr('welcome.discover')}</div>
			<div class="discover-grid">
				{#each discoverCards as card (card.key)}
					<button class="discover-card" onclick={card.action}>
						<span class="dc-head">
							<span class="dc-icon" aria-hidden="true">{card.icon}</span>
							<span class="dc-title">{tr(`welcome.card.${card.key}`)}</span>
							{#if card.pro}<span class="dc-pro">PRO</span>{/if}
						</span>
						<span class="dc-desc">{tr(`welcome.card.${card.key}Desc`)}</span>
					</button>
				{/each}
			</div>
		</div>
		{#if fileOpsStore.recentFiles.length > 0}
			<div class="welcome-recent">
				<div class="welcome-recent-title">{tr('menu.file.recent')}</div>
				{#each fileOpsStore.recentFiles.slice(0, 6) as rf (rf.path)}
					<button class="welcome-recent-item" onclick={() => onOpenRecentFile(rf.path)} title={rf.path}>
						{baseName(rf.path)}
						<span class="wr-path">{rf.path}</span>
					</button>
				{/each}
			</div>
		{/if}
	</div>
</div>

<style>
	.welcome {
		display: flex;
		height: 100%;
		overflow-y: auto;
		background: var(--color-bg-primary);
	}

	.welcome-card {
		/* margin:auto centers the card when it fits and falls back to
		   top-aligned (fully scrollable) when it is taller than the
		   viewport — align-items:center would cut off the top. */
		margin: auto;
		max-width: 460px;
		width: 100%;
		padding: 32px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.welcome-title { font-size: 22px; font-weight: 700; color: var(--color-text-primary); }
	.welcome-subtitle { font-size: 13px; color: var(--color-text-secondary); margin-bottom: 6px; }

	.welcome-actions { display: flex; flex-direction: column; gap: 6px; }
	.welcome-action {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 9px 14px;
		border: 1px solid var(--color-border);
		border-radius: 6px;
		background: var(--color-bg-secondary);
		color: var(--color-text-primary);
		font-size: 13px;
		font-family: inherit;
		cursor: pointer;
		text-align: left;
	}
	.welcome-action:hover { background: var(--color-bg-tertiary); border-color: var(--color-accent); }
	.welcome-action kbd {
		padding: 1px 8px;
		border: 1px solid var(--color-border);
		border-bottom-width: 2px;
		border-radius: 4px;
		background: var(--color-bg-tertiary);
		font-family: 'JetBrains Mono', monospace;
		font-size: 10px;
		color: var(--color-text-secondary);
	}

	.welcome-paste-hint { font-size: 11px; color: var(--color-text-secondary); font-style: italic; text-align: center; }

	.welcome-discover { display: flex; flex-direction: column; gap: 6px; margin-top: 4px; }
	.discover-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
	.discover-card {
		display: flex;
		flex-direction: column;
		gap: 3px;
		padding: 8px 10px;
		border: 1px solid var(--color-border);
		border-radius: 6px;
		background: var(--color-bg-secondary);
		color: var(--color-text-primary);
		font-family: inherit;
		cursor: pointer;
		text-align: left;
	}
	.discover-card:hover { background: var(--color-bg-tertiary); border-color: var(--color-accent); }
	.dc-head { display: flex; align-items: center; gap: 6px; }
	.dc-icon { font-size: 13px; }
	.dc-title { font-size: 12px; font-weight: 600; }
	.dc-pro {
		margin-left: auto;
		padding: 0 5px;
		border-radius: 3px;
		background: var(--color-accent);
		color: var(--color-bg-primary);
		font-size: 9px;
		font-weight: 700;
		letter-spacing: 0.5px;
	}
	.dc-desc { font-size: 10px; color: var(--color-text-secondary); line-height: 1.35; }

	.welcome-recent { display: flex; flex-direction: column; gap: 2px; margin-top: 4px; }
	.welcome-recent-title { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.5px; color: var(--color-text-secondary); margin-bottom: 4px; }
	.welcome-recent-item {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 1px;
		padding: 5px 10px;
		border: none;
		border-radius: 4px;
		background: none;
		color: var(--color-accent);
		font-size: 12px;
		font-family: inherit;
		cursor: pointer;
		text-align: left;
		overflow: hidden;
	}
	.welcome-recent-item:hover { background: var(--color-bg-tertiary); }
	.wr-path { font-size: 10px; color: var(--color-text-secondary); max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
