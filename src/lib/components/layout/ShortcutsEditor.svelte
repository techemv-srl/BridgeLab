<script lang="ts">
	import { shortcutStore, shortcutCapture, SHORTCUTS, eventToKeys, bindingProblem, displayKeys, monacoKeys, isMacPlatform, type ShortcutDef } from '#lib/stores/shortcuts.svelte.ts';
	import { dialogStore } from '#lib/stores/dialog.svelte.ts';
	import { t, subscribeLocale } from '#lib/i18n/index.ts';

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }

	let capturingId = $state<string | null>(null);
	let capturedKeys = $state('');
	let conflictWarning = $state('');
	/** Set when the captured keys cannot be used at all (OK disabled). */
	let bindingError = $state('');

	// Load from preferences on first mount
	let loaded = false;
	$effect(() => {
		if (loaded || typeof window === 'undefined') return;
		loaded = true;
		shortcutStore.loadFromPrefs();
		// Safety net: never leave the global handler disarmed if this
		// component unmounts mid-capture (e.g. modal closed with the mouse).
		return () => { shortcutCapture.active = false; };
	});

	function startCapture(id: string) {
		capturingId = id;
		capturedKeys = shortcutStore.get(id);
		conflictWarning = '';
		bindingError = '';
		shortcutCapture.active = true;
	}

	// Runs in the capture phase: when Settings was opened from the editor,
	// the editor still has the focus behind the modal and would take Ctrl+F
	// or Ctrl+G for itself before a bubbling listener saw them.
	function handleCaptureKeydown(e: KeyboardEvent) {
		if (!capturingId) return;
		e.preventDefault();
		e.stopPropagation();

		if (e.key === 'Escape') {
			cancelCapture();
			return;
		}
		if (e.key === 'Backspace' || e.key === 'Delete') {
			capturedKeys = '';
			conflictWarning = '';
			bindingError = '';
			return;
		}

		const keys = eventToKeys(e);
		if (!keys) return; // bare modifier
		capturedKeys = keys;

		const problem = bindingProblem(keys);
		// The modifiers named as this keyboard labels them: on macOS
		// Option with a letter types a character, so only ⌘ or ⌃ will do.
		bindingError = problem === 'reserved'
			? tr('shortcuts.reserved', { keys: displayKeys(keys) })
			: problem === 'needsModifier' ? tr(isMacPlatform() ? 'shortcuts.needsModifierMac' : 'shortcuts.needsModifier') : '';
		conflictWarning = bindingError ? '' : conflictFor(keys, capturingId);
	}

	/** The warning for giving `keys` to `id`: another action has them (OK
	 *  then reads Reassign and takes them over), or the editor uses them;
	 *  '' when neither. */
	function conflictFor(keys: string, id: string): string {
		const existing = shortcutStore.findByKeys(keys, id);
		if (existing) return tr('shortcuts.conflictApp', { label: tr('shortcut.' + existing.id) });
		const monacoConflict = shortcutStore.findMonacoConflict(keys);
		if (monacoConflict) return tr('shortcuts.conflictMonaco', { label: tr('shortcut.' + monacoConflict.id) });
		return '';
	}

	async function applyCapture() {
		if (!capturingId || bindingError) return;
		// Takes the keys from the action that had them, if any.
		shortcutStore.assign(capturingId, capturedKeys);
		await shortcutStore.save();
		cancelCapture();
	}

	function cancelCapture() {
		capturingId = null;
		capturedKeys = '';
		conflictWarning = '';
		bindingError = '';
		shortcutCapture.active = false;
	}

	async function resetToDefault(id: string) {
		const def = SHORTCUTS.find(s => s.id === id);
		if (!def) return;
		// The default may have been given to another action since (with
		// Reassign). Writing it back as well left the key on both, and
		// only one of them ever ran. Ask first, as picking the key does:
		// the entry opens with its default key, the warning, and
		// Reassign / Cancel.
		if (shortcutStore.findByKeys(def.defaultKeys, id)) {
			startCapture(id);
			capturedKeys = def.defaultKeys;
			conflictWarning = conflictFor(def.defaultKeys, id);
			return;
		}
		shortcutStore.assign(id, def.defaultKeys);
		await shortcutStore.save();
	}

	async function resetAll() {
		if (!(await dialogStore.confirm(tr('dialog.resetShortcuts')))) return;
		shortcutStore.resetDefaults();
		await shortcutStore.save();
	}

	// Group by category
	const groupedShortcuts = $derived.by(() => {
		const groups: Record<string, ShortcutDef[]> = {};
		for (const s of SHORTCUTS) {
			if (!groups[s.category]) groups[s.category] = [];
			groups[s.category].push(s);
		}
		return groups;
	});

	const categoryLabels = $derived.by(() => {
		void localeVersion;
		return {
		file: tr('menu.file'),
		edit: tr('menu.edit'),
		view: tr('menu.view'),
		tools: tr('menu.tools'),
		editor: tr('shortcuts.editorGroup'),
	};
	});
</script>

<svelte:window onkeydowncapture={handleCaptureKeydown} />

