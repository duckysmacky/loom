<script lang="ts">
	import { taskStatusLabel } from '$lib/i18n';
	import type { NodeResponse } from '$lib/types/NodeResponse';
	import type { TaskResponse } from '$lib/types/TaskResponse';
	import type { TaskStatus } from '$lib/types/TaskStatus';

	/**
	 * One task on the planner chart: a card spanning its units, colored by the
	 * task (else its node). The page owns dragging; this only reports where a
	 * drag starts - on the body (move) or the right edge (resize).
	 */
	let {
		task,
		node,
		color,
		status,
		left,
		width,
		dragging = false,
		invalid = false,
		highlight = false,
		selected = false,
		ondragstart,
		onactivate
	}: {
		task: TaskResponse;
		node: NodeResponse | undefined;
		color: string;
		/** Shown status - previewed from the Now line while it's dragged. */
		status: TaskStatus;
		left: number;
		width: number;
		dragging?: boolean;
		invalid?: boolean;
		highlight?: boolean;
		selected?: boolean;
		ondragstart: (event: PointerEvent, mode: 'move' | 'resize') => void;
		/** Enter or Space on the focused card. */
		onactivate: (event: KeyboardEvent) => void;
	} = $props();

	// Too narrow for text: the tooltip still names it.
	const compact = $derived(width < 24);
	const showNode = $derived(width >= 64);
	const caption = $derived(
		[task.title, node?.title, taskStatusLabel(status)].filter(Boolean).join(' · ')
	);
</script>

<div
	class={['task', status, { dragging, invalid, highlight, selected, compact }]}
	style:left="{left}px"
	style:width="{width}px"
	style:--task-color={color}
	role="button"
	tabindex="0"
	title={caption}
	aria-label={caption}
	aria-pressed={selected}
	data-task-id={task.id}
	onpointerdown={(event) => ondragstart(event, 'move')}
	onkeydown={(event) => {
		if (event.key === 'Enter' || event.key === ' ') {
			event.preventDefault();
			onactivate(event);
		}
	}}
>
	{#if !compact}
		<span class="title">
			{#if status === 'completed'}<span class="check" aria-hidden="true">✓</span>{/if}
			{task.title}
		</span>
		{#if node && showNode}<span class="node">{node.title}</span>{/if}
	{/if}
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="resize"
		onpointerdown={(event) => {
			event.stopPropagation();
			ondragstart(event, 'resize');
		}}
	></div>
</div>

<style>
	/* Inset inside its unit span (and row), so neighbours never touch. */
	.task {
		position: absolute;
		top: 8px;
		bottom: 8px;
		margin-left: 2px;
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: 3px;
		padding: 0 8px 0 7px;
		background: var(--surface);
		border: var(--border-width) solid var(--task-color);
		border-left-width: 5px;
		color: var(--ink);
		overflow: hidden;
		cursor: grab;
		user-select: none;
		touch-action: none;
		transition:
			transform var(--fast) var(--ease),
			background var(--fast) var(--ease);
	}

	.task:hover {
		transform: translateY(-1px);
	}

	.task:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}

	.selected {
		box-shadow: 0 0 0 3px var(--accent);
	}

	/* Under the Now line: filled with its color. */
	.in_progress {
		background: var(--task-color);
		color: var(--on-ink);
	}

	.completed {
		background: color-mix(in srgb, var(--task-color) 14%, var(--surface));
		border-style: dashed;
		border-left-style: solid;
		color: var(--ink-2);
	}

	.compact {
		padding: 0;
	}

	.dragging {
		z-index: 4;
		cursor: grabbing;
		opacity: 0.85;
		transform: none;
	}

	.invalid {
		border-color: var(--warn);
		background: var(--warn-tint);
		color: var(--warn);
	}

	.highlight {
		animation: flash 1.6s var(--ease) 2;
	}

	@keyframes flash {
		50% {
			outline: 3px solid var(--accent);
			outline-offset: 3px;
		}
	}

	.title,
	.node {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.title {
		font: 700 13px/1.15 var(--font-display);
	}

	.check {
		color: var(--ok);
		margin-right: 2px;
	}

	.node {
		font: 500 9.5px/1.1 var(--font-mono);
		letter-spacing: 0.08em;
		text-transform: uppercase;
		opacity: 0.8;
	}

	.resize {
		position: absolute;
		top: 0;
		right: 0;
		bottom: 0;
		width: 16px;
		max-width: 45%;
		cursor: ew-resize;
	}

	@media (pointer: coarse) {
		.resize {
			width: 24px;
		}
	}

	.resize:hover {
		background: color-mix(in srgb, currentColor 18%, transparent);
	}
</style>
