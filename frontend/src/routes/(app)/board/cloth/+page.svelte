<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { getLocale } from '$lib/paraglide/runtime';
	import { Download } from '@lucide/svelte';
	import { boardApi } from '$lib/api/endpoints';
	import Button from '$lib/components/ui/Button.svelte';
	import SegmentedControl from '$lib/components/ui/SegmentedControl.svelte';
	import { endsPerThread, weave, type Cloth, type ClothRange } from '$lib/graph/cloth';
	import { accentColor, shortDate, toDateInput } from '$lib/graph/display';
	import { openNode } from '$lib/navigation';
	import { boardFilters, matchesBoardFilters } from '$lib/stores/filters.svelte';
	import { graph } from '$lib/stores/graph.svelte';
	import { notify, notifyError } from '$lib/stores/toasts.svelte';
	import { phone } from '$lib/stores/ui.svelte';
	import type { TimelineResponse } from '$lib/types/TimelineResponse';
	import { DAY_HEIGHT, THREAD, makeSwatch, paintCloth } from './paint';

	const GUTTER = 56;
	/** Saved images are this sharp whatever the screen. */
	const PRINT_SCALE = 3;

	let timeline = $state.raw<TimelineResponse | null>(null);
	$effect(() => {
		void graph.version;
		boardApi
			.timeline()
			.then((response) => (timeline = response))
			.catch(notifyError);
	});

	let range = $state<ClothRange>('season');
	const nodes = $derived(graph.nodes.filter(matchesBoardFilters));
	const cloth = $derived<Cloth>(
		timeline ? weave(nodes, timeline.pokes, timeline.periods, range) : { days: [], threads: [] }
	);
	const pokeCounts = $derived(
		cloth.threads.map((thread) => thread.pokes.reduce((sum, count) => sum + count, 0))
	);
	const pokeTotal = $derived(pokeCounts.reduce((sum, count) => sum + count, 0));
	const daysWorked = $derived(
		cloth.days.filter((_, row) => cloth.threads.some((thread) => thread.pokes[row])).length
	);

	let available = $state(0);
	const ends = $derived(endsPerThread(available - GUTTER, cloth.threads.length, THREAD));
	const threadWidth = $derived(ends * THREAD);
	const clothWidth = $derived(cloth.threads.length * threadWidth);
	const clothHeight = $derived(cloth.days.length * DAY_HEIGHT);

	/** Rows where a month begins, labelled in the gutter. */
	const months = $derived.by(() => {
		const short = new Intl.DateTimeFormat(getLocale(), { month: 'short' });
		return cloth.days.flatMap((day, row) => {
			const date = new Date(day);
			if (date.getDate() !== 1) return [];
			return [{ row, label: date.getMonth() ? short.format(date) : String(date.getFullYear()) }];
		});
	});

	// Canvas colors don't follow the theme on their own.
	let theme = $state(document.documentElement.dataset.theme);
	$effect(() => {
		const observer = new MutationObserver(() => (theme = document.documentElement.dataset.theme));
		observer.observe(document.documentElement, { attributeFilter: ['data-theme'] });
		return () => observer.disconnect();
	});

	let canvas: HTMLCanvasElement | undefined = $state();
	$effect(() => {
		void theme;
		if (canvas) paintCloth(canvas, cloth, ends);
	});

	let hover = $state<{ column: number; row: number; x: number; y: number } | null>(null);
	const hovered = $derived(hover ? cloth.threads[hover.column] : undefined);

	function crossingAt(event: MouseEvent) {
		const box = canvas!.getBoundingClientRect();
		const column = Math.floor((event.clientX - box.left) / threadWidth);
		const row = Math.floor((event.clientY - box.top) / DAY_HEIGHT);
		return cloth.threads[column] && row >= 0 && row < cloth.days.length ? { column, row } : null;
	}

	function onPointerMove(event: PointerEvent) {
		const crossing = event.pointerType === 'mouse' ? crossingAt(event) : null;
		hover = crossing && { ...crossing, x: event.clientX, y: event.clientY };
	}

	function dayState(thread: Cloth['threads'][number], row: number): string {
		const states = [];
		if (thread.doneDay === row) states.push(m.cloth_day_done());
		if (thread.pokes[row]) states.push(m.cloth_poke_count({ count: thread.pokes[row] }));
		else if (thread.active[row]) states.push(m.cloth_day_active());
		return states.join(' · ') || m.cloth_day_idle();
	}

	function savePng() {
		const print = document.createElement('canvas');
		paintCloth(print, cloth, ends, PRINT_SCALE);
		print.toBlob((blob) => {
			if (!blob) {
				notify(m.cloth_save_failed());
				return;
			}
			const url = URL.createObjectURL(blob);
			const link = document.createElement('a');
			link.href = url;
			link.download = `loom-cloth-${toDateInput(new Date().toISOString())}.png`;
			link.click();
			// Some browsers read the blob only after the click returns.
			setTimeout(() => URL.revokeObjectURL(url), 60_000);
		});
	}

	const legend = $derived([
		{ swatch: makeSwatch('project', 1), label: m.cloth_legend_project() },
		{ swatch: makeSwatch('study', 1), label: m.cloth_legend_study() },
		...(boardFilters.showIdeas
			? [{ swatch: makeSwatch('idea', 1), label: m.cloth_legend_idea() }]
			: []),
		{ swatch: makeSwatch('project', 2), label: m.cloth_legend_solid() },
		{ swatch: makeSwatch('project', 0), label: m.cloth_legend_active() },
		{ swatch: makeSwatch('project', 1, true), label: m.cloth_legend_done() }
	]);
