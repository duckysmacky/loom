<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import KindMark from '$lib/components/KindMark.svelte';
	import { flip } from 'svelte/animate';
	import Badge from '$lib/components/ui/Badge.svelte';
	import NodeCard from '$lib/components/NodeCard.svelte';
	import CollapseToggle from '$lib/components/ui/CollapseToggle.svelte';
	import ProgressBar from '$lib/components/ui/ProgressBar.svelte';
	import {
		TIER_COLOR,
		borderStyle,
		progressPair,
		progressText,
		tierBorderWidth
	} from '$lib/graph/display';
	import { openNode } from '$lib/navigation';
	import { isPathCollapsed, togglePathCollapsed } from '$lib/stores/prefs.svelte';
	import type { NodeResponse } from '$lib/types/NodeResponse';
	import {
		dragOverSlot,
		dragState,
		dropAtEnd,
		dropOnCard,
		endDrag,
		startDrag,
		type DropZone
	} from './drag.svelte';
	import PathBox from './PathBox.svelte';

	let {
		path,
		childrenOf
	}: {
		path: NodeResponse;
		/** The visible nodes inside a path, in display order. */
		childrenOf: (pathId: string) => NodeResponse[];
	} = $props();

	const inside = $derived(childrenOf(path.id));
	const progress = $derived(progressPair(path));
	const border = $derived(borderStyle(path));
	const zone = $derived<DropZone>({ kind: 'path', pathId: path.id });
	const collapsed = $derived(isPathCollapsed('organized', path.id));
	const toggle = () => togglePathCollapsed('organized', path.id);

	function dropInside(event: DragEvent) {
		event.preventDefault();
		event.stopPropagation();
		dropAtEnd(
			zone,
			inside.map((node) => node.id)
		);
	}
</script>

