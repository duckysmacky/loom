<script lang="ts" module>
	import { page } from '$app/state';
	import { graph } from '$lib/stores/graph.svelte';

	/** The node open in the detail panel, when it can hold tasks - a sensible default. */
	export function openTaskNode(): string {
		const id = page.url.searchParams.get('node');
		const node = id ? graph.nodeById.get(id) : undefined;
		return node && (node.kind === 'project' || node.kind === 'study') && !node.archived
			? node.id
			: '';
	}
</script>

<script lang="ts">
	import { m } from '$lib/paraglide/messages';

	/**
	 * Picks the project or study a task belongs to - the only kinds that hold
	 * tasks. Archived nodes are hidden unless already chosen.
	 */
	let { value = $bindable() }: { value: string } = $props();

	const candidates = $derived(
		graph.nodes
			.filter(
				(node) =>
					(node.kind === 'project' || node.kind === 'study') &&
					(!node.archived || node.id === value)
			)
			.toSorted((left, right) => left.title.localeCompare(right.title))
	);
</script>

{#if candidates.length}
	<label class="group">
		<span class="label">{m.task_node()}</span>
		<select class="field" bind:value>
			<option value="" disabled>{m.task_pick_node()}</option>
			{#each candidates as node (node.id)}
				<option value={node.id}>{node.title}</option>
			{/each}
		</select>
	</label>
{:else}
	<p class="empty">{m.task_no_nodes()}</p>
{/if}

<style>
	.group {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.empty {
		margin: 0;
		font: 500 12px/1.35 var(--font-display);
		color: var(--warn);
	}
</style>
