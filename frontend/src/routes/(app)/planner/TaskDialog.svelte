<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { ExternalLink, Plus, Trash2, Undo2 } from '@lucide/svelte';
	import AccentPicker from '$lib/components/ui/AccentPicker.svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import Modal from '$lib/components/ui/Modal.svelte';
	import TaskNodeSelect from '$lib/components/TaskNodeSelect.svelte';
	import { tasksApi } from '$lib/api/endpoints';
	import { isPlaced, unitLabel } from '$lib/graph/planner';
	import { taskStatusLabel } from '$lib/i18n';
	import { openNode } from '$lib/navigation';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import type { PlannerRowResponse } from '$lib/types/PlannerRowResponse';
	import type { TaskResponse } from '$lib/types/TaskResponse';
	import type { TaskStatus } from '$lib/types/TaskStatus';

	/**
	 * Create or edit one task. A new task can come with a placement (the cell
	 * double-clicked on the chart); without one it starts unplaced. The row and
	 * start fields place it without dragging (the way to schedule on touch).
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
	// svelte-ignore state_referenced_locally
	let rowId = $state(task?.row_id ?? placement?.rowId ?? '');
	// svelte-ignore state_referenced_locally
	let start = $state(task?.start_unit ?? placement?.start ?? 0);
	let saving = $state(false);

	const placed = $derived(rowId !== '');
	const statusLocked = $derived(prefs.plannerAutoStatus && placed);
	const where = $derived.by(() => {
		if (!placed) return m.task_not_placed();
		const row = rows.find((candidate) => candidate.id === rowId);
		return m.task_placement({
			span: m.planner_span({ from: start, to: start + duration }),
			row: row?.title ?? ''
		});
	});
	const valid = $derived(
		title.trim() !== '' &&
			nodeId !== '' &&
			duration >= 1 &&
			(!placed || (typeof start === 'number' && start >= 0))
	);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!valid || saving) return;
		saving = true;
		const fields = {
			title: title.trim(),
			description,
			color,
			duration: Math.round(duration),
			row_id: placed ? rowId : null,
			start_unit: placed ? Math.round(start) : null,
			...(statusLocked ? {} : { status })
		};
		const saved = await graph.mutate(() =>
			task
				? tasksApi.update(task.id, { ...fields, node_id: nodeId })
				: tasksApi.create(nodeId, fields)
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

		<TaskNodeSelect bind:value={nodeId} />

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

		<div class="row">
			<label class="group">
				<span class="label">{m.task_row()}</span>
				<select class="field" bind:value={rowId}>
					<option value="">{m.task_not_placed()}</option>
					{#each rows as row (row.id)}
						<option value={row.id}>{row.title}</option>
					{/each}
				</select>
			</label>
			{#if placed}
				<label class="group">
					<span class="label">{m.task_start({ unit: unitLabel(prefs.plannerUnitLabel) })}</span>
					<input class="field number" type="number" min="0" max="10000" bind:value={start} />
				</label>
			{/if}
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
		max-height: 85dvh;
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

	.help {
		font: 500 12px/1.35 var(--font-display);
		color: var(--ink-2);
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
