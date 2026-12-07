<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { slide } from 'svelte/transition';
	import { periodsApi } from '$lib/api/endpoints';
	import DateInput from '$lib/components/ui/DateInput.svelte';
	import { fromDateInput, toDateInput } from '$lib/graph/display';
	import { ms } from '$lib/motion';
	import { graph } from '$lib/stores/graph.svelte';
	import { notifyError } from '$lib/stores/toasts.svelte';
	import { focusLabel } from '$lib/i18n';
	import type { ActivePeriodResponse } from '$lib/types/ActivePeriodResponse';
	import type { NodeFocus } from '$lib/types/NodeFocus';
	import type { NodeResponse } from '$lib/types/NodeResponse';

	/**
	 * Manual active/paused history, independent of the "Track active
	 * periods" setting - always available, for backfilling or correcting
	 * what the auto-tracking missed (or when it's off entirely).
	 */
	let { node }: { node: NodeResponse } = $props();

	let periods = $state<ActivePeriodResponse[]>([]);

	// Refetch when the node changes or the graph reloads after a mutation.
	$effect(() => {
		void graph.version;
		periodsApi
			.list(node.id)
			.then((loaded) => (periods = loaded))
			.catch(notifyError);
	});

	function addPeriod() {
		graph.mutate(() => periodsApi.add(node.id, { started_at: new Date().toISOString() }));
	}

	function setStarted(period: ActivePeriodResponse, value: string) {
		const started_at = fromDateInput(value);
		// The column isn't nullable - an emptied field is a no-op, not a clear.
		if (started_at) graph.mutate(() => periodsApi.update(period.id, { started_at }));
	}

	function setFocus(period: ActivePeriodResponse, focus: NodeFocus) {
		graph.mutate(() => periodsApi.update(period.id, { focus }));
	}

	function setEnded(period: ActivePeriodResponse, value: string) {
		graph.mutate(() => periodsApi.update(period.id, { ended_at: fromDateInput(value) }));
	}
</script>

<section>
	<div class="head">
		<span class="label">{m.periods_title()}</span>
		<button type="button" class="link" onclick={addPeriod}>{m.periods_add()}</button>
	</div>
	<p class="explain">
		{m.periods_explain()}
	</p>

	{#if periods.length}
		<ul class="items">
			{#each periods as period, index (period.id)}
				<li class="item" transition:slide={{ duration: ms(160) }}>
					{#if periods.length > 1}
						<span class="index">{index + 1}</span>
					{/if}
					<DateInput
						compact
						label={m.field_started()}
						value={toDateInput(period.started_at)}
						onchange={(value) => setStarted(period, value)}
					/>
					<span class="arrow">→</span>
					<DateInput
						compact
						label={m.periods_ended()}
						min={toDateInput(period.started_at)}
						value={toDateInput(period.ended_at)}
						onchange={(value) => setEnded(period, value)}
					/>
					<select
						class="field focus"
						aria-label={m.periods_focus()}
						value={period.focus}
						onchange={(event) => setFocus(period, event.currentTarget.value as NodeFocus)}
					>
						{#each ['primary', 'secondary', 'background'] as const as focus (focus)}
							<option value={focus}>{focusLabel(focus)}</option>
						{/each}
					</select>
					<button
						type="button"
						class="remove"
						aria-label={m.periods_delete()}
						onclick={() => graph.mutate(() => periodsApi.remove(period.id))}>✕</button
					>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<style>
	.head {
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.link {
		margin-left: auto;
		border: none;
		background: none;
		padding: 0;
		font: 700 11px/1 var(--font-display);
		color: var(--accent);
	}

	.explain {
		margin: 4px 0 0;
		font: 500 11.5px/1.4 var(--font-display);
		color: var(--ink-2);
	}

	.items {
		list-style: none;
		margin: 10px 0 0;
		padding: 0;
		display: flex;
		flex-direction: column;
	}

	.item {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 6px 4px;
		border-bottom: var(--border-width-hair) solid var(--surface-2);
	}

	.item:hover {
		background: var(--surface-2);
	}

	.arrow {
		flex: none;
		color: var(--ink-2);
	}

	.focus {
		flex: none;
		width: auto;
		padding: 5px 24px 5px 6px;
		font-size: 12px;
	}

	.index {
		flex: none;
		width: 14px;
		font: 700 11px/1 var(--font-mono);
		color: var(--ink-2);
		text-align: right;
	}

	.remove {
		margin-left: auto;
		border: none;
		background: none;
		padding: 2px 6px;
		font-size: 11px;
		color: var(--ink-2);
		opacity: 0;
	}

	/* No hover on touch: always visible and finger-sized. */
	@media (hover: none) {
		.remove {
			opacity: 0.7;
			min-width: 32px;
			min-height: 32px;
		}
	}

	.item:hover .remove,
	.remove:focus-visible {
		opacity: 1;
	}

	.remove:hover {
		color: var(--warn);
	}
</style>
