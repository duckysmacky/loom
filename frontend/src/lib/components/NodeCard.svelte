<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { Pointer } from '@lucide/svelte';
	import KindMark from '$lib/components/KindMark.svelte';
	import Badge from '$lib/components/ui/Badge.svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import ProgressBar from '$lib/components/ui/ProgressBar.svelte';
	import { nodesApi } from '$lib/api/endpoints';
	import {
		canPoke,
		accentColor,
		borderStyle,
		incrementedProgress,
		notesExcerpt,
		progressPair,
		progressText,
		relativeDays,
		requirementsOf,
		tierBorderWidth
	} from '$lib/graph/display';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import { notify } from '$lib/stores/toasts.svelte';
	import { openNode } from '$lib/navigation';
	import type { NodeResponse } from '$lib/types/NodeResponse';
	import type { Snippet } from 'svelte';

	let {
		node,
		feature = false,
		showPoke = prefs.pokeFromCards,
		lead,
		children
	}: {
		node: NodeResponse;
		/** Dashboard-size card with the notes excerpt and "touched" line. */
		feature?: boolean;
		showPoke?: boolean;
		/** Rendered first in the head row (e.g. a path's expand toggle). */
		lead?: Snippet;
		children?: Snippet;
	} = $props();

	const kind = $derived(node.kind);
	const border = $derived(borderStyle(node));
	const unmet = $derived(
		requirementsOf(node.id, graph.edges, graph.nodeById).filter((requirement) => !requirement.met)
	);
	const progress = $derived(progressPair(node));
	const pokeable = $derived(showPoke && canPoke(node));

	const nextProgress = $derived(incrementedProgress(node));

	function increment(event: MouseEvent) {
		// The card itself opens the detail view - keep the click here.
		event.stopPropagation();
		if (nextProgress !== null) {
			graph.mutate(() => nodesApi.update(node.id, { progress_current: nextProgress }));
		}
	}

	let pulsing = $state(false);

	async function poke(event: MouseEvent) {
		event.stopPropagation();
		const poked = await graph.poke(node);
		if (poked) {
			notify(m.poked({ title: node.title }));
			pulsing = true;
			setTimeout(() => (pulsing = false), 400);
		}
	}
</script>

<!-- NodeCard: 2px border, squared, no shadow. The border carries meaning - see
borderStyle(): line = kind (dotted when paused), colour = status. -->
<div
	class="card line-{border.line} tone-{border.tone}"
	class:feature
	class:path={kind === 'path'}
	style:border-width={tierBorderWidth(node.focus)}
	role="button"
	tabindex="0"
	onclick={() => openNode(node.id)}
	onkeydown={(event) => {
		if (event.target === event.currentTarget && (event.key === 'Enter' || event.key === ' ')) {
			event.preventDefault();
			openNode(node.id);
		}
	}}
