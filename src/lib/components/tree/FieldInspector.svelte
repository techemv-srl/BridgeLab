<script lang="ts">
	import type { TreeNode } from '#lib/types/hl7.ts';
	import type { FieldInfo, SegmentInfo } from '#lib/ipc/tables.ts';
	import { getFieldInfo, getSegmentInfo, getHl7Table, type ValueTable } from '#lib/ipc/tables.ts';
	import { getFieldContent, getFieldLength } from '#lib/ipc/parser.ts';
	import { dialogStore } from '#lib/stores/dialog.svelte.ts';
	import { t, subscribeLocale } from '#lib/i18n/index.ts';

	interface Props {
		messageId: string | null;
		version: string;
		/** Parse format of the active tab ("hl7v2", "fhir_json", "fhir_xml", …). */
		format?: string;
		/** The currently selected tree node (null if nothing selected) */
		selectedNode: TreeNode | null;
		/** Segment type for the segment containing the selected node (e.g., "PID") */
		segmentType: string | null;
		onViewFullValue?: (fullText: string) => void;
	}

	let { messageId, version, format = '', selectedNode, segmentType, onViewFullValue }: Props = $props();

	/** FHIR documents have no HL7 v2 segment/field schema to look up. */
	let isFhir = $derived(format.toLowerCase().startsWith('fhir'));

	/** FHIR node ids are "fhir.name.0.family" — show the path without the prefix. */
	let fhirPath = $derived(selectedNode ? selectedNode.id.replace(/^fhir\.?/, '') || selectedNode.label : '');

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') {
		subscribeLocale(() => { localeVersion++; });
	}
	function tr(key: string, params?: Record<string, string | number>): string {
		void localeVersion;
		return t(key, params);
	}

	let segmentInfo = $state<SegmentInfo | null>(null);
	let fieldInfo = $state<FieldInfo | null>(null);
	let schemaLookupDone = $state(false);
	let valueTable = $state<ValueTable | null>(null);

	// Parse node id to extract seg/field indices
	function parseNodeId(id: string): { segmentIdx: number | null; fieldPosition: number | null; componentIdx: number | null } {
		const parts = id.split('.');
		let segmentIdx: number | null = null;
		let fieldPosition: number | null = null;
		let componentIdx: number | null = null;
		// Only HL7 v2 ids ("seg3.f5.c1") carry indices; FHIR ids are property
		// paths ("fhir.name.0.family") and must not be mistaken for them.
		for (const p of parts) {
			if (/^seg\d+$/.test(p)) segmentIdx = parseInt(p.slice(3));
			else if (/^f\d+$/.test(p)) fieldPosition = parseInt(p.slice(1));
			else if (/^c\d+$/.test(p)) componentIdx = parseInt(p.slice(1));
		}
		return { segmentIdx, fieldPosition, componentIdx };
	}

	// Fetch schema info when selection changes
	$effect(() => {
		segmentInfo = null;
		fieldInfo = null;
		valueTable = null;
		schemaLookupDone = false;

		if (!selectedNode) return;
		// Nothing to look up (FHIR element, or a node outside any segment):
		// mark the lookup as finished so the panel never sits on "Loading…".
		if (isFhir || !segmentType) { schemaLookupDone = true; return; }
		const p = parseNodeId(selectedNode.id);

		(async () => {
			try {
				if (p.fieldPosition !== null) {
					fieldInfo = await getFieldInfo(segmentType, p.fieldPosition, version);
					// Coded element? Load its HL7 value table for the allowed-values
					// list. A component node uses the component's own table (MSH-9.2
					// → 0003); the field node uses the field's, which for a composite
					// is its first component's (MSH-9 → 0076). Whether the table is
					// exhaustive follows the data type of that same element.
					const coded = codedElement(fieldInfo, p.componentIdx);
					valueTable = coded
						? await getHl7Table(coded.tableId, coded.dataType).catch(() => null)
						: null;
				} else if (selectedNode.node_type === 'segment') {
					segmentInfo = await getSegmentInfo(segmentType, version);
				}
			} catch { /* IPC unavailable or segment unknown */ }
			finally { schemaLookupDone = true; }
		})();
	});

	/** A component node: its own definition, not its field's (MSH-9.2 used
	 *  to show MSH-9's name, type and length). */
	let componentInfo = $derived.by(() => {
		if (!selectedNode || !fieldInfo) return null;
		const c = parseNodeId(selectedNode.id).componentIdx;
		return c !== null ? fieldInfo.components[c - 1] ?? null : null;
	});

	/** The backend previews a segment's first 80 characters only. */
	const SEGMENT_PREVIEW = 80;
	let segmentCut = $derived(selectedNode?.node_type === 'segment' && (selectedNode.value_preview?.length ?? 0) >= SEGMENT_PREVIEW);

	/** The tree shows only the start of this value. */
	let valueCut = $derived(!!selectedNode && (selectedNode.is_truncated || segmentCut));

	/** Where the whole value is: a field, or (field 0) the whole segment.
	 *  Null for a repetition, whose full text is its field's. */
	function fullValueTarget(node: TreeNode): { segmentIdx: number; field: number } | null {
		const p = parseNodeId(node.id);
		if (p.segmentIdx === null) return null;
		if (node.node_type === 'segment') return { segmentIdx: p.segmentIdx, field: 0 };
		if (node.node_type === 'field' && p.fieldPosition !== null) return { segmentIdx: p.segmentIdx, field: p.fieldPosition };
		return null;
	}

	/** The length of a value the tree shows cut, asked of the backend (the
	 *  value itself can be megabytes). The inspector used to show none. */
	let cutLength = $state<number | null>(null);
	$effect(() => {
		cutLength = null;
		const node = selectedNode;
		if (!node || !messageId || !valueCut || isFhir) return;
		const target = fullValueTarget(node);
		if (!target) return;
		let current = true;
		getFieldLength(messageId, target.segmentIdx, target.field)
			.then((n) => { if (current) cutLength = n; })
			.catch(() => { /* message released: no length */ });
		return () => { current = false; };
	});

	// Current raw value length: the preview's when it is the whole value,
	// otherwise the backend's.
	let currentLength = $derived.by(() => {
		if (!selectedNode) return null;
		if (valueCut) return cutLength;
		return selectedNode.value_preview?.length ?? 0;
	});

	async function handleViewFull() {
		if (!selectedNode || !messageId) return;
		const p = parseNodeId(selectedNode.id);
		// A long segment opens whole (field 0); a field or repetition opens
		// its field.
		const target = fullValueTarget(selectedNode)
			?? (p.segmentIdx !== null && p.fieldPosition !== null ? { segmentIdx: p.segmentIdx, field: p.fieldPosition } : null);
		if (!target) return;
		try {
			const res = await getFieldContent(messageId, target.segmentIdx, target.field);
			onViewFullValue?.(res.full_text);
		} catch (e) {
			await dialogStore.error(tr('inspector.viewFull'), undefined, String(e));
		}
	}

	/** The value table and data type of the selected element: the component
	 *  when a component node is selected, otherwise the field. */
	function codedElement(info: FieldInfo | null, componentIdx: number | null): { tableId: string; dataType: string } | null {
		if (!info) return null;
		if (componentIdx !== null) {
			const comp = info.components[componentIdx - 1];
			return comp?.table_id ? { tableId: comp.table_id, dataType: comp.data_type } : null;
		}
		if (!info.table_id) return null;
		// A composite field's table is its first component's, so the first
		// component's type says whether the table is closed (MSG.1 is an ID).
		return { tableId: info.table_id, dataType: info.components[0]?.data_type ?? info.data_type };
	}

	/** The code the table is matched against: the first component of a field
	 *  value (MSH-9 carries "ADT^A01"; table 0076 codes are the "ADT" part),
	 *  the first repetition of a repeating one, the first subcomponent of a
	 *  component. The backend extracts it with the message's own delimiters
	 *  (`node.code`); the split on the standard ones is only for nodes that
	 *  predate the field. */
	let currentCode = $derived.by(() => {
		if (!selectedNode) return '';
		if (selectedNode.code !== undefined) return selectedNode.code;
		return (selectedNode.value_preview ?? '').split(/[\^~&]/)[0].trim();
	});

	let codeInTable = $derived.by(() => {
		// User-defined tables (IS fields) list suggestions, not the legal set —
		// absence there is not evidence of a non-standard code.
		if (!valueTable || !currentCode || !valueTable.exhaustive) return null;
		return valueTable.values.some((tv) => tv.code === currentCode);
	});

	async function copyValue() {
		if (!selectedNode?.value_preview) return;
		try { await navigator.clipboard.writeText(selectedNode.value_preview); } catch { /* non-secure ctx */ }
	}
