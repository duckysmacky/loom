<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { SlidersHorizontal } from '@lucide/svelte';
	import SegmentedControl from '$lib/components/ui/SegmentedControl.svelte';
	import Icon from '$lib/components/ui/Icon.svelte';
	import { activeBoardFilterCount } from '$lib/stores/filters.svelte';
	import { boardPanels, phone } from '$lib/stores/ui.svelte';
	import FilterBar from './FilterBar.svelte';

	let { children } = $props();

	type BoardView = 'organized' | 'canvas' | 'timeline' | 'cloth';
	const current = $derived(page.url.pathname.split('/')[2] as BoardView);
</script>

<div class="toolbar">
	<SegmentedControl
		label={m.board_view()}
		value={current}
		onchange={(view) => goto(`/board/${view}`)}
		options={[
			{ value: 'organized', label: m.nav_organized() },
			{ value: 'canvas', label: m.nav_canvas() },
			{ value: 'timeline', label: m.nav_timeline() },
			{ value: 'cloth', label: m.nav_cloth() }
		]}
	/>
	{#if phone.current}
		{@const count = activeBoardFilterCount()}
		<button
			type="button"
			class="filters-toggle"
			class:open={boardPanels.filtersOpen}
			aria-label={count ? `${m.filters_toggle()}: ${count}` : m.filters_toggle()}
			aria-expanded={boardPanels.filtersOpen}
			onclick={() => (boardPanels.filtersOpen = !boardPanels.filtersOpen)}
		>
			<Icon icon={SlidersHorizontal} size={16} always />
			{#if count}<span class="count">{count}</span>{/if}
		</button>
	{/if}
	{#if !phone.current || boardPanels.filtersOpen}
		<div class="filters"><FilterBar /></div>
	{/if}
</div>

{@render children()}

<style>
	.toolbar {
		display: flex;
		align-items: center;
		gap: 14px;
		flex-wrap: wrap;
		padding: 11px 22px;
		background: var(--surface);
		border-bottom: var(--border-width-hair) solid var(--line);
		position: relative;
		z-index: 10;
	}

	.filters {
		display: contents;
	}

	.filters-toggle {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		height: 38px;
		padding: 0 12px;
		border: var(--border-width-hair) solid var(--line);
		background: var(--surface);
		font: 600 13px/1 var(--font-display);
		color: var(--ink-3);
	}

	.filters-toggle.open {
		border-color: var(--ink);
		color: var(--ink);
	}

	.count {
		min-width: 18px;
		padding: 3px 5px;
		background: var(--accent);
		color: var(--on-accent);
		font: 700 10.5px/1 var(--font-mono);
		text-align: center;
	}

	@media (max-width: 700px) {
		.toolbar {
			flex-wrap: nowrap;
			gap: 8px;
			padding: 8px 12px;
			flex-direction: row;
		}

		.toolbar :global(.segmented) {
			flex: 1;
			display: flex;
		}

		.toolbar :global(.segmented button) {
			flex: 1;
			justify-content: center;
			padding: 9px 4px;
		}

		.filters {
			display: block;
			position: absolute;
			top: 100%;
			left: 0;
			right: 0;
			padding: 12px;
			background: var(--surface);
			border-bottom: var(--border-width) solid var(--frame);
			animation: drop-in var(--fast) var(--ease);
		}
	}
</style>
