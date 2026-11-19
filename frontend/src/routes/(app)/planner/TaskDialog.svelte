<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { ExternalLink, Plus, Trash2, Undo2 } from '@lucide/svelte';
	import AccentPicker from '$lib/components/ui/AccentPicker.svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import Modal from '$lib/components/ui/Modal.svelte';
	import { tasksApi } from '$lib/api/endpoints';
	import { isPlaced, taskEnd, unitLabel } from '$lib/graph/planner';
	import { taskStatusLabel } from '$lib/i18n';
	import { openNode } from '$lib/navigation';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import type { PlannerRowResponse } from '$lib/types/PlannerRowResponse';
	import type { TaskResponse } from '$lib/types/TaskResponse';
	import type { TaskStatus } from '$lib/types/TaskStatus';

	/**
	 * Create or edit one task. A new task can come with a placement (the cell
	 * double-clicked on the chart); without one it starts unplaced.
	 */
	let {
		task,
		placement,
		rows,
		onclose
	}: {
		/** The task being edited; null creates one. */
		task: TaskResponse | null;
		placement: { rowId: string; start: number } | null;
		rows: PlannerRowResponse[];
		onclose: () => void;
	} = $props();

	const STATUSES: TaskStatus[] = ['not_started', 'in_progress', 'completed'];

	// The form starts from the task (or blank) once per opening - the page
	// mounts a fresh dialog each time.
	// svelte-ignore state_referenced_locally
	let title = $state(task?.title ?? '');
	// svelte-ignore state_referenced_locally
	let description = $state(task?.description ?? '');
	// svelte-ignore state_referenced_locally
	let color = $state<string | null>(task?.color ?? null);
	// svelte-ignore state_referenced_locally
	let nodeId = $state(task?.node_id ?? '');
	// svelte-ignore state_referenced_locally
	let duration = $state(task?.duration ?? 1);
	// svelte-ignore state_referenced_locally
	let status = $state<TaskStatus>(task?.status ?? 'not_started');
	let saving = $state(false);

	const candidates = $derived(
		graph.nodes
			.filter(
				(node) =>
					(node.kind === 'project' || node.kind === 'study') &&
					(!node.archived || node.id === nodeId)
			)
			.toSorted((left, right) => left.title.localeCompare(right.title))
	);
	const placed = $derived(task ? isPlaced(task) : placement !== null);
	const statusLocked = $derived(prefs.plannerAutoStatus && placed);
	const where = $derived.by(() => {
		if (task && isPlaced(task)) {
			const row = rows.find((candidate) => candidate.id === task.row_id);
			return m.task_placement({
				span: m.planner_span({ from: task.start_unit, to: taskEnd(task) }),
				row: row?.title ?? ''
			});
		}
		if (placement) {
			const row = rows.find((candidate) => candidate.id === placement.rowId);
			return m.task_placement({
				span: m.planner_span({ from: placement.start, to: placement.start + duration }),
				row: row?.title ?? ''
			});
		}
		return m.task_not_placed();
	});
	const valid = $derived(title.trim() !== '' && nodeId !== '' && duration >= 1);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!valid || saving) return;
		saving = true;
		const fields = {
			title: title.trim(),
			description,
			color,
			duration: Math.round(duration),
			...(statusLocked ? {} : { status })
		};
		const saved = await graph.mutate(() =>
			task
				? tasksApi.update(task.id, { ...fields, node_id: nodeId })
				: tasksApi.create(nodeId, {
						...fields,
						row_id: placement?.rowId ?? null,
						start_unit: placement?.start ?? null
					})
		);
		saving = false;
		if (saved) onclose();
	}

	async function unplace() {
		if (!task) return;
		const done = await graph.mutate(() =>
			tasksApi.update(task.id, { row_id: null, start_unit: null })
		);
		if (done) onclose();
	}

	async function remove() {
		if (!task) return;
		await graph.mutate(() => tasksApi.remove(task.id));
		onclose();
	}
</script>

