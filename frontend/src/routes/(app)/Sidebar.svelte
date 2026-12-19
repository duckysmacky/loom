<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { page } from '$app/state';
	import {
		CalendarRange,
		ChartGantt,
		LayoutDashboard,
		List,
		Network,
		Rows3,
		Settings,
		Spline,
		Spool,
		Zap
	} from '@lucide/svelte';
	import Icon from '$lib/components/ui/Icon.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import { overlays } from '$lib/stores/ui.svelte';

	const destinations = [
		{ href: '/dashboard', label: m.nav_dashboard(), icon: LayoutDashboard },
		{
			href: '/board',
			label: m.nav_board(),
			icon: Network,
			children: [
				{ href: '/board/organized', label: m.nav_organized(), icon: Rows3 },
				{ href: '/board/canvas', label: m.nav_canvas(), icon: Spline },
				{ href: '/board/timeline', label: m.nav_timeline(), icon: ChartGantt },
				{ href: '/board/cloth', label: m.nav_cloth(), icon: Spool }
			]
		},
		{ href: '/planner', label: m.nav_planner(), icon: CalendarRange },
		{ href: '/nodes', label: m.nav_nodes(), icon: List },
		{ href: '/settings', label: m.nav_settings(), icon: Settings }
	];

	const isActive = (href: string) => page.url.pathname.startsWith(href);
</script>