</script>

<div class="page">
	<div class="toolbar">
		<SegmentedControl
			label={m.cloth_range()}
			value={range}
			onchange={(next) => (range = next)}
			options={[
				{ value: 'season', label: m.cloth_range_season() },
				{ value: 'year', label: m.cloth_range_year() },
				{ value: 'all', label: m.cloth_range_all() }
			]}
		/>
		{#if cloth.threads.length}
			<Button variant="quiet" icon={Download} onclick={savePng}>{m.cloth_save()}</Button>
			<span class="summary"
				>{m.cloth_summary({ pokes: pokeTotal, worked: daysWorked, total: cloth.days.length })}</span
			>
		{/if}
	</div>

	<div class="loom" bind:clientWidth={available}>
		{#if cloth.threads.length}
			<div class="frame" style:--gutter="{GUTTER}px" style:width="{GUTTER + clothWidth}px">
				<!-- The bare warp: what's still unwoven hangs above the newest row. -->
				<div class="warp">
					{#each cloth.threads as thread, column (thread.node.id)}
						<button
							type="button"
							class:lit={hover?.column === column}
							style:width="{threadWidth}px"
							style:--thread={accentColor(thread.node)}
							title={thread.node.title}
							aria-label="{thread.node.title}, {m.cloth_poke_count({ count: pokeCounts[column] })}"
							onclick={() => openNode(thread.node.id)}
						>
							<span>{thread.node.title}</span>
						</button>
					{/each}
				</div>

				<div class="months" style:height="{clothHeight}px" aria-hidden="true">
					{#each months as month (month.row)}
						<!-- A month runs upwards from its first day, so the label sits on that row. -->
						<span style:top="{(month.row + 1) * DAY_HEIGHT}px">{month.label}</span>
					{/each}
				</div>

				<div
					class="cloth"
					role="img"
					aria-label={m.cloth_label({
						threads: cloth.threads.length,
						total: cloth.days.length,
						pokes: pokeTotal
					})}
					style:width="{clothWidth}px"
					style:height="{clothHeight}px"
				>
					{#key range}
						<!-- Pointer shortcut only: the warp buttons above open the same nodes. -->
						<canvas
							bind:this={canvas}
							onpointermove={onPointerMove}
							onpointerleave={() => (hover = null)}
							onclick={(event) => {
								const crossing = crossingAt(event);
								if (crossing) openNode(cloth.threads[crossing.column].node.id);
							}}
						></canvas>
						<div class="fell" aria-hidden="true"><span class="shuttle"></span></div>
					{/key}
					{#if hover && hovered}
						<div
							class="crossing"
							style:left="{hover.column * threadWidth}px"
							style:top="{hover.row * DAY_HEIGHT}px"
							style:width="{threadWidth}px"
							style:height="{DAY_HEIGHT}px"
						></div>
					{/if}
				</div>
			</div>
		{:else}
			<p class="empty">
				{#if !timeline || !graph.loaded}
					{m.loading()}
				{:else}
					{timeline.pokes.length ? m.cloth_empty_filtered() : m.cloth_empty()}
				{/if}
			</p>
		{/if}
	</div>

	{#if cloth.threads.length}
		<!-- Folded on phones; always open (summary hidden) on larger screens. -->
		<details class="legend-wrap" open={!phone.current}>
			<summary>{m.legend_toggle()}</summary>
			<div class="legend">
				{#each legend as entry (entry.label)}
					<span>
						<canvas
							{@attach (element: HTMLCanvasElement) => {
								void theme;
								paintCloth(element, entry.swatch, 8);
							}}
						></canvas>{entry.label}
					</span>
				{/each}
				<span>{m.cloth_legend_note()}</span>
			</div>
		</details>
	{/if}
</div>

{#if hover && hovered}
	<div
		class="tip"
		class:flip={hover.x > window.innerWidth - 260}
		style:left="{hover.x}px"
		style:top="{hover.y}px"
	>
		<strong>{hovered.node.title}</strong>
		{shortDate(new Date(cloth.days[hover.row]).toISOString())} · {dayState(hovered, hover.row)}
	</div>
{/if}

<style>
	.page {
		padding: var(--page-pad);
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.toolbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 10px;
	}

	.summary {
		font: 600 11px/1.3 var(--font-mono);
		color: var(--ink-2);
	}

	.loom {
		overflow-x: auto;
	}

	.frame {
		display: grid;
		grid-template-columns: var(--gutter) auto;
	}

	.warp {
		grid-column: 2;
		display: flex;
		height: 132px;
		border-bottom: var(--border-width) solid var(--frame);
	}

	.warp button {
		flex: none;
		display: flex;
		align-items: center;
		padding: 0 0 8px;
		border: none;
		/* Taut threads, one per three pixels like the cloth below. */
		background: repeating-linear-gradient(
			90deg,
			color-mix(in srgb, var(--thread) 45%, transparent) 0 1px,
			transparent 1px 3px
		);
		overflow: hidden;
	}

	.warp span {
		max-height: 100%;
		margin: auto auto 0;
		padding: 5px 2px;
		background: var(--bg);
		color: var(--ink-3);
		font: 600 11px/1.2 var(--font-display);
		writing-mode: vertical-rl;
		transform: rotate(180deg);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.warp button:hover span,
	.warp .lit span {
		background: var(--ink);
		color: var(--on-ink);
	}

	.months {
		position: relative;
	}

	.months span {
		position: absolute;
		right: 0;
		width: 100%;
		padding: 0 8px 2px 0;
		border-bottom: var(--border-width-hair) solid var(--line);
		font: 600 10.5px/1 var(--font-mono);
		color: var(--ink-2);
		text-align: right;
		transform: translateY(-100%);
	}

	.cloth {
		--weave: 1.5s linear;
		position: relative;
	}

	.cloth canvas {
		display: block;
		width: 100%;
		height: 100%;
		cursor: pointer;
		animation: weave-in var(--weave);
	}

	/* Woven from the oldest visible row up; a long cloth only animates its top screen. */
	@keyframes weave-in {
		from {
			clip-path: inset(min(100%, 100vh) 0 0 0);
		}
		to {
			clip-path: inset(0 0 0 0);
		}
	}

	.fell {
		position: absolute;
		inset: 0 0 auto;
		height: min(100%, 100vh);
		pointer-events: none;
		opacity: 0;
		animation: beat-up var(--weave);
	}

	.shuttle {
		position: absolute;
		top: -4px;
		left: 0;
		width: 44px;
		height: 8px;
		background: var(--accent);
		clip-path: polygon(0 50%, 18% 0, 82% 0, 100% 50%, 82% 100%, 18% 100%);
		animation: throw 0.25s ease-in-out infinite alternate;
	}

	@keyframes beat-up {
		from {
			opacity: 1;
			transform: translateY(100%);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	@keyframes throw {
		to {
			left: calc(100% - 44px);
		}
	}

	.crossing {
		position: absolute;
		outline: 2px solid var(--ink);
		pointer-events: none;
	}

	.empty {
		margin: 0;
		padding: 40px 0;
		font: 500 13.5px/1.5 var(--font-display);
		color: var(--ink-2);
	}

	.legend {
		display: flex;
		flex-wrap: wrap;
		gap: 8px 18px;
		font: 600 11.5px/1.3 var(--font-display);
		color: var(--ink-2);
	}

	.legend span {
		display: inline-flex;
		align-items: center;
		gap: 7px;
	}

	.legend canvas {
		width: 24px;
		height: 18px;
	}

	summary {
		display: none;
	}

	.tip {
		position: fixed;
		z-index: 20;
		max-width: 240px;
		margin: 14px;
		padding: 8px 10px;
		background: var(--ink);
		color: var(--on-ink);
		font: 500 11.5px/1.45 var(--font-display);
		pointer-events: none;
	}

	.tip.flip {
		transform: translateX(calc(-100% - 28px));
	}

	.tip strong {
		display: block;
	}

	@media (max-width: 700px) {
		summary {
			display: block;
			width: fit-content;
			padding: 10px 0;
			font: 700 11px/1 var(--font-mono);
			letter-spacing: 0.1em;
			text-transform: uppercase;
			color: var(--ink-2);
		}
	}
</style>
