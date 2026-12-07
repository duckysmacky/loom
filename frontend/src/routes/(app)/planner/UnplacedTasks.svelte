<script module lang="ts">
	/** dataTransfer type carrying a task id from the panel onto a planner row. */
	export const TASK_DRAG_TYPE = 'application/x-loom-task';
</script>

<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { Plus } from '@lucide/svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import { taskColor } from '$lib/graph/planner';
	import { taskStatusLabel } from '$lib/i18n';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs, savePrefs } from '$lib/stores/prefs.svelte';
	import { phone } from '$lib/stores/ui.svelte';
	import type { TaskResponse } from '$lib/types/TaskResponse';

	/** Tasks not on the chart yet. Drag one onto a row to schedule it. */
	let {
		tasks,
		highlight,
		onopen,
		oncreate,
		ondrag
	}: {
		tasks: TaskResponse[];
		highlight: string | null;
		onopen: (task: TaskResponse) => void;
		oncreate: () => void;
		/** The task being dragged out of the panel (null when the drag ends). */
		ondrag: (task: TaskResponse | null) => void;
	} = $props();

	let query = $state('');

	const listed = $derived.by(() => {
		const needle = query.trim().toLowerCase();
		return tasks.filter(
			(task) =>
				task.title.toLowerCase().includes(needle) ||
				(graph.nodeById.get(task.node_id)?.title.toLowerCase().includes(needle) ?? false)
		);
	});

	// Shares its open/closed state with the canvas's Unplaced panel.
	function toggle() {
		prefs.unplacedPanelOpen = !prefs.unplacedPanelOpen;
		savePrefs();
	}
</script>

<aside class={['unplaced', { expanded: prefs.unplacedPanelOpen }]}>
	<button type="button" class="tab" aria-expanded={prefs.unplacedPanelOpen} onclick={toggle}>
		{m.planner_unplaced_tab({ count: tasks.length })}
	</button>
	{#if prefs.unplacedPanelOpen}
		<div class="body">
			<div class="head">
				<span class="label">{m.planner_unplaced()}</span>
				<Button variant="quiet" icon={Plus} onclick={oncreate}>{m.task_new()}</Button>
			</div>
			<span class="hint">{m.planner_unplaced_hint()}</span>
			<input class="field" type="search" placeholder={m.planner_find_task()} bind:value={query} />
			<ul class="list">
				{#each listed as task (task.id)}
					{@const node = graph.nodeById.get(task.node_id)}
					<li
						class={{ highlight: task.id === highlight }}
						draggable="true"
						ondragstart={(event) => {
							event.dataTransfer?.setData(TASK_DRAG_TYPE, task.id);
							if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
							ondrag(task);
						}}
						ondragend={() => ondrag(null)}
					>
						<span class="swatch" style:background={taskColor(task, node)}></span>
						<button
							type="button"
							class="row-main"
							onclick={() => {
								// The phone sheet covers the chart: close it so the placed task shows.
								if (phone.current) toggle();
								onopen(task);
							}}
						>
							<span class="title">{task.title}</span>
							<span class="meta"
								>{node?.title ?? ''} · {taskStatusLabel(task.status)} · {task.duration}</span
							>
						</button>
					</li>
				{:else}
					<li class="none">{m.planner_no_unplaced()}</li>
				{/each}
			</ul>
		</div>
	{/if}
</aside>

<style>
	.unplaced {
		display: flex;
		background: var(--surface);
		border-left: var(--border-width-hair) solid var(--line);
		min-height: 0;
	}

	.unplaced.expanded {
		width: 30%;
		min-width: 240px;
		max-width: 380px;
	}

	.tab {
		writing-mode: vertical-rl;
		padding: 14px 7px;
		border: none;
		border-right: var(--border-width-hair) solid var(--line);
		background: var(--surface-2);
		font: 700 10px/1 var(--font-mono);
		letter-spacing: 0.12em;
		text-transform: uppercase;
		color: var(--ink-2);
		cursor: pointer;
	}

	.tab:hover {
		color: var(--ink);
	}

	.body {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 14px;
		overflow-y: auto;
	}

	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}

	.hint {
		font: 500 10.5px/1.3 var(--font-mono);
		color: var(--ink-2);
	}

	.list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.list li {
		display: flex;
		align-items: stretch;
		gap: 9px;
		padding: 8px 10px 8px 0;
		border: var(--border-width-hair) solid var(--line);
		background: var(--surface);
		cursor: grab;
	}

	.list li.highlight {
		border-color: var(--accent);
		box-shadow: inset 3px 0 0 var(--accent);
	}

	.swatch {
		width: 4px;
		flex: none;
	}

	.row-main {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 4px;
		border: none;
		background: none;
		padding: 0;
		text-align: left;
		color: var(--ink);
	}

	.row-main:hover .title {
		color: var(--accent);
	}

	.title,
	.meta {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.title {
		font: 700 13px/1.25 var(--font-display);
	}

	.meta {
		font: 500 10.5px/1 var(--font-mono);
		color: var(--ink-2);
	}

	.list li.none {
		padding: 10px;
		border-style: dashed;
		cursor: default;
		font: 500 12px/1.3 var(--font-display);
		color: var(--ink-2);
	}

	/* Phones: a chip over the chart that opens a bottom sheet. */
	@media (max-width: 700px) {
		.unplaced {
			position: absolute;
			right: 10px;
			bottom: 10px;
			z-index: 8;
			border: var(--border-width-hair) solid var(--line);
		}

		.tab {
			writing-mode: horizontal-tb;
			padding: 12px;
			border-right: none;
		}

		.unplaced.expanded {
			inset: auto 0 0;
			width: auto;
			min-width: 0;
			max-width: none;
			height: 70%;
			flex-direction: column;
			border: none;
			border-top: var(--border-width) solid var(--frame);
			animation: rise-in var(--normal) var(--ease);
		}

		.expanded .tab {
			border-bottom: var(--border-width-hair) solid var(--line);
			text-align: left;
		}

		.hint {
			display: none;
		}

		.row-main {
			min-height: 40px;
		}
	}
</style>
