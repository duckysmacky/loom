<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import CommandPalette from '$lib/components/CommandPalette.svelte';
	import NodeDetail from '$lib/components/detail/NodeDetail.svelte';
	import NewNodeDialog from '$lib/components/NewNodeDialog.svelte';
	import Onboarding from '$lib/components/Onboarding.svelte';
	import QuickCapture from '$lib/components/QuickCapture.svelte';
	import Toaster from '$lib/components/Toaster.svelte';
	import { overlays } from '$lib/stores/ui.svelte';
	import { fade } from 'svelte/transition';
	import { ms } from '$lib/motion';
	import { graph } from '$lib/stores/graph.svelte';
	import { loadSettings, prefs, syncState } from '$lib/stores/prefs.svelte';
	import { session } from '$lib/stores/session.svelte';
	import Sidebar from './Sidebar.svelte';
	import TopBar from './TopBar.svelte';

	let { children } = $props();

	$effect(() => {
		if (!session.user) goto('/login', { replaceState: true });
		else if (!graph.loaded) graph.load();
	});

	// Account settings load once signed in, and again when the tab regains
	// focus so a change made on another device shows up. The tour waits for
	// the account's answer so a fresh browser doesn't show it to a returning user.
	let tourChecked = false;
	$effect(() => {
		if (!session.user) return void (tourChecked = false);
		loadSettings().then(() => {
			if (!tourChecked && !prefs.onboardingDone) overlays.tourOpen = true;
			tourChecked = true;
		});
	});

	// Saving settings re-sweeps staleness server-side (it can pause nodes or
	// clear stale marks), so the graph reloads after each save.
	$effect(() => {
		if (syncState.saves) graph.load();
	});

	function onvisibilitychange() {
		if (session.user && document.visibilityState === 'visible') loadSettings();
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.ctrlKey && event.key.toLowerCase() === 'k') {
			event.preventDefault();
			overlays.paletteOpen = !overlays.paletteOpen;
			return;
		}
		// Plain "N" opens quick capture, Shift+N the full New form - Ctrl+N
		// is reserved by browsers.
		const target = event.target as HTMLElement;
		const typing = target.isContentEditable || target.matches('input, textarea, select');
		const modified = event.metaKey || event.ctrlKey || event.altKey;
		if (
			event.key.toLowerCase() === 'n' &&
			!typing &&
			!modified &&
			!document.querySelector('dialog[open]')
		) {
			event.preventDefault();
			overlays[event.shiftKey ? 'newOpen' : 'captureOpen'] = true;
		}
	}

	const pageTitles: [string, string][] = [
		['/dashboard', m.nav_dashboard()],
		['/board', m.nav_board()],
		['/planner', m.nav_planner()],
		['/nodes', m.nav_nodes()],
		['/settings', m.nav_settings()]
	];
	const section = $derived(page.url.pathname.split('/')[1]);
	const title = $derived(
		pageTitles.find(([prefix]) => page.url.pathname.startsWith(prefix))?.[1] ?? 'Loom'
	);
</script>

<svelte:head><title>{title} · Loom</title></svelte:head>
<svelte:window {onkeydown} />
<svelte:document {onvisibilitychange} />

{#if session.user}
	<div class="shell drafting-grid">
		<Sidebar />
		<div class="main">
			<TopBar {title} />
			<main class="content">
				<!-- A quick fade between pages; board views share one key so
				     switching Organized/Canvas/Timeline doesn't flash the toolbar. -->
				{#key section}
					<div class="page-fade" in:fade={{ duration: ms(160) }}>{@render children()}</div>
				{/key}
			</main>
		</div>
	</div>
	<NodeDetail />
	<QuickCapture />
	<NewNodeDialog />
	<CommandPalette />
	<Onboarding />
	<Toaster />
{/if}

<style>
	.shell {
		display: flex;
		min-height: 100%;
	}

	.main {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}

	.content {
		flex: 1;
		min-height: 0;
		display: flex;
		flex-direction: column;
	}

	.page-fade {
		flex: 1;
		min-height: 0;
		display: flex;
		flex-direction: column;
	}

	/* Narrow screens: the sidebar folds into a strip above the top bar. */
	@media (max-width: 900px) {
		.shell {
			flex-direction: column;
		}
	}

	/* Phones: room for the fixed bottom tab bar. */
	@media (max-width: 700px) {
		.main {
			padding-bottom: calc(57px + env(safe-area-inset-bottom));
		}
	}
</style>
