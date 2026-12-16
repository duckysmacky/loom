<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { Undo2 } from '@lucide/svelte';
	import AccentPicker from '$lib/components/ui/AccentPicker.svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import Modal from '$lib/components/ui/Modal.svelte';
	import { tasksApi } from '$lib/api/endpoints';
	import { taskStatusLabel } from '$lib/i18n';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import type { TaskStatus } from '$lib/types/TaskStatus';
	import type { PlacedTask } from '$lib/graph/planner';

	/** Sets the status and/or color of several placed tasks; untouched fields stay per task. */
	let { tasks, onclose }: { tasks: PlacedTask[]; onclose: () => void } = $props();

	const STATUSES: TaskStatus[] = ['not_started', 'in_progress', 'completed'];

	// Undefined = keep each task's own.
	let status = $state<TaskStatus | undefined>();
	let color = $state<string | null | undefined>();
	let saving = $state(false);

	const statusLocked = $derived(prefs.plannerAutoStatus);
	const changed = $derived(status !== undefined || color !== undefined);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!changed || saving) return;
		saving = true;
		const saved = await graph.mutate(() =>
			tasksApi.updateMany(
				tasks.map(({ id }) => ({
					id,
					...(status === undefined ? {} : { status }),
					...(color === undefined ? {} : { color })
				}))
			)
		);
		saving = false;
		if (saved) onclose();
	}
</script>

<Modal open {onclose} label={m.tasks_edit({ count: tasks.length })}>
	<form class="group-form" onsubmit={save}>
		<div class="label">{m.tasks_edit({ count: tasks.length })}</div>

		<label class="group">
			<span class="label">{m.task_status()}</span>
			<select class="field" bind:value={status} disabled={statusLocked}>
				<option value={undefined}>{m.tasks_keep()}</option>
				{#each STATUSES as option (option)}
					<option value={option}>{taskStatusLabel(option)}</option>
				{/each}
			</select>
			{#if statusLocked}<span class="help">{m.task_status_auto()}</span>{/if}
		</label>

		<div class="group">
			<span class="label">{m.task_color()}</span>
			<AccentPicker
				value={color ?? null}
				onchange={(value) => (color = value ?? undefined)}
				size="small"
			/>
			<span class="help">
				{#if color === undefined}
					{m.tasks_color_keep()}
				{:else if color === null}
					{m.task_color_help()}
				{:else}
					{m.tasks_color_set()}
				{/if}
			</span>
			<Button
				variant="quiet"
				icon={Undo2}
				aria-pressed={color === null}
				onclick={() => (color = color === null ? undefined : null)}>{m.tasks_color_reset()}</Button
			>
		</div>

		<div class="actions">
			<Button variant="secondary" onclick={onclose}>{m.action_cancel()}</Button>
			<Button type="submit" variant="primary" disabled={!changed || saving}
				>{m.action_save()}</Button
			>
		</div>
	</form>
</Modal>

<style>
	.group-form {
		padding: 20px 22px;
		display: flex;
		flex-direction: column;
		gap: 16px;
	}

	.group {
		display: flex;
		flex-direction: column;
		gap: 8px;
		align-items: flex-start;
	}

	.help {
		font: 500 12px/1.35 var(--font-display);
		color: var(--ink-2);
	}

	.actions {
		display: flex;
		justify-content: flex-end;
		gap: 8px;
	}
</style>