{#if collapsed}
	<!-- Collapsed: just the path's own card; dropping a node on it still
	     puts the node inside. -->
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="collapsed"
		class:drop-target={dragState.draggedId && dragState.draggedId !== path.id}
		ondragover={(event) => dragState.draggedId && event.preventDefault()}
		ondrop={dropInside}
	>
		<NodeCard node={path}>
			{#snippet lead()}
				<CollapseToggle collapsed ontoggle={toggle} />
			{/snippet}
			<div class="inside-count">
				{inside.length ? m.path_inside_count({ count: inside.length }) : m.path_empty()}
			</div>
		</NodeCard>
	</div>
{:else}
	<!-- A path is a box its nodes sit inside; sub-paths nest as boxes within it.
The translucent fill stacks, so deeper nesting reads darker. -->
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<section
		class="path-box line-{border.line} tone-{border.tone}"
		class:drop-target={dragState.draggedId && dragState.draggedId !== path.id}
		style:border-top-color={TIER_COLOR[path.focus ?? 'background']}
		style:border-left-width={tierBorderWidth(path.focus)}
		style:border-right-width={tierBorderWidth(path.focus)}
		style:border-bottom-width={tierBorderWidth(path.focus)}
		ondragover={(event) => dragState.draggedId && event.preventDefault()}
		ondrop={dropInside}
	>
		<div class="head-row">
			<CollapseToggle collapsed={false} ontoggle={toggle} />
			<button type="button" class="head" onclick={() => openNode(path.id)}>
				<span class="kind"><KindMark kind="path" /> {m.kind_path_lower()}</span>
				<Badge
					status={path.status}
					kind={path.kind}
					blocked={path.blocked}
					archived={path.archived}
					staleSince={path.stale_since}
				/>
				<span class="title">{path.title}</span>
				{#if progress}
					<span class="progress">
						<ProgressBar value={progress[0]} total={progress[1]} />
						<span>{progressText(path)}</span>
					</span>
				{/if}
			</button>
		</div>

		{#if inside.length}
			<div class="inside">
				{#each inside as node (node.id)}
					<!-- svelte-ignore a11y_no_static_element_interactions -->
					<div
						class={node.kind === 'path' ? 'path-slot' : 'card-slot'}
						class:dragging={dragState.draggedId === node.id}
						class:drop-before={dragState.overId === node.id && dragState.overBefore}
						class:drop-after={dragState.overId === node.id && !dragState.overBefore}
						draggable="true"
						ondragstart={() => startDrag(node.id)}
						ondragover={(event) => dragOverSlot(node.id, event)}
						ondrop={(event) => {
							event.preventDefault();
							event.stopPropagation();
							dropOnCard(
								node,
								zone,
								inside.map((n) => n.id)
							);
						}}
						ondragend={endDrag}
						animate:flip={{ duration: 200 }}
					>
						{#if node.kind === 'path'}
							<PathBox path={node} {childrenOf} />
						{:else}
							<NodeCard {node} />
						{/if}
					</div>
				{/each}
			</div>
		{:else}
			<p class="empty">{m.path_box_empty()}</p>
		{/if}
	</section>
{/if}

<style>
	/* Only as wide as its contents (cards wrap once it reaches the page edge). */
	.path-box {
		width: fit-content;
		max-width: 100%;
		min-width: var(--card-w);
		background: var(--path-fill);
		border: var(--border-width) dashed var(--node-path);
		border-top: 5px solid;
		padding: 0 14px 14px;
	}

	.collapsed {
		width: var(--card-w);
		height: var(--card-h);
	}

	.collapsed.drop-target {
		outline: var(--border-width) dashed var(--node-path);
		outline-offset: 3px;
	}

	.inside-count {
		margin-top: 8px;
		font: 600 10.5px/1 var(--font-mono);
		color: var(--node-path);
	}

	.head-row {
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.head {
		display: flex;
		align-items: center;
		gap: 10px;
		width: 100%;
		min-width: 0;
		padding: 12px 0;
		border: none;
		background: none;
		text-align: left;
		color: var(--ink);
	}

	.head:hover .title {
		color: var(--accent);
	}

	.kind {
		font: 700 9.5px/1 var(--font-mono);
		letter-spacing: 0.14em;
		text-transform: uppercase;
		color: var(--node-path);
	}

	.title {
		font: 700 17px/1.2 var(--font-display);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.progress {
		margin-left: auto;
		display: flex;
		align-items: center;
		gap: 10px;
		flex: 0 1 180px;
		min-width: 110px;
		font: 600 11.5px/1 var(--font-mono);
		color: var(--ink-2);
		white-space: nowrap;
	}

	.inside {
		display: flex;
		flex-wrap: wrap;
		gap: 12px;
		align-items: flex-start;
	}

	/* Fixed card footprint shared with the Organized page (--card-w/--card-h). */
	.card-slot {
		width: var(--card-w);
		height: var(--card-h);
	}

	.path-slot {
		max-width: 100%;
	}

	.empty {
		margin: 0;
		width: var(--card-w);
		padding: 14px;
		border: var(--border-width-hair) dashed var(--node-path);
		font: 500 12.5px/1.4 var(--font-display);
		color: var(--ink-2);
	}

	/* Same border language as cards: dotted when paused, status colours. */
	.path-box.line-dotted {
		border-style: dotted;
		border-top-style: solid;
	}

	.path-box.tone-warn {
		border-color: var(--warn);
	}

	.path-box.tone-ok {
		border-color: var(--ok);
	}

	.path-box.tone-muted {
		border-color: var(--ink-2);
	}

	.path-box.tone-faded {
		border-color: var(--line);
		opacity: 0.7;
	}

	.glyph {
		font-size: 13px;
	}

	.kind {
		white-space: nowrap;
	}

	.path-box.drop-target {
		outline: var(--border-width-hair) dashed var(--accent);
		outline-offset: 2px;
	}

	.card-slot,
	.path-slot {
		cursor: grab;
	}

	.dragging {
		opacity: 0.4;
	}

	.drop-before {
		box-shadow: -3px 0 0 var(--accent);
	}

	.drop-after {
		box-shadow: 3px 0 0 var(--accent);
	}

	@media (max-width: 700px) {
		.path-box {
			width: 100%;
			min-width: 0;
			padding: 0 10px 10px;
		}

		.inside > * {
			width: 100%;
		}

		.head {
			flex-wrap: wrap;
			row-gap: 8px;
		}

		.title {
			flex: 1;
		}

		.progress {
			flex: 1 0 100%;
			margin-left: 0;
		}
	}
</style>
