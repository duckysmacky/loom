<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { Compass, LogOut, Plus, Search, Settings, Zap } from '@lucide/svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import Icon from '$lib/components/ui/Icon.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import { logout, session } from '$lib/stores/session.svelte';
	import { overlays } from '$lib/stores/ui.svelte';
	import { fly } from 'svelte/transition';
	import { ms } from '$lib/motion';

	let { title }: { title: string } = $props();

	let menuOpen = $state(false);
	const initial = $derived(session.user?.email.charAt(0).toUpperCase() ?? '?');
</script>

<header class="topbar">
	<h1 class="title">{title}</h1>

	<button type="button" class="search" onclick={() => (overlays.paletteOpen = true)}>
		{#if prefs.iconStyle === 'icons'}<Icon icon={Search} />{:else}<span class="lens"></span>{/if}
		<span class="placeholder">{m.topbar_search()}</span>
		<span class="key">Ctrl K</span>
	</button>

	<div class="actions">
		<Button variant="quiet" icon={Plus} onclick={() => (overlays.newOpen = true)}
			>{m.topbar_new()}</Button
		>
		<!-- On phones quick capture lives in the bottom tab bar. -->
		<span class="capture">
			<Button variant="accent" onclick={() => (overlays.captureOpen = true)}>
				<Icon icon={Zap} glyph="+" /><span class="capture-label">{m.quick_capture()}</span>
			</Button>
		</span>
		<div class="account">
			<button
				type="button"
				class="avatar"
				aria-label={m.topbar_account_menu()}
				aria-expanded={menuOpen}
				onclick={() => (menuOpen = !menuOpen)}>{initial}</button
			>
			{#if menuOpen}
				<div class="menu" transition:fly={{ y: -6, duration: ms(140) }}>
					<div class="email">{session.user?.email}</div>
					<a href="/settings" onclick={() => (menuOpen = false)}
						><Icon icon={Settings} />{m.nav_settings()}</a
					>
					<button
						type="button"
						onclick={() => {
							menuOpen = false;
							overlays.tourOpen = true;
						}}><Icon icon={Compass} />{m.tour_take()}</button
					>
					<button type="button" onclick={logout}><Icon icon={LogOut} />{m.sign_out()}</button>
				</div>
			{/if}
		</div>
	</div>
</header>

<svelte:window
	onclick={(event) => {
		if (menuOpen && !(event.target as Element).closest('.account')) menuOpen = false;
	}}
/>

<style>
	.topbar {
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 13px 22px;
		background: var(--surface);
		border-bottom: var(--border-width-hair) solid var(--line);
		position: sticky;
		top: 0;
		z-index: 20;
	}

	.title {
		margin: 0;
		font: 700 16px/1 var(--font-display);
	}

	.search {
		color: var(--ink-2);
		flex: 1;
		max-width: 320px;
		margin-left: 8px;
		display: flex;
		align-items: center;
		gap: 8px;
		background: var(--surface-2);
		border: var(--border-width-hair) solid var(--line);
		padding: 8px 11px;
		text-align: left;
	}

	.lens {
		width: 11px;
		height: 11px;
		border: 1.5px solid var(--ink-2);
		border-radius: 50%;
		flex: none;
	}

	.placeholder {
		font: 500 13px/1 var(--font-display);
		color: var(--ink-2);
	}

	.key {
		margin-left: auto;
		font: 600 10.5px/1 var(--font-mono);
		color: var(--ink-2);
		background: var(--chip);
		padding: 4px 6px;
	}

	.actions {
		margin-left: auto;
		display: flex;
		align-items: center;
		gap: 12px;
	}

	.account {
		position: relative;
	}

	.avatar {
		width: 30px;
		height: 30px;
		border-radius: 50%;
		border: none;
		background: var(--chip);
		font: 700 12px/1 var(--font-mono);
		color: var(--ink-3);
	}

	.menu {
		position: absolute;
		right: 0;
		top: calc(100% + 8px);
		min-width: 200px;
		background: var(--surface);
		border: var(--border-width) solid var(--frame);
		display: flex;
		flex-direction: column;
	}

	.menu > * {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 10px 14px;
		font: 600 12.5px/1.2 var(--font-display);
		text-align: left;
		color: var(--ink);
		background: none;
		border: none;
	}

	.menu > a:hover,
	.menu > button:hover {
		background: var(--surface-2);
	}

	.capture {
		display: contents;
	}

	@media (max-width: 700px) {
		.topbar {
			padding: 8px 12px;
			gap: 10px;
		}

		.title {
			flex: 1;
			min-width: 0;
			overflow: hidden;
			text-overflow: ellipsis;
			white-space: nowrap;
		}

		.capture {
			display: none;
		}

		.avatar {
			width: 36px;
			height: 36px;
		}

		.search {
			margin-left: 0;
			min-width: 0;
		}

		.placeholder,
		.key {
			display: none;
		}

		.search {
			flex: 0 0 auto;
			order: 1;
			width: 40px;
			height: 40px;
			justify-content: center;
			padding: 0;
		}

		.actions {
			margin-left: 0;
			order: 2;
			gap: 8px;
		}
	}

	.email {
		font: 500 10.5px/1.3 var(--font-mono);
		color: var(--ink-2);
		border-bottom: var(--border-width-hair) solid var(--line);
		word-break: break-all;
	}
</style>