</script>

<div class="inspector">
	<div class="panel-header">
		<span>{tr('inspector.title')}</span>
	</div>

	{#if !selectedNode}
		<div class="placeholder">{tr('inspector.noSelection')}</div>
	{:else}
		<div class="inspector-body">
			<!-- Position / label header -->
			<div class="item-header">
				{#if componentInfo && fieldInfo}
					{fieldInfo.segment_code}-{fieldInfo.position}.{componentInfo.position}
				{:else if fieldInfo}
					{fieldInfo.segment_code}-{fieldInfo.position}
				{:else if segmentInfo}
					{segmentInfo.code}
				{:else}
					{selectedNode.label}
				{/if}
			</div>

			<!-- Schema-derived fields -->
			{#if isFhir}
				<dl class="kv">
					<dt>{tr('inspector.path')}</dt>
					<dd><code>{fhirPath}</code></dd>
				</dl>
				<div class="schema-unknown">{tr('inspector.fhirElement')}</div>
			{:else if componentInfo && fieldInfo}
				<dl class="kv">
					<dt>{tr('inspector.position')}</dt>
					<dd>{fieldInfo.segment_code}-{fieldInfo.position}.{componentInfo.position}</dd>

					<dt>{tr('inspector.name')}</dt>
					<dd>{componentInfo.name}</dd>

					<dt>{tr('inspector.dataType')}</dt>
					<dd><code>{componentInfo.data_type}</code></dd>

					<dt>{tr('inspector.componentOf')}</dt>
					<dd>{fieldInfo.segment_code}-{fieldInfo.position} {fieldInfo.name}</dd>

					{#if componentInfo.max_length !== null}
						<dt>{tr('inspector.maxLength')}</dt>
						<dd>{componentInfo.max_length}</dd>
					{/if}
				</dl>
			{:else if fieldInfo}
				<dl class="kv">
					<dt>{tr('inspector.position')}</dt>
					<dd>{fieldInfo.segment_code}-{fieldInfo.position}</dd>

					<dt>{tr('inspector.name')}</dt>
					<dd>{fieldInfo.name}</dd>

					<dt>{tr('inspector.dataType')}</dt>
					<dd><code>{fieldInfo.data_type}</code></dd>

					<dt>{tr('inspector.description')}</dt>
					<dd>{fieldInfo.description}</dd>

					<dt>{tr('inspector.required')}</dt>
					<dd class:yes={fieldInfo.required} class:no={!fieldInfo.required}>
						{fieldInfo.required ? tr('inspector.yes') : tr('inspector.optional')}
					</dd>

					<dt>{tr('inspector.repeating')}</dt>
					<dd>{fieldInfo.repeating ? tr('inspector.yes') : tr('inspector.no')}</dd>

					{#if fieldInfo.max_length !== null}
						<dt>{tr('inspector.maxLength')}</dt>
						<dd>{fieldInfo.max_length}</dd>
					{/if}
				</dl>
			{:else if segmentInfo}
				<dl class="kv">
					<dt>{tr('inspector.name')}</dt>
					<dd>{segmentInfo.name}</dd>

					<dt>{tr('inspector.description')}</dt>
					<dd>{segmentInfo.description}</dd>

					<dt>{tr('inspector.fieldCount')}</dt>
					<dd>{segmentInfo.fields.length}</dd>
				</dl>
			{:else if schemaLookupDone}
				<div class="schema-unknown">{tr('inspector.schemaUnknown')}</div>
			{:else}
				<div class="schema-unknown">{tr('inspector.loading')}</div>
			{/if}

			<!-- Current value -->
			{#if valueTable}
				<div class="table-section">
					<div class="value-label">
						{valueTable.exhaustive ? tr('inspector.tableValues') : tr('inspector.tableSuggested')}
						<span class="table-id">HL7 {valueTable.id} — {valueTable.name}</span>
					</div>
					{#if codeInTable === false}
						<div class="table-warn">{tr('inspector.valueNotInTable')}</div>
					{/if}
					<div class="table-values">
						{#each valueTable.values as tv (tv.code)}
							<div class="tv-row" class:current={tv.code === currentCode}>
								<code class="tv-code">{tv.code}</code>
								<span class="tv-desc">{tv.description}</span>
							</div>
						{/each}
					</div>
				</div>
			{/if}

			{#if selectedNode.placeholder}
				<!-- A row of the standard structure the message lacks: its
				     "value" in the tree is the data type, not a value. -->
				<div class="value-section">
					<div class="value-meta">{tr('inspector.absent')}</div>
				</div>
			{:else if selectedNode.value_preview || selectedNode.is_truncated}
				<div class="value-section">
					<div class="value-label">
						{tr('inspector.currentValue')}
						{#if valueCut}
							<span class="badge-warn">{tr('inspector.truncated')}</span>
						{/if}
						{#if selectedNode.value_preview && !valueCut}
							<button class="copy-btn" onclick={copyValue} title={tr('modal.copy')}>⧉</button>
						{/if}
					</div>
					<pre class="value-box">{selectedNode.value_preview || ''}</pre>
					{#if currentLength !== null && !isFhir}
						<!-- FHIR container previews ("[1 items]") are synthetic: their length is meaningless -->
						<div class="value-meta">{tr('inspector.currentLength')}: {currentLength}</div>
					{/if}
					{#if valueCut && !isFhir}
						<!-- A long segment had the badge and no way to see the rest. -->
						<button class="view-full-btn" onclick={handleViewFull}>
							{tr('inspector.viewFull')}
						</button>
					{/if}
				</div>
			{/if}
		</div>
	{/if}
</div>

<style>
	.inspector {
		display: flex;
		flex-direction: column;
		height: 100%;
		background-color: var(--color-bg-secondary);
		border-top: 1px solid var(--color-border);
		overflow: hidden;
	}

	.panel-header {
		padding: 6px 10px;
		font-size: 11px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.5px;
		color: var(--color-text-secondary);
		background-color: var(--color-bg-tertiary);
		border-bottom: 1px solid var(--color-border);
		flex-shrink: 0;
	}

	.placeholder {
		padding: 16px;
		font-size: 12px;
		font-style: italic;
		color: var(--color-text-secondary);
		text-align: center;
	}

	.inspector-body {
		padding: 10px 12px;
		overflow-y: auto;
		font-size: 12px;
		flex: 1;
		min-height: 0;
	}

	.item-header {
		font-size: 13px;
		font-weight: 700;
		color: var(--color-accent);
		margin-bottom: 10px;
		font-family: 'JetBrains Mono', monospace;
	}

	.kv {
		display: grid;
		grid-template-columns: max-content 1fr;
		column-gap: 10px;
		row-gap: 4px;
		margin: 0 0 10px 0;
	}

	.kv dt {
		color: var(--color-text-secondary);
		font-weight: 500;
	}

	.kv dd {
		margin: 0;
		color: var(--color-text-primary);
		word-break: break-word;
	}

	.kv dd code {
		font-family: 'JetBrains Mono', monospace;
		background-color: var(--color-bg-tertiary);
		padding: 1px 5px;
		border-radius: 3px;
		font-size: 11px;
	}

	.kv dd.yes {
		color: var(--color-warn, #d68000);
		font-weight: 600;
	}

	.kv dd.no {
		color: var(--color-text-secondary);
	}

	.schema-unknown {
		font-style: italic;
		color: var(--color-text-secondary);
		padding: 6px 0;
		font-size: 11px;
	}

	.table-section {
		margin-top: 8px;
		padding-top: 10px;
		border-top: 1px dashed var(--color-border);
	}

	.table-id {
		font-weight: 400;
		font-size: 10px;
		opacity: var(--text-dim, 0.8);
	}

	.table-warn {
		margin: 4px 0;
		padding: 4px 8px;
		border: 1px solid var(--color-warning, #d68000);
		border-radius: 3px;
		color: var(--color-warning, #d68000);
		font-size: 11px;
	}

	.table-values {
		display: flex;
		flex-direction: column;
		gap: 1px;
		max-height: 160px;
		overflow-y: auto;
		border: 1px solid var(--color-border);
		border-radius: 3px;
		padding: 2px;
	}

	.tv-row {
		display: flex;
		gap: 8px;
		align-items: baseline;
		padding: 2px 6px;
		border-radius: 2px;
		font-size: 11px;
	}

	.tv-row.current {
		background: var(--color-bg-tertiary);
		outline: 1px solid var(--color-accent);
	}

	.tv-code {
		font-family: 'JetBrains Mono', monospace;
		background: var(--color-bg-tertiary);
		padding: 0 5px;
		border-radius: 3px;
		min-width: 26px;
		text-align: center;
		color: var(--color-accent);
	}

	.tv-row.current .tv-code {
		font-weight: 700;
	}

	.tv-desc {
		color: var(--color-text-secondary);
	}

	.value-section {
		margin-top: 8px;
		padding-top: 10px;
		border-top: 1px dashed var(--color-border);
	}

	.value-label {
		font-weight: 600;
		color: var(--color-text-secondary);
		margin-bottom: 4px;
		display: flex;
		align-items: center;
		gap: 6px;
	}

	.badge-warn {
		background-color: var(--color-error);
		color: white;
		padding: 0 6px;
		border-radius: 3px;
		font-size: 10px;
		font-weight: 600;
		text-transform: uppercase;
	}

	.value-box {
		background-color: var(--color-bg-primary);
		border: 1px solid var(--color-border);
		border-radius: 3px;
		padding: 6px 8px;
		margin: 0;
		font-family: 'JetBrains Mono', monospace;
		font-size: 11px;
		white-space: pre-wrap;
		word-break: break-all;
		max-height: 120px;
		overflow-y: auto;
	}

	.value-meta {
		font-size: 11px;
		color: var(--color-text-secondary);
		margin-top: 4px;
	}

	.copy-btn {
		margin-left: auto;
		background: none;
		border: 1px solid var(--color-border);
		border-radius: 3px;
		color: var(--color-text-secondary);
		font-size: 11px;
		padding: 0 6px;
		cursor: pointer;
	}

	.copy-btn:hover {
		color: var(--color-text-primary);
		background: var(--color-bg-tertiary);
	}

	.view-full-btn {
		margin-top: 6px;
		background-color: var(--color-bg-tertiary);
		border: 1px solid var(--color-border);
		color: var(--color-text-primary);
		padding: 4px 10px;
		border-radius: 3px;
		cursor: pointer;
		font-size: 11px;
	}

	.view-full-btn:hover {
		background-color: var(--color-accent);
		color: var(--color-bg-primary);
	}
</style>
