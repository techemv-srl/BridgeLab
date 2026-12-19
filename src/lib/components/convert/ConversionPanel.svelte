<script lang="ts">
	// Conversion panel: what Tools → Convert to FHIR R4 made of a message.
	// The header says which map of the guide was used and what came of it
	// (resources, validation); the list says what the Bundle does not hold
	// and why, with the notes, and a click on a row selects its field in
	// the source message, as the tree does.
	import { t, subscribeLocale } from '#lib/i18n/index.ts';
	import type { ReportLocation } from '#lib/ipc/convert.ts';
	import type { ConversionMeta } from '#lib/convert/flow.ts';
	import {
		DEFAULT_FILTER, REPORT_PAGE, fallbackText, groupRows, mapLine, reportCounts, reportRows, resourceSummary,
		type GroupBy, type ReportFilter, type ReportRow,
	} from '#lib/convert/report.ts';

	let localeVersion = $state(0);
	if (typeof window !== 'undefined') { subscribeLocale(() => { localeVersion++; }); }
	function tr(key: string, params?: Record<string, string | number>): string { void localeVersion; return t(key, params); }

	interface Props {
		meta: ConversionMeta;
		/** Whether the source tab can be shown: navigation needs the text
		 *  the message was converted from. */
		source: 'ok' | 'changed' | 'closed';
		/** The validation of the Bundle as the tab holds it now, errors and
		 *  warnings only; null when there is none for it. */
		validation: { errors: number; warnings: number } | null;
		onNavigate: (location: ReportLocation) => void;
		onShowValidation: () => void;
		onValidate: () => void;
		onShowBundleVisualizer: () => void;
		onCopyReport: () => void;
		onExportReport: () => void;
	}

	let { meta, source, validation, onNavigate, onShowValidation, onValidate, onShowBundleVisualizer, onCopyReport, onExportReport }: Props = $props();

	let report = $derived(meta.report.value);
	let filter = $state<ReportFilter>({ ...DEFAULT_FILTER });
	let groupBy = $state<GroupBy>('segment');
	let counts = $derived(reportCounts(report));
	let rows = $derived.by<ReportRow[]>(() => {
		void localeVersion;
		return reportRows(report, filter, groupBy, tr);
	});

	// A page of rows at a time: an ORU of thousands of results has
	// thousands of rows. Back to the first page with every new list.
	let limit = $derived.by(() => {
		void rows;
		return REPORT_PAGE;
	});
	let groups = $derived(groupRows(rows, limit, report, tr));
	let moreEl = $state<HTMLElement | null>(null);
	$effect(() => {
		const el = moreEl;
		if (!el || typeof IntersectionObserver === 'undefined') return;
		const io = new IntersectionObserver((entries) => {
			if (entries.some((e) => e.isIntersecting)) limit += REPORT_PAGE;
		});
		io.observe(el);
		return () => io.disconnect();
	});

	let resources = $derived(resourceSummary(report));
	let fallback = $derived.by(() => {
		void localeVersion;
		return fallbackText(report, tr);
	});
	let navigable = $derived(source === 'ok');
	let blockedReason = $derived(source === 'closed' ? tr('conv.panel.sourceClosed') : source === 'changed' ? tr('conv.panel.sourceChanged') : '');

	function toggle(key: keyof ReportFilter) {
		filter = { ...filter, [key]: !filter[key] };
	}

	function icon(kind: ReportRow['kind']): string {
		switch (kind) {
			case 'error': return '\u2716';
			case 'warning': return '\u26A0';
			case 'info': return '\u2139';
			default: return '\u2205';
		}
	}

	function rowTitle(r: ReportRow): string {
		const parts = [[r.label, r.name].filter(Boolean).join(' · '), r.text];
		if (r.value) parts.push(r.value);
		if (r.detail) parts.push(r.detail);
		if (r.location && !navigable) parts.push(blockedReason);
		return parts.filter(Boolean).join('\n');
	}
</script>