<div class="shortcuts-editor">
	<div class="header-row">
		<p class="intro">
			{tr('shortcuts.intro')}
		</p>
		<button class="btn-sm" onclick={resetAll}>{tr('shortcuts.resetAll')}</button>
	</div>

	{#each Object.entries(groupedShortcuts) as [cat, items]}
		<div class="category">
			<div class="category-title">{(categoryLabels as Record<string, string>)[cat] ?? cat}</div>
			{#each items as s (s.id)}
				<div class="shortcut-row">
					<span class="shortcut-label">
						{tr('shortcut.' + s.id)}
						{#if s.isMonaco}
							<span class="monaco-tag">Monaco</span>
						{/if}
					</span>
					{#if capturingId === s.id}
						<div class="capture-area">
							<span class="capture-keys">
								{displayKeys(capturedKeys) || tr('shortcuts.pressKey')}
							</span>
							{#if bindingError}
								<span class="conflict">{bindingError}</span>
							{:else if conflictWarning}
								<span class="conflict">{conflictWarning}</span>
							{/if}
							<button class="btn-xs btn-primary" onclick={applyCapture} disabled={!capturedKeys || !!bindingError}>{conflictWarning ? tr('shortcuts.reassign') : tr('dialog.ok')}</button>
							<button class="btn-xs" onclick={cancelCapture}>{tr('dialog.cancel')}</button>
						</div>
					{:else if s.isMonaco}
						<!-- The editor's own keys: shown for reference only. -->
						<span class="binding fixed" title={tr('shortcuts.editorFixed')}>{displayKeys(monacoKeys(s))}</span>
					{:else}
						<div class="binding-area">
							<button class="binding" onclick={() => startCapture(s.id)} title={tr('shortcuts.clickToRebind')}>
								{displayKeys(shortcutStore.get(s.id)) || tr('shortcuts.none')}
							</button>
							{#if shortcutStore.get(s.id) !== s.defaultKeys}
								<button class="btn-xs reset-btn" onclick={() => resetToDefault(s.id)} title={tr('shortcuts.resetOne', { keys: displayKeys(s.defaultKeys) })}>
									&#8634;
								</button>
							{/if}
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/each}
</div>

<style>
	.shortcuts-editor { font-size: 12px; }

	.header-row { display: flex; justify-content: space-between; align-items: flex-start; gap: 10px; margin-bottom: 10px; padding-bottom: 8px; border-bottom: 1px solid var(--color-border); }
	.intro { font-size: 11px; color: var(--color-text-secondary); margin: 0; flex: 1; }

	.category { margin-bottom: 12px; }
	.category-title { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.5px; color: var(--color-text-secondary); padding: 4px 0; margin-bottom: 2px; border-bottom: 1px solid var(--color-border); }

	/* The capture area (keys, a warning, two buttons) is wide: rather than
	   squeeze the label into a narrow column ("Test case library" over three
	   lines), the row wraps and the capture area goes under the label. */
	.shortcut-row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 4px 12px; padding: 4px 0; }
	.shortcut-label { font-size: 12px; flex: 1 1 14em; min-width: 0; }
	.monaco-tag { padding: 1px 6px; background: var(--color-bg-tertiary); border-radius: 3px; font-size: 9px; color: var(--color-text-secondary); margin-left: 6px; text-transform: uppercase; letter-spacing: 0.5px; }

	.binding-area { display: flex; align-items: center; gap: 4px; }
	.binding { padding: 2px 10px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-family: 'JetBrains Mono', monospace; font-size: 11px; cursor: pointer; min-width: 100px; text-align: center; }
	.binding:hover { background: var(--color-border); }
	.binding.fixed { cursor: default; opacity: 0.75; }
	.binding.fixed:hover { background: var(--color-bg-tertiary); }
	.reset-btn { padding: 0 6px; font-size: 12px; background: none; border: none; color: var(--color-text-secondary); cursor: pointer; }
	.reset-btn:hover { color: var(--color-accent); }

	.capture-area { display: flex; align-items: center; justify-content: flex-end; gap: 4px; flex-wrap: wrap; margin-left: auto; }
	.capture-area .btn-xs { white-space: nowrap; }
	.capture-keys { padding: 2px 10px; background: var(--color-accent); color: var(--color-bg-primary); border-radius: 3px; font-family: 'JetBrains Mono', monospace; font-size: 11px; min-width: 120px; text-align: center; font-weight: 600; }
	.conflict { font-size: 10px; color: var(--color-warning); }

	.btn-sm { padding: 3px 10px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 11px; font-family: inherit; cursor: pointer; }
	.btn-sm:hover { background: var(--color-border); }
	.btn-xs { padding: 2px 8px; border: 1px solid var(--color-border); border-radius: 3px; background: var(--color-bg-tertiary); color: var(--color-text-primary); font-size: 10px; font-family: inherit; cursor: pointer; }
	.btn-xs:hover { background: var(--color-border); }
	.btn-xs:disabled { opacity: 0.5; cursor: not-allowed; }
	.btn-xs.btn-primary { background: var(--color-accent); color: var(--color-bg-primary); border-color: var(--color-accent); }
</style>