<nav class="sidebar" aria-label={m.nav_main()}>
	<a class="brand" href="/dashboard">
		{#if prefs.iconStyle === 'icons'}
			<!-- The favicon's mark without its tile: two nodes feeding a third. -->
			<svg class="logo" viewBox="6 7 20 18" width="18" height="16" aria-hidden="true">
				<path
					d="M9.5 10.5h4l6 5.5M9.5 21.5h4l6-5.5"
					fill="none"
					stroke="var(--side-ink)"
					stroke-width="2"
					stroke-linecap="square"
				/>
				<rect x="6" y="7" width="7" height="7" fill="var(--accent)" />
				<rect x="6" y="18" width="7" height="7" fill="var(--accent)" />
				<rect x="19" y="12.5" width="7" height="7" fill="var(--side-hi)" />
			</svg>
		{:else}
			<span class="mark"></span>
		{/if}
		<span class="wordmark">LOOM</span>
	</a>

	<ul class="items">
		{#each destinations as destination (destination.href)}
			<li class:desktop-only={destination.href === '/settings'}>
				<!-- NavItem: icon (accent when active), or in glyph style a square
				marker filled with accent when active. -->
				<a
					class="item"
					class:active={isActive(destination.href)}
					href={destination.href}
					aria-current={isActive(destination.href) ? 'page' : undefined}
				>
					{#if prefs.iconStyle === 'icons'}<Icon icon={destination.icon} size={16} />{:else}<span
							class="marker"
						></span>{/if}{destination.label}
				</a>
				{#if destination.children && isActive(destination.href)}
					<ul>
						{#each destination.children as child (child.href)}
							<li>
								<a
									class="sub"
									class:active={isActive(child.href)}
									href={child.href}
									aria-current={isActive(child.href) ? 'page' : undefined}
									><Icon icon={child.icon} />{child.label}</a
								>
							</li>
						{/each}
					</ul>
				{/if}
			</li>
			{#if destination.href === '/board'}
				<!-- Phone bottom bar only: quick capture sits in the middle, under the thumb. -->
				<li class="capture-slot">
					<button
						type="button"
						class="capture"
						aria-label={m.quick_capture()}
						onclick={() => (overlays.captureOpen = true)}
					>
						<Icon icon={Zap} glyph="+" size={20} />
					</button>
				</li>
			{/if}
		{/each}
	</ul>

	<div class="hints">
		<span class="key">Ctrl K</span>
		{m.nav_hint_jump()}<br />
		<span class="key">N</span>
		{m.nav_hint_capture()}
	</div>
</nav>

<style>
	.sidebar {
		width: 210px;
		flex: none;
		background: var(--side);
		color: var(--side-ink);
		display: flex;
		flex-direction: column;
		padding: 18px 0;
		border-right: var(--border-width-hair) solid var(--side-line);
		position: sticky;
		top: 0;
		height: 100vh;
	}

	.brand {
		padding: 0 18px 20px;
		display: flex;
		align-items: center;
		gap: 9px;
	}

	.mark {
		width: 15px;
		height: 15px;
		background: var(--accent);
	}

	.wordmark {
		font: 700 17px/1 var(--font-mono);
		letter-spacing: 0.06em;
		color: var(--side-hi);
	}

	ul {
		list-style: none;
		margin: 0;
		padding: 0;
	}

	.items {
		display: flex;
		flex-direction: column;
		gap: 2px;
		padding: 0 10px;
	}

	.item {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 9px 12px;
		color: var(--side-ink);
		font: 500 13.5px/1.2 var(--font-display);
	}

	.item.active {
		background: var(--side-active);
		color: var(--side-hi);
		font-weight: 700;
	}

	.marker {
		width: 8px;
		height: 8px;
		border: 1.5px solid var(--side-ink);
	}

	.item.active :global(.lucide) {
		color: var(--accent);
	}

	.active .marker {
		background: var(--accent);
		border-color: var(--accent);
	}

	.sub {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 7px 12px 7px 30px;
		color: var(--side-ink);
		font: 500 12.5px/1.2 var(--font-display);
	}

	.sub.active {
		color: var(--side-hi);
		font-weight: 700;
	}

	.capture-slot {
		display: none;
	}

	.hints {
		margin: auto 18px 0;
		border: var(--border-width-hair) dashed var(--side-line);
		padding: 10px 12px;
		font: 500 11.5px/1.6 var(--font-display);
	}

	.key {
		font: 700 11px/1 var(--font-mono);
		color: var(--side-hi);
	}

	@media (max-width: 900px) {
		.sidebar {
			width: auto;
			height: auto;
			position: static;
			flex-direction: row;
			align-items: center;
			padding: 10px 12px;
			border-right: none;
			border-bottom: var(--border-width-hair) solid var(--side-line);
			overflow-x: auto;
		}

		.brand {
			padding: 0 14px 0 4px;
		}

		.items {
			flex-direction: row;
			padding: 0;
		}

		.item {
			padding: 8px 10px;
			white-space: nowrap;
		}

		/* Board views are one click away in the board's own switcher. */
		.items ul,
		.hints {
			display: none;
		}
	}

	/* Phones: a bottom tab bar within thumb reach, quick capture in the middle. */
	@media (max-width: 700px) {
		.sidebar {
			position: fixed;
			inset: auto 0 0;
			z-index: 30;
			overflow: visible;
			padding: 0 0 env(safe-area-inset-bottom);
			border-bottom: none;
			border-top: var(--border-width-hair) solid var(--side-line);
		}

		/* The keyboard resizes the page: give its room back while typing. */
		:global(body:has(:is(input:not([type='checkbox'], [type='radio']), textarea):focus)) .sidebar {
			display: none;
		}

		.brand,
		.items > li.desktop-only {
			display: none;
		}

		.items {
			flex: 1;
			gap: 0;
		}

		.items > li {
			flex: 1;
			display: flex;
			justify-content: center;
		}

		.item {
			flex: 1;
			flex-direction: column;
			justify-content: center;
			gap: 4px;
			min-height: 56px;
			padding: 6px 2px;
			font-size: 11px;
		}

		.item :global(.lucide) {
			width: 20px;
			height: 20px;
		}

		.item.active {
			background: none;
			box-shadow: inset 0 2px 0 var(--accent);
		}

		.capture-slot {
			display: flex;
			align-items: center;
		}

		.capture {
			width: 48px;
			height: 48px;
			display: grid;
			place-items: center;
			border: none;
			background: var(--accent);
			color: var(--on-accent);
			font: 700 22px/1 var(--font-mono);
		}
	}
</style>
