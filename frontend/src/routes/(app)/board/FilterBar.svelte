<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { graph } from '$lib/stores/graph.svelte';
	import {
		activeBoardFilterCount,
		boardFilters,
		clearBoardFilters
	} from '$lib/stores/filters.svelte';
	import { focusLabel, kindLabel, statusLabel } from '$lib/i18n';

	type ListKey = 'kinds' | 'statuses' | 'focuses' | 'topicIds';

	const groups = $derived<{ key: ListKey; label: string; options: [string, string][] }[]>([
		{
			key: 'kinds',
			label: m.field_kind(),
			options: (['idea', 'project', 'study', 'path'] as const).map((kind) => [
				kind,
				kindLabel(kind)
			])
		},
		{
			key: 'statuses',
			label: m.field_status(),
			options: (['idea', 'queued', 'active', 'paused', 'done'] as const).map((status) => [
				status,
				statusLabel(status)
			])
		},
		{
			key: 'focuses',
			label: m.field_focus(),
			options: (['primary', 'secondary', 'background'] as const).map((focus) => [
				focus,
				focusLabel(focus)
			])
		},
		{
			key: 'topicIds',
			label: m.field_tag(),
			options: graph.topics.map((topic) => [topic.id, topic.name])
		}
	]);

	function toggle(key: ListKey, value: string) {
		const list = boardFilters[key] as string[];
		boardFilters[key] = (
			list.includes(value) ? list.filter((item) => item !== value) : [...list, value]
		) as never;
	}

	const activeChips = $derived(
		groups.flatMap((group) =>
			(boardFilters[group.key] as string[]).map((value) => ({
				key: group.key,
				value,
				text: `${group.label}: ${group.options.find(([option]) => option === value)?.[1] ?? value}`
			}))
		)
	);
	const anyActive = $derived(activeBoardFilterCount() > 0);
</script>

<div class="filter-bar">
	<input
		class="field search"
		type="search"
		placeholder={m.filter_placeholder()}
		aria-label={m.filter_label()}
		bind:value={boardFilters.search}
	/>

	<!-- Native <details> dropdowns: no JS needed for open/close. -->
	{#each groups as group (group.key)}
		<details class="menu">
			<summary>{group.label} ▾</summary>
			<div class="options">
				{#each group.options as [value, label] (value)}
					<label>
						<input
							type="checkbox"
							checked={(boardFilters[group.key] as string[]).includes(value)}
							onchange={() => toggle(group.key, value)}
						/>
						{label}
					</label>
				{:else}
					<span class="muted">{m.filter_none_yet()}</span>
				{/each}
			</div>
		</details>
	{/each}

	<label class="archived">
		<input type="checkbox" bind:checked={boardFilters.showIdeas} />
		{m.filter_show_ideas()}
	</label>

	<label class="archived">
		<input type="checkbox" bind:checked={boardFilters.showDone} />
		{m.filter_show_done()}
	</label>

	<label class="archived">
		<input type="checkbox" bind:checked={boardFilters.showArchived} />
		{m.filter_show_archived()}
	</label>

	{#each activeChips as chip (chip.key + chip.value)}
		<button type="button" class="chip" onclick={() => toggle(chip.key, chip.value)}>
			{chip.text} ✕
		</button>
	{/each}

	{#if anyActive}
		<button type="button" class="clear" onclick={clearBoardFilters}>{m.filter_clear()}</button>
	{/if}
	<span class="note">{m.filter_note()}</span>
</div>

<svelte:window
	onclick={(event) => {
		// Close any open dropdown when clicking outside it.
		for (const menu of document.querySelectorAll('.filter-bar details[open]')) {
			if (!menu.contains(event.target as Node)) menu.removeAttribute('open');
		}
	}}
/>

<style>
	.filter-bar {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.search {
		width: 200px;
		padding: 7px 10px;
	}

	.menu {
		position: relative;
	}

	summary {
		list-style: none;
		cursor: pointer;
		font: 600 12px/1 var(--font-display);
		color: var(--ink-3);
		background: var(--surface);
		border: var(--border-width-hair) solid var(--line);
		padding: 8px 11px;
		user-select: none;
	}

	summary::-webkit-details-marker {
		display: none;
	}

	.menu[open] summary {
		border-color: var(--ink);
		color: var(--ink);
	}

	.options {
		animation: drop-in var(--fast) var(--ease);
		position: absolute;
		top: calc(100% + 4px);
		left: 0;
		z-index: 30;
		min-width: 160px;
		max-height: 280px;
		overflow-y: auto;
		background: var(--surface);
		border: var(--border-width) solid var(--frame);
		padding: 6px;
		display: flex;
		flex-direction: column;
	}

	.options label,
	.archived {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 6px 8px;
		font: 600 12.5px/1 var(--font-display);
		color: var(--ink);
		cursor: pointer;
		white-space: nowrap;
	}

	.options label:hover {
		background: var(--surface-2);
	}

	.archived {
		color: var(--ink-3);
	}

	input[type='checkbox'] {
		accent-color: var(--accent);
		margin: 0;
	}

	.chip {
		font: 600 12px/1 var(--font-display);
		color: var(--ink-3);
		background: var(--surface-2);
		border: var(--border-width-hair) solid var(--line);
		padding: 7px 11px;
	}

	.clear {
		border: none;
		background: none;
		font: 700 12px/1 var(--font-display);
		color: var(--accent);
		padding: 7px 4px;
	}

	.note {
		font: 600 11.5px/1 var(--font-display);
		color: var(--ink-2);
	}

	@media (max-width: 700px) {
		.filter-bar {
			display: grid;
			grid-template-columns: 1fr 1fr;
			gap: 8px;
		}

		.search {
			grid-column: 1 / -1;
			width: 100%;
			padding: 10px 12px;
		}

		summary {
			padding: 12px;
			font-size: 13px;
		}

		/* Right-column menus open leftwards so they stay on screen. */
		.menu:nth-of-type(even) .options {
			left: auto;
			right: 0;
		}

		.options label {
			padding: 11px 8px;
			font-size: 14px;
		}

		.archived {
			grid-column: 1 / -1;
			padding: 10px 2px;
			font-size: 13.5px;
		}

		.archived input {
			width: 18px;
			height: 18px;
		}

		.chip,
		.clear {
			padding: 10px 11px;
			text-align: left;
		}

		.note {
			display: none;
		}
	}
</style>
