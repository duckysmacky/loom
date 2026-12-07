<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { slide } from 'svelte/transition';
	import { CalendarPlus } from '@lucide/svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import ProgressBar from '$lib/components/ui/ProgressBar.svelte';
	import { ms } from '$lib/motion';
	import { tasksApi } from '$lib/api/endpoints';
	import { isPlaced, taskColor, taskEnd } from '$lib/graph/planner';
	import { taskStatusLabel } from '$lib/i18n';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import { notifyError } from '$lib/stores/toasts.svelte';
	import type { NodeResponse } from '$lib/types/NodeResponse';
	import type { TaskResponse } from '$lib/types/TaskResponse';
	import type { TaskStatus } from '$lib/types/TaskStatus';

	/** A project's or study's planner tasks: track them here, schedule them on the planner. */
	let { node }: { node: NodeResponse } = $props();

	const STATUSES: TaskStatus[] = ['not_started', 'in_progress', 'completed'];

	let tasks = $state<TaskResponse[]>([]);
	let newTitle = $state('');

	// Refetch when the node changes or the graph reloads after a mutation.
	$effect(() => {
		void graph.version;
		tasksApi
			.list(node.id)
			.then((loaded) => (tasks = loaded))
			.catch(notifyError);
	});

	const doneCount = $derived(tasks.filter((task) => task.status === 'completed').length);
	// The Now line owns a placed task's status while auto status is on.
	const statusEditable = (task: TaskResponse) => !(prefs.plannerAutoStatus && isPlaced(task));

	async function add(event: SubmitEvent) {
		event.preventDefault();
		const title = newTitle.trim();
		if (!title) return;
		newTitle = '';
		await graph.mutate(() => tasksApi.create(node.id, { title }));
	}
</script>

<section>
	<div class="head">
		<span class="label">{m.tasks_title()}</span>
		{#if tasks.length}
			<span class="count">{m.tasks_count({ done: doneCount, total: tasks.length })}</span>
		{/if}
	</div>

	{#if tasks.length}
		<div class="bar"><ProgressBar value={doneCount} total={tasks.length} height={7} /></div>
		<ul class="items">
			{#each tasks as task (task.id)}
				<li class={['item', task.status]} transition:slide={{ duration: ms(160) }}>
					<span class="swatch" style:background={taskColor(task, node)}></span>
					<a
						class="title"
						href="/planner?task={task.id}"
						title={m.tasks_open_planner({ title: task.title })}>{task.title}</a
					>
					<span class="span">
						{isPlaced(task)
							? m.planner_span({ from: task.start_unit, to: taskEnd(task) })
							: m.tasks_unplaced()}
					</span>
					{#if statusEditable(task)}
						<select
							class="field status"
							aria-label={m.tasks_status_of({ title: task.title })}
							value={task.status}
							onchange={(event) => {
								const status = event.currentTarget.value as TaskStatus;
								graph.mutate(() => tasksApi.update(task.id, { status }));
							}}
						>
							{#each STATUSES as status (status)}
								<option value={status}>{taskStatusLabel(status)}</option>
							{/each}
						</select>
					{:else}
						<span class="status-text" title={m.task_status_auto()}
							>{taskStatusLabel(task.status)}</span
						>
					{/if}
					<button
						type="button"
						class="remove"
						aria-label={m.tasks_delete({ title: task.title })}
						onclick={() => graph.mutate(() => tasksApi.remove(task.id))}>✕</button
					>
				</li>
			{/each}
		</ul>
	{:else}
		<div class="plan-one">
			<Button
				variant="poke"
				icon={CalendarPlus}
				onclick={() => graph.mutate(() => tasksApi.create(node.id, { title: node.title }))}
				>{m.tasks_plan_as_one()}</Button
			>
			<span class="hint">{m.tasks_plan_hint()}</span>
		</div>
	{/if}

	<form class="add" onsubmit={add}>
		<input
			class="field"
			placeholder={m.tasks_add()}
			aria-label={m.tasks_new()}
			maxlength="200"
			bind:value={newTitle}
		/>
	</form>
</section>

<style>
	.head {
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.count {
		margin-left: auto;
		font: 600 12px/1 var(--font-mono);
		color: var(--ink-2);
	}

	.bar {
		margin-top: 10px;
		display: flex;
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
		gap: 10px;
		padding: 5px 4px;
		border-bottom: var(--border-width-hair) solid var(--surface-2);
	}

	.item:hover {
		background: var(--surface-2);
	}

	.swatch {
		width: 4px;
		align-self: stretch;
		flex: none;
	}

	.title {
		flex: 1;
		min-width: 0;
		font: 500 14px/1.35 var(--font-display);
		color: var(--ink);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	.title:hover {
		color: var(--accent);
	}

	.completed .title {
		text-decoration: line-through;
		color: var(--ink-2);
	}

	.span,
	.status-text {
		flex: none;
		font: 500 11px/1 var(--font-mono);
		color: var(--ink-2);
	}

	.status {
		flex: none;
		width: auto;
		padding: 3px 26px 3px 6px;
		font-size: 12px;
	}

	.in_progress .status-text {
		color: var(--accent);
	}

	.remove {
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

	.plan-one {
		margin-top: 10px;
		display: flex;
		align-items: center;
		gap: 10px;
		flex-wrap: wrap;
	}

	.hint {
		font: 500 12px/1.35 var(--font-display);
		color: var(--ink-2);
	}

	.add {
		margin-top: 10px;
	}
</style>
