<script lang="ts">
	import { t, subscribeLocale, getLocale } from '#lib/i18n/index.ts';
	import { openPricing } from '#lib/licensing/pricing.ts';
	import type { RecentFile } from '#lib/ipc/database.ts';
	import { shortcutStore, displayKeys, isMacPlatform } from '#lib/stores/shortcuts.svelte.ts';

	/** Get current key combination for a shortcut id. */
	function sc(id: string): string {
		return displayKeys(shortcutStore.get(id));
	}
	// Redo is Cmd+Shift+Z on macOS (what the editor binds there).
	const redoKeys = isMacPlatform() ? 'Ctrl+Shift+Z' : 'Ctrl+Y';

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') {
		subscribeLocale(() => { localeVersion++; });
	}
	function tr(key: string, params?: Record<string, string | number>): string {
		void localeVersion;
		return t(key, params);
	}

	interface Props {
		recentFiles: RecentFile[];
		theme: string;
		showTree: boolean;
		showInspector: boolean;
		showSchemaFields: boolean;
		onOpenFile: () => void;
		onSave: () => void;
		onSaveAs: () => void;
		onCloseTab: () => void;
		onCloseAllTabs: () => void;
		onClearRecent: () => void;
		onOpenRecentFile: (path: string) => void;
		onNewFromTemplate: () => void;
		onShowSamples: () => void;
		onShowTestCases: () => void;
		onParse: () => void;
		onValidate: () => void;
		onToggleTree: () => void;
		onToggleInspector: () => void;
		onToggleSchemaFields: () => void;
		onToggleValidation: () => void;
		onToggleCommunication: () => void;
		onAnonymize: () => void;
		onShowBundleVisualizer: () => void;
		/** Tools → Convert to FHIR R4 (Pro: Community gets the upgrade dialog). */
		onConvertToFhir: () => void;
		onToggleFhirPath: () => void;
		onToggleSegmentGrid: () => void;
		onToggleInterpretation: () => void;
		onToggleMessageList: () => void;
		onToggleConversion: () => void;
		onNextMessage: () => void;
		onPreviousMessage: () => void;
		onCopyFull: () => void;
		onCopyTruncated: () => void;
		onExportJson: () => void;
		onExportCsv: () => void;
		onExportXsd: () => void;
		onShowFhirRules: () => void;
		onShowFhirPackages: () => void;
		onCompareMessages: () => void;
		onBatchValidate: () => void;
		onBatchAnonymize: () => void;
		onGenerateMessages: () => void;
		onSetTheme: (theme: string) => void;
		onSetLanguage: (lang: string) => void;
		/** Edit menu: run on whatever had the focus before the menu opened. */
		onEditCommand: (cmd: 'undo' | 'redo' | 'cut' | 'copy' | 'paste') => void;
		onShowSettings: () => void;
		onShowShortcuts: () => void;
		onCheckUpdates: () => void;
		onShowHelp: () => void;
		onShowActivation: () => void;
		onShowAbout: () => void;
	}

	let {
		recentFiles,
		theme,
		showTree,
		showInspector,
		showSchemaFields,
		onOpenFile,
		onSave,
		onSaveAs,
		onCloseTab,
		onCloseAllTabs,
		onClearRecent,
		onOpenRecentFile,
		onNewFromTemplate,
		onShowSamples,
		onShowTestCases,
		onParse,
		onValidate,
		onToggleTree,
		onToggleInspector,
		onToggleSchemaFields,
		onToggleValidation,
		onToggleCommunication,
		onAnonymize,
		onShowBundleVisualizer,
		onConvertToFhir,
		onToggleFhirPath,
		onToggleSegmentGrid,
		onToggleInterpretation,
		onToggleMessageList,
		onToggleConversion,
		onNextMessage,
		onPreviousMessage,
		onCopyFull,
		onCopyTruncated,
		onExportJson,
		onExportCsv,
		onExportXsd,
		onShowFhirRules,
		onShowFhirPackages,
		onCompareMessages,
		onBatchValidate,
		onBatchAnonymize,
		onGenerateMessages,
		onSetTheme,
		onSetLanguage,
		onEditCommand,
		onShowSettings,
		onShowShortcuts,
		onCheckUpdates,
		onShowHelp,
		onShowActivation,
		onShowAbout,
	}: Props = $props();

	let openMenu = $state<string | null>(null);

	function toggleMenu(name: string) {
		openMenu = openMenu === name ? null : name;
	}

	function hoverMenu(name: string) {
		// Only switch menu on hover if one is already open (standard menubar UX)
		if (openMenu !== null && openMenu !== name) {
			openMenu = name;
		}
	}

	function closeMenu() {
		openMenu = null;
	}

	function menuAction(fn: () => void) {
		fn();
		closeMenu();
	}

	// Checked mark on the language in use.
	let locale = $derived.by(() => { void localeVersion; return getLocale(); });
	const languages = [
		{ code: 'en', name: 'English' },
		{ code: 'it', name: 'Italiano' },
		{ code: 'fr', name: 'Français' },
		{ code: 'es', name: 'Español' },
		{ code: 'de', name: 'Deutsch' },
	];

	/** Clicking the menu must not take the focus (and the selection) away
	 *  from the editor or text field the Edit commands act on. */
	function keepFocus(e: MouseEvent) {
		e.preventDefault();
	}