>
	<div class="head">
		{@render lead?.()}
		<!-- The kind mark doubles as the accent swatch. -->
		<span class="accent" style:color={accentColor(node)} aria-hidden="true"
			><KindMark {kind} /></span
		>
		<span class="kind">{kind}</span>
		<Badge
			status={node.status}
			kind={node.kind}
			blocked={node.blocked}
			archived={node.archived}
			staleSince={node.stale_since}
		/>
		{#if feature}
			<span class="touched">
				{node.last_poked_at
					? m.dash_touched({ when: relativeDays(node.last_poked_at) })
					: m.card_never_touched()}
			</span>
		{/if}
	</div>

	<div class="title">{node.title}</div>

	<!-- Paths show their contents instead of a description. -->
	{#if node.notes && node.kind !== 'path'}
		<p class="excerpt">{notesExcerpt(node.notes, 3)}</p>
	{/if}

	{#if unmet.length}
		<div class="requires">
			{m.card_requires_unmet({ titles: unmet.map(({ node }) => node.title).join(', ') })}
		</div>
	{:else if progress}
		<div class="progress">
			<ProgressBar value={progress[0]} total={progress[1]} />
			<span>{progressText(node)}</span>
			{#if node.progress_total !== null}
				<button
					type="button"
					class="bump"
					disabled={nextProgress === null}
					title={m.card_bump()}
					onclick={increment}>+1</button
				>
			{/if}
		</div>
	{/if}

	{@render children?.()}

	{#if pokeable}
		<div class="actions">
			<span class:pulse={pulsing}>
				<Button variant="poke" onclick={poke} title={m.card_poke_title()} icon={Pointer}
					>{m.action_poke()}</Button
				>
			</span>
		</div>
	{/if}
</div>

<style>
	.card {
		background: var(--surface);
		border: var(--border-width) solid var(--frame);
		padding: var(--card-pad);
		cursor: pointer;
		display: flex;
		flex-direction: column;
		min-width: 0;
		/* Fills its slot, so cards line up; long content is clamped. */
		height: 100%;
		overflow: hidden;
		transition:
			transform var(--fast) var(--ease),
			border-color var(--fast) var(--ease);
	}

	/* A small lift on hover (no shadows in this system - the move is the cue). */
	.card:hover {
		border-color: var(--accent);
		transform: translateY(-2px);
	}

	.card:active {
		transform: translateY(0);
	}

	.pulse {
		animation: pulse 380ms var(--ease);
	}

	.card.line-dashed {
		border-style: dashed;
	}

	.card.line-dotted {
		border-style: dotted;
	}

	.card.tone-warn {
		border-color: var(--warn);
	}

	.card.tone-ok {
		border-color: var(--ok);
	}

	.card.tone-muted {
		border-color: var(--ink-2);
	}

	.card.tone-faded {
		border-color: var(--line);
		opacity: 0.7;
	}

	/* A path keeps its green (opaque here, translucent only as a box). */
	.card.path {
		background: var(--path-card);
	}

	.card.path:not(.tone-warn):not(.tone-ok) {
		border-color: var(--node-path);
	}

	.feature {
		padding: 16px 17px;
	}

	.head {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.accent {
		flex: none;
		font-size: 13px;
		line-height: 1;
	}

	.kind {
		font: 700 9.5px/1 var(--font-mono);
		letter-spacing: 0.14em;
		text-transform: uppercase;
		color: var(--ink-2);
	}

	.touched {
		margin-left: auto;
		font: 600 12px/1 var(--font-display);
		color: var(--ink-2);
	}

	.title {
		margin-top: 9px;
		font: 700 17px/1.15 var(--font-display);
		overflow-wrap: anywhere;
	}

	.feature .title {
		margin-top: 11px;
		font-size: 20px;
	}

	.excerpt {
		margin: 7px 0 0;
		font: 500 12.5px/1.5 var(--font-display);
		color: var(--ink-3);
		max-width: 620px;
		display: -webkit-box;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 3;
		line-clamp: 3;
		overflow: hidden;
	}

	.feature .excerpt {
		font-size: 13.5px;
		line-height: 1.55;
	}

	.requires {
		margin-top: 11px;
		font: 600 11.5px/1.35 var(--font-mono);
		color: var(--warn);
	}

	.progress {
		margin-top: 11px;
		display: flex;
		align-items: center;
		gap: 10px;
		font: 700 11.5px/1 var(--font-display);
		color: var(--ink-3);
	}

	.bump {
		flex: none;
		border: var(--border-width-hair) solid var(--line);
		background: var(--surface);
		padding: 4px 7px;
		font: 700 10.5px/1 var(--font-mono);
		color: var(--accent);
	}

	@media (pointer: coarse) {
		.bump {
			min-width: 36px;
			min-height: 32px;
		}
	}

	.bump:not(:disabled):hover {
		border-color: var(--accent);
	}

	.actions {
		/* Pinned to the bottom of a stretched card. */
		margin-top: auto;
		padding-top: 12px;
		display: flex;
		justify-content: flex-end;
	}
</style>