<div class="conversion-panel">
	<div class="conv-header">
		<div class="conv-line">
			<strong class="conv-map">{mapLine(report, tr)}</strong>
			<span class="conv-type">{report.message_type} · v{report.version}</span>
			{#if meta.messageCount > 1}
				<span class="conv-which">{tr('conv.panel.messageOf', { number: meta.messageIndex + 1, count: meta.messageCount })}</span>
			{/if}
			{#if validation}
				<button
					class="conv-validation"
					class:clean={validation.errors === 0}
					class:has-errors={validation.errors > 0}
					title={tr('conv.panel.validationHint')}
					onclick={onShowValidation}
				>
					{tr('conv.panel.validationSummary', { errors: validation.errors, warnings: validation.warnings })}
				</button>
			{:else}
				<button class="conv-validation" onclick={onValidate}>{tr('conv.panel.validate')}</button>
			{/if}
			<span class="conv-spacer"></span>
			<button class="conv-btn" onclick={onShowBundleVisualizer}>{tr('bundle.title')}</button>
			<button class="conv-btn" onclick={onCopyReport}>{tr('conv.panel.copyReport')}</button>
			<button class="conv-btn" onclick={onExportReport}>{tr('conv.panel.exportReport')}</button>
		</div>
		{#if fallback}
			<div class="conv-fallback">{fallback}</div>
		{/if}
		<div class="conv-line conv-resources">
			<span class="conv-label">{tr('conv.panel.resources', { count: report.stats.entries })}</span>
			{#each resources as r (r.type)}
				<span class="conv-chip">{r.type} {r.count}</span>
			{/each}
			<span class="conv-note">{tr('conv.panel.terminologyNote')}</span>
		</div>
		<div class="conv-line conv-filters">
			<button class="conv-filter" class:active={filter.notConverted} aria-pressed={filter.notConverted} onclick={() => toggle('notConverted')}>
				{icon('notConverted')} {tr('conv.panel.notConverted', { count: counts.notConverted })}
			</button>
			<button class="conv-filter warning" class:active={filter.warnings} aria-pressed={filter.warnings} onclick={() => toggle('warnings')}>
				{icon('warning')} {tr('conv.panel.warningsCount', { count: counts.warnings })}
			</button>
			<button class="conv-filter info" class:active={filter.info} aria-pressed={filter.info} onclick={() => toggle('info')}>
				{icon('info')} {tr('conv.panel.infoCount', { count: counts.info })}
			</button>
			<label class="conv-check">
				<input type="checkbox" checked={filter.technical} onchange={() => toggle('technical')} />
				{tr('conv.panel.showTechnical', { count: counts.technical })}
			</label>
			<span class="conv-spacer"></span>
			<select class="conv-select" bind:value={groupBy} aria-label={tr('conv.panel.groupBy')}>
				<option value="segment">{tr('conv.panel.bySegment')}</option>
				<option value="reason">{tr('conv.panel.byReason')}</option>
			</select>
		</div>
		{#if !navigable}
			<div class="conv-blocked" role="status">{blockedReason}</div>
		{/if}
	</div>

	<div class="conv-list">
		{#if rows.length === 0}
			<div class="conv-empty">{report.not_converted.length + report.notes.length === 0 ? tr('conv.panel.nothing') : tr('conv.panel.noMatch')}</div>
		{:else}
			{#each groups as g (g.key + ':' + g.rows[0].key)}
				<div class="conv-group">{g.title}</div>
				{#each g.rows as r (r.key)}
					<button
						class="conv-row {r.kind}"
						class:inert={!r.location || !navigable}
						title={rowTitle(r)}
						aria-disabled={!r.location || !navigable}
						onclick={() => { if (r.location && navigable) onNavigate(r.location); }}
					>
						<span class="conv-icon">{icon(r.kind)}</span>
						<span class="conv-place">{r.label || '—'}</span>
						<span class="conv-main">
							<span class="conv-text">
								{#if r.name}<span class="conv-name">{r.name}</span> · {/if}{r.text}
								{#if r.preview}<code class="conv-value">{r.preview}</code>{/if}
							</span>
							{#if r.detail}<span class="conv-detail">{r.detail}</span>{/if}
						</span>
					</button>
				{/each}
			{/each}
			{#if rows.length > limit}
				<button class="conv-more" bind:this={moreEl} onclick={() => (limit += REPORT_PAGE)}>
					{tr('conv.panel.more', { shown: Math.min(limit, rows.length), total: rows.length })}
				</button>
			{/if}
		{/if}
	</div>
</div>

<style>
	.conversion-panel {
		display: flex;
		flex-direction: column;
		height: 100%;
		background-color: var(--color-bg-secondary);
		font-size: 12px;
	}

	.conv-header {
		flex-shrink: 0;
		padding: 4px 8px;
		border-bottom: 1px solid var(--color-border);
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.conv-line {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.conv-map { color: var(--color-text-primary); }
	.conv-type, .conv-which, .conv-label { color: var(--color-text-secondary); }
	.conv-spacer { flex: 1; }

	.conv-fallback {
		color: var(--color-warning);
		font-size: 11px;
	}

	.conv-chip {
		font-size: 10px;
		padding: 1px 6px;
		border-radius: 8px;
		background: var(--color-bg-tertiary);
		color: var(--color-text-secondary);
	}

	.conv-note {
		font-size: 10px;
		color: var(--color-text-secondary);
		opacity: 0.8;
	}

	.conv-btn, .conv-validation, .conv-filter, .conv-more {
		padding: 2px 8px;
		border: 1px solid var(--color-border);
		border-radius: 3px;
		background: none;
		color: var(--color-text-secondary);
		font-size: 11px;
		font-family: inherit;
		cursor: pointer;
	}

	.conv-btn:hover, .conv-validation:hover, .conv-more:hover { color: var(--color-accent); }
	.conv-validation.clean { color: var(--color-success, #a6e3a1); border-color: var(--color-success, #a6e3a1); }
	.conv-validation.has-errors { color: var(--color-error); border-color: var(--color-error); }

	.conv-filter { border-radius: 10px; opacity: 0.6; }
	.conv-filter.active { opacity: 1; background-color: var(--color-bg-tertiary); color: var(--color-text-primary); }
	.conv-filter.warning { color: var(--color-warning); }
	.conv-filter.info { color: var(--color-accent); }

	.conv-check {
		display: flex;
		align-items: center;
		gap: 4px;
		font-size: 11px;
		color: var(--color-text-secondary);
		cursor: pointer;
	}

	.conv-select {
		padding: 2px 4px;
		border: 1px solid var(--color-border);
		border-radius: 3px;
		background-color: var(--color-bg-tertiary);
		color: var(--color-text-primary);
		font-size: 11px;
		font-family: inherit;
	}

	.conv-blocked {
		font-size: 11px;
		color: var(--color-warning, #d7ba7d);
	}

	.conv-list {
		flex: 1;
		overflow-y: auto;
	}

	.conv-empty {
		padding: 16px;
		text-align: center;
		color: var(--color-text-secondary);
		font-style: italic;
	}

	.conv-group {
		position: sticky;
		top: 0;
		padding: 3px 8px;
		font-size: 11px;
		font-weight: 600;
		color: var(--color-text-secondary);
		background-color: var(--color-bg-tertiary);
		border-bottom: 1px solid var(--color-border);
	}

	.conv-row {
		display: flex;
		align-items: flex-start;
		gap: 8px;
		width: 100%;
		padding: 3px 8px;
		background: none;
		border: none;
		border-bottom: 1px solid var(--color-border);
		color: var(--color-text-primary);
		font-size: 12px;
		font-family: inherit;
		text-align: left;
		cursor: pointer;
	}

	.conv-row:hover { background-color: var(--color-bg-tertiary); }
	.conv-row.inert { cursor: default; }
	.conv-row.inert:hover { background: none; }

	.conv-icon { flex-shrink: 0; width: 16px; text-align: center; color: var(--color-text-secondary); }
	.conv-row.error .conv-icon { color: var(--color-error); }
	.conv-row.warning .conv-icon { color: var(--color-warning); }
	.conv-row.info .conv-icon { color: var(--color-accent); }

	.conv-place {
		flex: 0 0 auto;
		min-width: 70px;
		font-weight: 600;
		color: var(--color-segment);
		font-family: 'JetBrains Mono', monospace;
		font-size: 11px;
	}

	.conv-main {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}

	.conv-text {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.conv-name { color: var(--color-text-secondary); }

	.conv-value {
		margin-left: 8px;
		font-family: 'JetBrains Mono', monospace;
		font-size: 11px;
		color: var(--color-text-secondary);
	}

	.conv-detail {
		font-size: 10px;
		color: var(--color-text-secondary);
		opacity: 0.8;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.conv-more { margin: 6px 8px; font-size: 12px; }
</style>