</script>

<svelte:window onclick={closeMenu} />

<div class="menubar" role="menubar" tabindex="-1" onmousedown={keepFocus}>
	<!-- File Menu -->
	<div class="menu-wrapper">
		<button
			class="menu-trigger"
			class:active={openMenu === 'file'}
			onclick={(e) => { e.stopPropagation(); toggleMenu('file'); }}
			onmouseenter={() => hoverMenu('file')}
		>
			{tr('menu.file')}
		</button>
		{#if openMenu === 'file'}
			<div class="menu-dropdown" onclick={(e) => e.stopPropagation()}>
				<button class="menu-item" onclick={() => menuAction(onNewFromTemplate)}>
					<span>{tr('tmpl.title')}...</span>
					<span class="shortcut">{sc('file.newFromTemplate')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onShowSamples)}>
					<span>{tr('samples.title')}...</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onShowTestCases)}>
					<span>{tr('tc.title')}...</span>
					<span class="shortcut">{sc('file.testCases')}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(onOpenFile)}>
					<span>{tr('menu.file.open')}</span>
					<span class="shortcut">{sc('file.open')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onSave)}>
					<span>{tr('menu.file.save')}</span>
					<span class="shortcut">{sc('file.save')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onSaveAs)}>
					<span>{tr('menu.file.saveAs')}</span>
					<span class="shortcut">{sc('file.saveAs')}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(onCloseTab)}>
					<span>{tr('menu.file.close')}</span>
					<span class="shortcut">{sc('file.closeTab')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onCloseAllTabs)}>
					<span>{tr('menu.file.closeAll')}</span>
				</button>
				<div class="menu-separator"></div>
				{#if recentFiles.length > 0}
					<div class="menu-label">{tr('menu.file.recent')}</div>
					{#each recentFiles.slice(0, 8) as file}
						<button
							class="menu-item recent-item"
							onclick={() => menuAction(() => onOpenRecentFile(file.path))}
							title={file.path}
						>
							<span>{file.filename}</span>
						</button>
					{/each}
					<div class="menu-separator"></div>
					<button class="menu-item" onclick={() => menuAction(onClearRecent)}>
						<span>{tr('menu.file.clearRecent')}</span>
					</button>
				{:else}
					<div class="menu-label menu-empty">{tr('menu.file.recent')}: —</div>
				{/if}
			</div>
		{/if}
	</div>

	<!-- Edit Menu -->
	<div class="menu-wrapper">
		<button
			class="menu-trigger"
			class:active={openMenu === 'edit'}
			onclick={(e) => { e.stopPropagation(); toggleMenu('edit'); }}
			onmouseenter={() => hoverMenu('edit')}
		>
			{tr('menu.edit')}
		</button>
		{#if openMenu === 'edit'}
			<div class="menu-dropdown" onclick={(e) => e.stopPropagation()}>
				<button class="menu-item" onclick={() => menuAction(() => onEditCommand('undo'))}>
					<span>{tr('menu.edit.undo')}</span>
					<span class="shortcut">{displayKeys('Ctrl+Z')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(() => onEditCommand('redo'))}>
					<span>{tr('menu.edit.redo')}</span>
					<span class="shortcut">{displayKeys(redoKeys)}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(() => onEditCommand('cut'))}>
					<span>{tr('menu.edit.cut')}</span>
					<span class="shortcut">{displayKeys('Ctrl+X')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(() => onEditCommand('copy'))}>
					<span>{tr('menu.edit.copy')}</span>
					<span class="shortcut">{displayKeys('Ctrl+C')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(() => onEditCommand('paste'))}>
					<span>{tr('menu.edit.paste')}</span>
					<span class="shortcut">{displayKeys('Ctrl+V')}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(onShowSettings)}>
					<span>{tr('menu.edit.settings')}</span>
					<span class="shortcut">{sc('edit.settings')}</span>
				</button>
			</div>
		{/if}
	</div>

	<!-- View Menu -->
	<div class="menu-wrapper">
		<button
			class="menu-trigger"
			class:active={openMenu === 'view'}
			onclick={(e) => { e.stopPropagation(); toggleMenu('view'); }}
			onmouseenter={() => hoverMenu('view')}
		>
			{tr('menu.view')}
		</button>
		{#if openMenu === 'view'}
			<div class="menu-dropdown" onclick={(e) => e.stopPropagation()}>
				<button class="menu-item" class:checked={showTree} onclick={() => menuAction(onToggleTree)}>
					<span>{tr('menu.view.tree')}</span>
					<span class="shortcut">{sc('view.toggleTree')}</span>
				</button>
				<button class="menu-item" class:checked={showInspector} onclick={() => menuAction(onToggleInspector)}>
					<span>{tr('inspector.title')}</span>
				</button>
				<button class="menu-item" class:checked={showSchemaFields} onclick={() => menuAction(onToggleSchemaFields)}>
					<span>{tr('view.schemaFields')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onToggleValidation)}>
					<span>{tr('panel.validation')}</span>
					<span class="shortcut">{sc('view.toggleValidation')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onToggleSegmentGrid)}>
					<span>{tr('panel.segments')}</span>
					<span class="shortcut">{sc('view.toggleSegmentGrid')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onToggleInterpretation)}>
					<span>{tr('panel.interpretation')}</span>
					<span class="shortcut">{sc('view.toggleInterpretation')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onToggleMessageList)}>
					<span>{tr('panel.messages')}</span>
					<span class="shortcut">{sc('view.toggleMessageList')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onToggleConversion)}>
					<span>{tr('panel.conversion')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onNextMessage)}>
					<span>{tr('menu.view.nextMessage')}</span>
					<span class="shortcut">{sc('view.nextMessage')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onPreviousMessage)}>
					<span>{tr('menu.view.previousMessage')}</span>
					<span class="shortcut">{sc('view.previousMessage')}</span>
				</button>
				<div class="menu-separator"></div>
				<div class="menu-label">{tr('menu.view.theme')}</div>
				<button class="menu-item" class:checked={theme === 'dark'} onclick={() => menuAction(() => onSetTheme('dark'))}>
					<span>{tr('menu.view.theme.dark')}</span>
				</button>
				<button class="menu-item" class:checked={theme === 'light'} onclick={() => menuAction(() => onSetTheme('light'))}>
					<span>{tr('menu.view.theme.light')}</span>
				</button>
				<div class="menu-separator"></div>
				<div class="menu-label">{tr('menu.view.language')}</div>
				{#each languages as lang (lang.code)}
					<button class="menu-item" class:checked={locale === lang.code} onclick={() => menuAction(() => onSetLanguage(lang.code))}><span>{lang.name}</span></button>
				{/each}
			</div>
		{/if}
	</div>

	<!-- Tools Menu -->
	<div class="menu-wrapper">
		<button
			class="menu-trigger"
			class:active={openMenu === 'tools'}
			onclick={(e) => { e.stopPropagation(); toggleMenu('tools'); }}
			onmouseenter={() => hoverMenu('tools')}
		>
			{tr('menu.tools')}
		</button>
		{#if openMenu === 'tools'}
			<div class="menu-dropdown" onclick={(e) => e.stopPropagation()}>
				<button class="menu-item" onclick={() => menuAction(onParse)}>
					<span>{tr('menu.tools.reparse')}</span>
					<span class="shortcut">{sc('tools.reparse')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onValidate)}>
					<span>{tr('menu.tools.validate')}</span>
					<span class="shortcut">{sc('tools.validate')}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(onToggleCommunication)}>
					<span>{tr('menu.view.communication')}</span>
					<span class="shortcut">{sc('view.toggleCommunication')}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(onConvertToFhir)}>
					<span>{tr('menu.tools.convertFhir')}</span>
					<span class="shortcut">{sc('tools.convertToFhir')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onShowBundleVisualizer)}>
					<span>{tr('bundle.title')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onToggleFhirPath)}>
					<span>{tr('fp.title')}</span>
					<span class="shortcut">{sc('view.toggleFhirPath')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onAnonymize)}>
					<span>{tr('menu.tools.anonymize')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onCompareMessages)}>
					<span>{tr('menu.tools.compare')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onBatchValidate)}>
					<span>{tr('menu.tools.batchValidate')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onBatchAnonymize)}>
					<span>{tr('menu.tools.batchAnonymize')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onGenerateMessages)}>
					<span>{tr('menu.tools.generate')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onCopyFull)}>
					<span>{tr('menu.tools.copyFull')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onCopyTruncated)}>
					<span>{tr('menu.tools.copyTruncated')}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(onExportJson)}>
					<span>{tr('menu.tools.exportJson')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onExportCsv)}>
					<span>{tr('menu.tools.exportCsv')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onExportXsd)}>
					<span>{tr('menu.tools.exportXsd')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onShowFhirRules)}>
					<span>{tr('menu.tools.fhirRules')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onShowFhirPackages)}>
					<span>{tr('menu.tools.fhirPackages')}</span>
				</button>
			</div>
		{/if}
	</div>

	<!-- Help Menu -->
	<div class="menu-wrapper">
		<button
			class="menu-trigger"
			class:active={openMenu === 'help'}
			onclick={(e) => { e.stopPropagation(); toggleMenu('help'); }}
			onmouseenter={() => hoverMenu('help')}
		>
			{tr('menu.help')}
		</button>
		{#if openMenu === 'help'}
			<div class="menu-dropdown" onclick={(e) => e.stopPropagation()}>
				<button class="menu-item" onclick={() => menuAction(onShowHelp)}>
					<span>{tr('menu.help.manual')}</span>
					<span class="shortcut">F1</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onShowShortcuts)}>
					<span>{tr('menu.help.shortcuts')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(() => { void openPricing('menu'); })}>
					<span>{tr('menu.help.buy')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onShowActivation)}>
					<span>{tr('act.activate')}</span>
				</button>
				<button class="menu-item" onclick={() => menuAction(onCheckUpdates)}>
					<span>{tr('menu.help.updates')}</span>
				</button>
				<div class="menu-separator"></div>
				<button class="menu-item" onclick={() => menuAction(onShowAbout)}>
					<span>{tr('menu.help.about')}</span>
				</button>
			</div>
		{/if}
	</div>
