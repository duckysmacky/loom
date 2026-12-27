<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { Download, Upload } from '@lucide/svelte';
	import './settings.css';
	import { ApiError } from '$lib/api/client';
	import { transferApi } from '$lib/api/endpoints';
	import Button from '$lib/components/ui/Button.svelte';
	import Modal from '$lib/components/ui/Modal.svelte';
	import { shortDate } from '$lib/graph/display';
	import { errorMessage, kindLabel } from '$lib/i18n';
	import { graph } from '$lib/stores/graph.svelte';
	import { notify, notifyError } from '$lib/stores/toasts.svelte';
	import type { ExportQuery } from '$lib/types/ExportQuery';
	import type { ImportPreview } from '$lib/types/ImportPreview';
	import type { OnClash } from '$lib/types/OnClash';

	// Matches the backend's MAX_IMPORT_BYTES.
	const MAX_IMPORT_MB = 20;

	const PARTS: { key: keyof ExportQuery; label: () => string; help: () => string }[] = [
		{ key: 'topics', label: m.data_topics, help: m.data_topics_help },
		{ key: 'pokes', label: m.data_pokes, help: m.data_pokes_help },
		{ key: 'periods', label: m.data_periods, help: m.data_periods_help },
		{ key: 'layout', label: m.data_layout, help: m.data_layout_help },
		{ key: 'planner', label: m.data_planner, help: m.data_planner_help }
	];

	let include = $state<ExportQuery>({
		topics: true,
		pokes: true,
		periods: true,
		layout: true,
		planner: true
	});
	let exporting = $state(false);

	let fileInput: HTMLInputElement | undefined = $state();
	let reading = $state(false);
	let importing = $state(false);
	let error = $state('');
	let pending = $state.raw<{ file: unknown; preview: ImportPreview } | null>(null);

	const counts = $derived(
		pending
			? [
					{ label: m.data_count_nodes(), count: pending.preview.nodes },
					{ label: m.data_topics(), count: pending.preview.topics },
					{ label: m.data_pokes(), count: pending.preview.pokes },
					{ label: m.data_periods(), count: pending.preview.periods },
					{ label: m.data_count_notes(), count: pending.preview.notes },
					{ label: m.data_count_tasks(), count: pending.preview.tasks }
				].filter(({ count }) => count > 0)
			: []
	);
	const clashCount = $derived(
		pending
			? pending.preview.clashing_nodes.length +
					pending.preview.clashing_topics.length +
					pending.preview.other_clashes
			: 0
	);

	async function exportData() {
		exporting = true;
		try {
			const data = await transferApi.export(include);
			const url = URL.createObjectURL(
				new Blob([JSON.stringify(data)], { type: 'application/json' })
			);
			const today = new Date();
			const date = [today.getFullYear(), today.getMonth() + 1, today.getDate()]
				.map((part) => String(part).padStart(2, '0'))
				.join('-');
			const link = document.createElement('a');
			link.href = url;
			link.download = `loom-export-${date}.json`;
			link.click();
			// Some browsers read the blob only after the click returns.
			setTimeout(() => URL.revokeObjectURL(url), 60_000);
		} catch (caught) {
			notifyError(caught);
		} finally {
			exporting = false;
		}
	}

	function importError(caught: unknown): string {
		return caught instanceof ApiError && caught.status === 413
			? m.data_too_large_server()
			: errorMessage(caught);
	}

	async function chooseFile(event: Event & { currentTarget: HTMLInputElement }) {
		const input = event.currentTarget;
		const chosen = input.files?.[0];
		if (!chosen) return;
		error = '';
		reading = true;
		try {
			if (chosen.size > MAX_IMPORT_MB * 1024 * 1024) {
				error = m.data_too_large({ limit: MAX_IMPORT_MB });
				return;
			}
			let file: unknown;
			try {
				file = JSON.parse(await chosen.text());
			} catch {
				error = m.data_not_export();
				return;
			}
			pending = { file, preview: await transferApi.preview(file) };
		} catch (caught) {
			error = importError(caught);
		} finally {
			reading = false;
			// Lets the same file be picked again.
			input.value = '';
		}
	}

	async function runImport(onClash?: OnClash) {
		if (!pending || importing) return;
		const { file } = pending;
		importing = true;
		try {
			const result = await transferApi.import(file, onClash);
			const message = m.data_imported({
				added: result.nodes_added,
				replaced: result.nodes_replaced,
				kept: result.nodes_kept
			});
			const unplaced = result.tasks_unplaced
				? ` ${m.data_imported_unplaced({ count: result.tasks_unplaced })}`
				: '';
			notify(message + unplaced);
			await graph.load();
		} catch (caught) {
			error = importError(caught);
		} finally {
			importing = false;
			pending = null;
		}
	}

	function cancelImport() {
		if (!importing) pending = null;
	}
