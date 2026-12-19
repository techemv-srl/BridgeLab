<script lang="ts">
	import type { TreeNode } from '#lib/types/hl7.ts';
	import { t, subscribeLocale } from '#lib/i18n/index.ts';

	let localeVersion = $state(0);
	// Rows come and go as the tree scrolls: a subscription that outlived
	// its row kept every row ever shown alive.
	$effect(() => subscribeLocale(() => { localeVersion++; }));
	function tr(key: string, params?: Record<string, string | number>): string {
		void localeVersion;
		return t(key, params);
	}

	interface Props {
		node: TreeNode;
		isSelected: boolean;
		isExpanded: boolean;
		isPlaceholder?: boolean;
		/** 0 for the row Tab enters the tree on, -1 for the others (arrow
		 *  keys move between rows). */
		tabIndex?: number;
		onToggle: () => void;
		onSelect: () => void;
		onExpandTruncated: () => void;
		onShowInEditor?: () => void;
		/** Ghost rows: insert this segment's skeleton into the editor. */
		onInsertSegment?: () => void;
		onShowInGrid?: () => void;
	}

	let { node, isSelected, isExpanded, isPlaceholder = false, tabIndex = 0, onToggle, onSelect, onExpandTruncated, onShowInEditor, onInsertSegment, onShowInGrid }: Props = $props();

	const indent = $derived((node.depth - 1) * 16);

	let menuOpen = $state(false);
	let menuX = $state(0);
	let menuY = $state(0);

	function handleClick() {
		onSelect();
		if (node.has_children) {
			onToggle();
		}
	}

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'Enter' || e.key === ' ') {
			e.preventDefault();
			handleClick();
		}
	}

	function handleTruncatedClick(e: MouseEvent) {
		e.stopPropagation();
		onExpandTruncated();
	}

	function handleContextMenu(e: MouseEvent) {
		if (!onShowInEditor && !onInsertSegment && !onShowInGrid) return;
		e.preventDefault();
		onSelect();
		menuX = e.clientX;
		menuY = e.clientY;
		menuOpen = true;

		// Close on next click anywhere
		const close = () => {
			menuOpen = false;
			document.removeEventListener('click', close, true);
			document.removeEventListener('contextmenu', close, true);
		};
		setTimeout(() => {
			document.addEventListener('click', close, true);
			document.addEventListener('contextmenu', close, true);
		}, 0);
	}

	function handleShowInEditor(e: MouseEvent) {
		e.stopPropagation();
		menuOpen = false;
		onShowInEditor?.();
	}

	function handleShowInGrid(e: MouseEvent) {
		e.stopPropagation();
		menuOpen = false;
		onShowInGrid?.();
	}

	function handleInsertSegment(e: MouseEvent) {
		e.stopPropagation();
		menuOpen = false;
		onInsertSegment?.();
	}
</script>

<div
	class="tree-node"
	class:selected={isSelected}
	class:segment={node.node_type === 'segment'}
	class:field={node.node_type === 'field'}
	class:component={node.node_type === 'component'}
	class:repetition={node.node_type === 'repetition'}
	class:placeholder={isPlaceholder}
	data-node-id={node.id}
	role="treeitem"
	tabindex={tabIndex}
	aria-expanded={node.has_children ? isExpanded : undefined}
	aria-selected={isSelected}
	onclick={handleClick}
	onkeydown={handleKeydown}
	oncontextmenu={handleContextMenu}
	style="padding-left: {indent + 8}px"