<Modal open {onclose} label={task ? m.task_edit() : m.task_new()} width={560}>
	<form class="task-form" onsubmit={save}>
		<div class="label">{task ? m.task_edit() : m.task_new()}</div>
		<!-- svelte-ignore a11y_autofocus -->
		<input
			class="title"
			placeholder={m.task_title()}
			aria-label={m.task_title()}
			maxlength="200"
			autofocus={!task}
			bind:value={title}
		/>
		<p class="where">{where}</p>

		{#if candidates.length}
			<label class="group wide">
				<span class="label">{m.task_node()}</span>
				<select class="field" bind:value={nodeId}>
					<option value="" disabled>{m.task_pick_node()}</option>
					{#each candidates as node (node.id)}
						<option value={node.id}>{node.title}</option>
					{/each}
				</select>
			</label>
		{:else}
			<p class="empty">{m.task_no_nodes()}</p>
		{/if}

		<div class="row">
			<label class="group">
				<span class="label">{m.task_duration({ unit: unitLabel(prefs.plannerUnitLabel) })}</span>
				<input class="field number" type="number" min="1" max="1000" bind:value={duration} />
			</label>
			<label class="group">
				<span class="label">{m.task_status()}</span>
				<select class="field" bind:value={status} disabled={statusLocked}>
					{#each STATUSES as option (option)}
						<option value={option}>{taskStatusLabel(option)}</option>
					{/each}
				</select>
				{#if statusLocked}<span class="help">{m.task_status_auto()}</span>{/if}
			</label>
		</div>

		<div class="group">
			<span class="label">{m.task_color()}</span>
			<AccentPicker value={color} onchange={(value) => (color = value)} size="small" />
			<span class="help">{m.task_color_help()}</span>
		</div>

		<label class="group wide">
			<span class="label">{m.task_description()}</span>
			<textarea
				class="field"
				rows="4"
				maxlength="10000"
				placeholder={m.task_description_placeholder()}
				bind:value={description}></textarea>
		</label>

		<div class="actions">
			{#if task}
				<Button variant="quiet" icon={Trash2} onclick={remove}>{m.task_delete()}</Button>
				{#if isPlaced(task)}
					<Button variant="quiet" icon={Undo2} onclick={unplace}>{m.task_unplace()}</Button>
				{/if}
				<Button
					variant="quiet"
					icon={ExternalLink}
					onclick={() => {
						// Read before closing: the dialog's props go away with it.
						const nodeId = task.node_id;
						onclose();
						openNode(nodeId);
					}}>{m.task_open_node()}</Button
				>
			{/if}
			<span class="spacer"></span>
			<Button variant="secondary" onclick={onclose}>{m.action_cancel()}</Button>
			<Button
				type="submit"
				variant="primary"
				disabled={!valid || saving}
				icon={task ? undefined : Plus}>{task ? m.action_save() : m.action_create()}</Button
			>
		</div>
	</form>
</Modal>

<style>
	.task-form {
		padding: 20px 22px;
		display: flex;
		flex-direction: column;
		gap: 16px;
		max-height: 85vh;
		overflow-y: auto;
	}

	.title {
		border: none;
		border-bottom: var(--border-width) solid var(--frame);
		background: none;
		padding: 6px 0 8px;
		font: 700 20px/1.2 var(--font-display);
		color: var(--ink);
	}

	.title:focus {
		outline: none;
		border-bottom-color: var(--accent);
	}

	.where {
		margin: -8px 0 0;
		font: 500 11px/1.3 var(--font-mono);
		color: var(--ink-2);
	}

	.row {
		display: flex;
		gap: 18px;
		flex-wrap: wrap;
	}

	.group {
		display: flex;
		flex-direction: column;
		gap: 8px;
		align-items: flex-start;
	}

	.wide {
		align-items: stretch;
	}

	.number {
		width: 90px;
	}

	textarea {
		resize: vertical;
	}

	.help,
	.empty {
		font: 500 12px/1.35 var(--font-display);
		color: var(--ink-2);
	}

	.empty {
		margin: 0;
		color: var(--warn);
	}

	.actions {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.spacer {
		flex: 1;
	}
</style>