</script>

<section class="settings-section">
	<h2>{m.data_export()}</h2>
	<p class="explain">{m.data_export_explain()}</p>
	<div class="settings-row">
		<label class="toggle">
			<span>
				<span class="row-label">{m.data_nodes()}</span>
				<span class="row-help">{m.data_nodes_help()}</span>
			</span>
			<input type="checkbox" checked disabled />
		</label>
	</div>
	{#each PARTS as part (part.key)}
		<div class="settings-row">
			<label class="toggle">
				<span>
					<span class="row-label">{part.label()}</span>
					<span class="row-help">{part.help()}</span>
				</span>
				<input type="checkbox" bind:checked={include[part.key]} />
			</label>
		</div>
	{/each}
	<div class="settings-row">
		<span class="row-help">{m.data_file_readable()}</span>
		<Button variant="primary" icon={Download} onclick={exportData} disabled={exporting}
			>{m.data_export_action()}</Button
		>
	</div>
</section>

<section class="settings-section">
	<h2>{m.data_import()}</h2>
	<p class="explain">{m.data_import_explain()}</p>
	{#if error}<div class="error" role="alert">{error}</div>{/if}
	<div>
		<input
			bind:this={fileInput}
			type="file"
			accept=".json,application/json"
			hidden
			onchange={chooseFile}
		/>
		<Button icon={Upload} onclick={() => fileInput?.click()} disabled={reading}
			>{m.data_import_action()}</Button
		>
	</div>
</section>

<Modal open={pending !== null} onclose={cancelImport} label={m.data_import_title()} width={520}>
	{#if pending}
		<div class="import">
			<h2>{m.data_import_title()}</h2>
			<p>{m.data_exported_on({ date: shortDate(pending.preview.exported_at) })}</p>
			<ul>
				{#each counts as { label, count } (label)}
					<li>{m.data_count({ label, count })}</li>
				{/each}
			</ul>

			{#if clashCount > 0}
				<h3>{m.data_clash_title({ count: clashCount })}</h3>
				<!-- svelte-ignore a11y_no_noninteractive_tabindex (scrollable by keyboard) -->
				<ul class="clashes" tabindex="0" aria-label={m.data_clash_title({ count: clashCount })}>
					{#each pending.preview.clashing_nodes as clash, index (index)}
						<li><span class="kind">{kindLabel(clash.kind)}</span> {clash.title}</li>
					{/each}
					{#each pending.preview.clashing_topics as topic (topic)}
						<li><span class="kind">{m.data_clash_topic()}</span> {topic}</li>
					{/each}
					{#if pending.preview.other_clashes > 0}
						<li>{m.data_clash_other({ count: pending.preview.other_clashes })}</li>
					{/if}
				</ul>
				<p>{m.data_clash_skip_help()}</p>
				<p class="warn">{m.data_clash_override_help()}</p>
				<p>{m.data_clash_rest()}</p>
			{/if}

			<div class="actions">
				{#if importing}<span role="status">{m.data_importing()}</span>{/if}
				<Button variant="quiet" onclick={cancelImport} disabled={importing}
					>{m.action_cancel()}</Button
				>
				{#if clashCount > 0}
					<Button onclick={() => runImport('override')} disabled={importing}
						>{m.data_override()}</Button
					>
					<Button variant="primary" onclick={() => runImport('skip')} disabled={importing}
						>{m.data_skip()}</Button
					>
				{:else}
					<Button variant="primary" onclick={() => runImport()} disabled={importing}
						>{m.data_import()}</Button
					>
				{/if}
			</div>
		</div>
	{/if}
</Modal>

<style>
	.error {
		background: var(--warn-tint);
		border: var(--border-width-hair) solid var(--warn);
		padding: 9px 11px;
		font: 600 12.5px/1.4 var(--font-display);
	}

	.import {
		padding: 20px 22px;
		display: flex;
		flex-direction: column;
		gap: 10px;
		font: 500 13px/1.5 var(--font-display);
	}

	.import h2,
	.import h3,
	.import p,
	.import ul {
		margin: 0;
	}

	.import h2 {
		font: 700 15px/1.2 var(--font-display);
	}

	.import h3 {
		font: 700 13px/1.3 var(--font-display);
	}

	.import ul {
		padding-left: 18px;
	}

	.import .clashes {
		max-height: 180px;
		overflow-y: auto;
		padding: 8px 10px;
		list-style: none;
		border: var(--border-width-hair) solid var(--line);
		overflow-wrap: anywhere;
	}

	.kind {
		color: var(--ink-3);
	}

	.warn {
		color: var(--warn);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: 8px;
		padding-top: 12px;
		border-top: var(--border-width-hair) solid var(--line);
	}
</style>