>
	<!-- Expand/Collapse arrow -->
	{#if node.has_children}
		<span class="arrow" class:expanded={isExpanded}>&#9656;</span>
	{:else}
		<span class="arrow-placeholder"></span>
	{/if}

	<!-- Label -->
	<span class="label">{node.label}</span>

	<!-- Value preview. The {...} button of a cut value comes after the text,
	     outside it: the text shrinks to an ellipsis, the button does not.
	     Inside the clipped text, a cut value's preview (55 characters, 200
	     for a repetition) pushed it past the edge of the default-width tree,
	     where it could be neither seen nor clicked. -->
	{#if node.value_preview}
		<span class="value-cell">
			<span class="value">
				<span class="value-text">{node.value_preview}</span>
				{#if node.code_desc}
					<!-- What the code means, from its HL7 value table -->
					<span class="code-desc" title={node.code_desc}>— {node.code_desc}</span>
				{/if}
			</span>
			{#if node.is_truncated}
				<button class="truncated-btn" onclick={handleTruncatedClick} title={tr('inspector.viewFull')}>
					{'{...}'}
				</button>
			{/if}
		</span>
	{/if}

	<!-- Child count badge -->
	{#if node.child_count > 0 && !isExpanded}
		<span class="badge">{node.child_count}</span>
	{/if}
</div>

{#if menuOpen}
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="context-menu"
		style="left: {menuX}px; top: {menuY}px"
		role="menu"
		onclick={(e) => e.stopPropagation()}
		onkeydown={(e) => { if (e.key === 'Escape') menuOpen = false; }}
	>
		{#if onShowInEditor}
			<button class="context-menu-item" onclick={handleShowInEditor}>
				{tr('ctx.showInEditor')}
			</button>
		{/if}
		{#if onShowInGrid}
			<button class="context-menu-item" onclick={handleShowInGrid}>
				{tr('ctx.showInGrid', { code: node.label.split(' ')[0] })}
			</button>
		{/if}
		{#if onInsertSegment}
			<button class="context-menu-item" onclick={handleInsertSegment}>
				{tr('ctx.insertSegment', { code: node.label.split(' ')[0] })}
			</button>
		{/if}
	</div>
{/if}

<style>
	.tree-node {
		display: flex;
		align-items: center;
		gap: 4px;
		padding: 2px 8px;
		cursor: pointer;
		white-space: nowrap;
		/* Fixed: the tree's virtual list positions rows by this height. */
		height: 22px;
		box-sizing: border-box;
		overflow: hidden;
		border-left: 2px solid transparent;
		transition: background-color 0.1s;
	}

	.tree-node:hover {
		background-color: var(--color-bg-tertiary);
	}

	.tree-node.selected {
		background-color: var(--color-bg-tertiary);
		border-left-color: var(--color-accent);
	}

	.arrow {
		display: inline-block;
		width: 12px;
		flex-shrink: 0;
		color: var(--color-text-secondary);
		transition: transform 0.15s;
		font-size: 10px;
	}

	.arrow.expanded {
		transform: rotate(90deg);
	}

	.arrow-placeholder {
		display: inline-block;
		width: 12px;
		flex-shrink: 0;
	}

	.label {
		flex-shrink: 0;
		font-weight: 500;
	}

	.segment .label {
		color: var(--color-segment);
		font-weight: 700;
	}

	.field .label,
	.repetition .label {
		color: var(--color-field);
	}

	.component .label {
		color: var(--color-component);
	}

	/* Dimmed text: var(--text-dim) is 1 in the light theme, where the
	   secondary colour is already as light as readable text can be. */
	.tree-node.placeholder {
		opacity: var(--text-dim, 0.5);
		font-style: italic;
	}

	/* Light theme: the ghost rows keep full opacity, so they are told
	   from real rows by their grey labels (and the italics) instead. */
	:global([data-theme='light']) .tree-node.placeholder .label {
		color: var(--color-text-secondary);
	}

	.tree-node.placeholder .label::after {
		content: ' ·';
		opacity: var(--text-dim, 0.5);
	}

	/* Takes the rest of the row (the child-count badge stays at its end). */
	.value-cell {
		display: flex;
		align-items: center;
		margin-left: 8px;
		flex: 1;
		min-width: 0;
	}

	.value {
		color: var(--color-text-secondary);
		overflow: hidden;
		text-overflow: ellipsis;
		flex: 0 1 auto;
		min-width: 0;
	}

	.value-text {
		opacity: var(--text-dim, 0.8);
	}

	.code-desc {
		margin-left: 6px;
		font-style: italic;
		opacity: var(--text-dim, 0.6);
	}

	.truncated-btn {
		background: none;
		border: 1px solid var(--color-error);
		color: var(--color-error);
		padding: 0 4px;
		border-radius: 3px;
		cursor: pointer;
		font-family: inherit;
		font-size: 11px;
		margin-left: 4px;
		flex-shrink: 0;
	}

	.truncated-btn:hover {
		background-color: var(--color-error);
		color: var(--color-bg-primary);
	}

	.badge {
		flex-shrink: 0;
		background-color: var(--color-bg-tertiary);
		color: var(--color-text-secondary);
		font-size: 10px;
		padding: 0 5px;
		border-radius: 8px;
		margin-left: 4px;
	}

	.context-menu {
		position: fixed;
		z-index: 1000;
		background-color: var(--color-bg-primary);
		border: 1px solid var(--color-border);
		border-radius: 4px;
		padding: 4px 0;
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
		min-width: 160px;
	}

	.context-menu-item {
		display: block;
		width: 100%;
		padding: 6px 14px;
		text-align: left;
		background: none;
		border: none;
		color: var(--color-text-primary);
		cursor: pointer;
		font-family: inherit;
		font-size: 12px;
	}

	.context-menu-item:hover {
		background-color: var(--color-bg-tertiary);
	}
</style>