</div>

<style>
	.menubar {
		display: flex;
		align-items: stretch;
		height: 28px;
		background-color: var(--color-bg-secondary);
		border-bottom: 1px solid var(--color-border);
		flex-shrink: 0;
		user-select: none;
	}

	.menu-wrapper {
		position: relative;
	}

	.menu-trigger {
		height: 100%;
		padding: 0 10px;
		background: none;
		border: none;
		color: var(--color-text-primary);
		font-size: 12px;
		font-family: inherit;
		cursor: pointer;
	}

	.menu-trigger:hover,
	.menu-trigger.active {
		background-color: var(--color-bg-tertiary);
	}

	.menu-dropdown {
		position: absolute;
		top: 100%;
		left: 0;
		min-width: 220px;
		background-color: var(--color-bg-secondary);
		border: 1px solid var(--color-border);
		border-radius: 4px;
		padding: 4px 0;
		z-index: 100;
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
	}

	.menu-item {
		display: flex;
		justify-content: space-between;
		align-items: center;
		width: 100%;
		padding: 5px 16px;
		background: none;
		border: none;
		color: var(--color-text-primary);
		font-size: 12px;
		font-family: inherit;
		text-align: left;
		cursor: pointer;
		gap: 16px;
	}

	.menu-item:hover {
		background-color: var(--color-accent);
		color: var(--color-bg-primary);
	}

	.menu-item.checked::before {
		content: '\2713';
		margin-right: 4px;
	}

	.menu-item.recent-item span {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.shortcut {
		color: var(--color-text-secondary);
		font-size: 11px;
		flex-shrink: 0;
	}

	.menu-item:hover .shortcut {
		color: inherit;
	}

	.menu-separator {
		height: 1px;
		background-color: var(--color-border);
		margin: 4px 0;
	}

	.menu-label {
		padding: 4px 16px 2px;
		font-size: 10px;
		color: var(--color-text-secondary);
		text-transform: uppercase;
		letter-spacing: 0.5px;
	}

	.menu-empty {
		font-style: italic;
	}
</style>
