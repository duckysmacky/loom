<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { untrack } from 'svelte';
	import { fly } from 'svelte/transition';
	import { X } from '@lucide/svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import Icon from '$lib/components/ui/Icon.svelte';
	import KindMark from '$lib/components/KindMark.svelte';
	import { kindLabel } from '$lib/i18n';
	import { ms } from '$lib/motion';
	import { prefs, savePrefs } from '$lib/stores/prefs.svelte';
	import { overlays, phone } from '$lib/stores/ui.svelte';
	import type { NodeKind } from '$lib/types/NodeKind';

	type Item = { kind?: NodeKind; label: string; text: string };
	type Step = { route: string; title: string; body: string; items?: Item[] };

	const kinds: NodeKind[] = ['idea', 'project', 'study', 'path'];
	const kindText: Record<NodeKind, () => string> = {
		idea: m.tour_kind_idea,
		project: m.tour_kind_project,
		study: m.tour_kind_study,
		path: m.tour_kind_path
	};

	const steps: Step[] = $derived([
		{ route: '/dashboard', title: m.tour_welcome_title(), body: m.tour_welcome_body() },
		{
			route: '/nodes',
			title: m.tour_kinds_title(),
			body: m.tour_kinds_body(),
			items: kinds.map((kind) => ({ kind, label: kindLabel(kind), text: kindText[kind]() }))
		},
		{
			route: '/dashboard',
			title: m.tour_capture_title(),
			body: phone.current ? m.tour_capture_body_phone() : m.tour_capture_body()
		},
		{ route: '/dashboard', title: m.tour_status_title(), body: m.tour_status_body() },
		{ route: '/dashboard', title: m.tour_poke_title(), body: m.tour_poke_body() },
		{
			route: '/board/canvas',
			title: m.tour_edges_title(),
			body: m.tour_edges_body(),
			items: [
				{ label: m.edge_label_requires(), text: m.tour_edge_requires() },
				{ label: m.edge_label_part_of(), text: m.tour_edge_part_of() },
				{ label: m.edge_precedes(), text: m.tour_edge_precedes() },
				{ label: m.edge_label_related(), text: m.tour_edge_related() }
			]
		},
		{ route: '/board/organized', title: m.tour_board_title(), body: m.tour_board_body() },
		{ route: '/planner', title: m.tour_planner_title(), body: m.tour_planner_body() }
	]);

	let index = $state(0);

	const step = $derived(steps[index]);
	const last = $derived(index === steps.length - 1);

	function show(next: number) {
		index = next;
		const route = steps[next].route;
		if (!page.url.pathname.startsWith(route)) goto(route);
	}

	// Every opening starts from the first step.
	$effect(() => {
		if (overlays.tourOpen) untrack(() => show(0));
	});

	function close() {
		overlays.tourOpen = false;
		if (!prefs.onboardingDone) {
			prefs.onboardingDone = true;
			savePrefs();
		}
	}

	function createFirst() {
		close();
		overlays.newOpen = true;
	}

	function onkeydown(event: KeyboardEvent) {
		if (!overlays.tourOpen || document.querySelector('dialog[open]')) return;
		const target = event.target as HTMLElement;
		if (target.isContentEditable || target.matches('input, textarea, select')) return;

		if (event.key === 'Escape') close();
		else if (event.key === 'ArrowRight' && !last) show(index + 1);
		else if (event.key === 'ArrowLeft' && index > 0) show(index - 1);
	}
</script>

<svelte:window {onkeydown} />

{#if overlays.tourOpen}
	<div
		class="tour"
		role="dialog"
		aria-modal="false"
		aria-labelledby="tour-title"
		tabindex="-1"
		{@attach (card) => card.focus()}
		transition:fly={{ y: 16, duration: ms(180) }}
	>
		<header>
			<span class="counter">{m.tour_step({ current: index + 1, total: steps.length })}</span>
			<button type="button" class="skip" onclick={close}>
				{m.tour_skip()}<Icon icon={X} glyph="×" size={13} />
			</button>
		</header>

		<div class="progress" aria-hidden="true">
			{#each { length: steps.length }, position (position)}
				<span class:done={position <= index}></span>
			{/each}
		</div>

		{#key index}
			<div class="body" in:fly={{ x: 12, duration: ms(160) }}>
				<h2 id="tour-title">{step.title}</h2>
				<p>{step.body}</p>
				{#if step.items}
					<ul>
						{#each step.items as item (item.label)}
							<li>
								<span class="label">
									{#if item.kind}<span class="mark kind-{item.kind}"
											><KindMark kind={item.kind} /></span
										>{/if}{item.label}
								</span>
								<span class="text">{item.text}</span>
							</li>
						{/each}
					</ul>
				{/if}
			</div>
		{/key}

		<footer>
			{#if index > 0}
				<Button variant="quiet" onclick={() => show(index - 1)}>{m.tour_back()}</Button>
			{/if}
			{#if last}
				<Button variant="secondary" onclick={close}>{m.tour_finish()}</Button>
				<Button variant="primary" onclick={createFirst}>{m.tour_create_first()}</Button>
			{:else}
				<Button variant="primary" onclick={() => show(index + 1)}>{m.tour_next()}</Button>
			{/if}
		</footer>
	</div>
{/if}

<style>
	.tour {
		position: fixed;
		right: 24px;
		bottom: 24px;
		z-index: 35;
		width: min(380px, calc(100vw - 48px));
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 16px 18px;
		background: var(--surface);
		color: var(--ink);
		border: var(--border-width) solid var(--frame);
		outline: none;
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}

	.counter {
		font: 700 11px/1 var(--font-mono);
		letter-spacing: 0.1em;
		color: var(--ink-2);
	}

	.skip {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 6px 0 6px 8px;
		border: none;
		background: none;
		font: 600 12px/1 var(--font-display);
		color: var(--ink-2);
	}

	.skip:hover {
		color: var(--ink);
	}

	.progress {
		display: flex;
		gap: 4px;
	}

	.progress span {
		flex: 1;
		height: 3px;
		background: var(--chip);
		transition: background var(--normal) var(--ease);
	}

	.progress span.done {
		background: var(--accent);
	}

	h2 {
		margin: 0 0 6px;
		font: 700 17px/1.25 var(--font-display);
	}

	p {
		margin: 0;
		font: 400 13.5px/1.5 var(--font-display);
		color: var(--ink-3);
	}

	ul {
		margin: 10px 0 0;
		padding: 0;
		list-style: none;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	li {
		display: grid;
		grid-template-columns: 104px 1fr;
		gap: 10px;
		align-items: baseline;
		font: 400 13px/1.4 var(--font-display);
		color: var(--ink-3);
	}

	.label {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font: 700 11px/1.2 var(--font-mono);
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--ink);
	}

	.mark {
		display: inline-flex;
	}

	.kind-idea {
		color: var(--node-idea);
	}

	.kind-project {
		color: var(--node-blue);
	}

	.kind-study {
		color: var(--node-course);
	}

	.kind-path {
		color: var(--node-path);
	}

	footer {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
		align-items: center;
	}

	footer > :global(.button) {
		flex: 1 0 auto;
	}

	/* Phones: a sheet resting on the bottom tab bar. */
	@media (max-width: 700px) {
		.tour {
			left: 0;
			right: 0;
			bottom: calc(57px + env(safe-area-inset-bottom));
			width: auto;
			max-height: calc(70dvh - 57px);
			overflow-y: auto;
			border-width: var(--border-width) 0;
			padding: 14px 16px;
		}

		li {
			grid-template-columns: 96px 1fr;
		}
	}
</style>
