<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		open,
		onclose,
		label,
		width = 460,
		children
	}: {
		open: boolean;
		onclose: () => void;
		label: string;
		width?: number;
		children: Snippet;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();

	$effect(() => {
		if (!dialog) return;
		if (open && !dialog.open) dialog.showModal();
		if (!open && dialog.open) dialog.close();
	});
</script>

<!-- Native <dialog>: focus trap, Esc and inert background come for free. -->
<dialog
	bind:this={dialog}
	aria-label={label}
	style:--modal-width="{width}px"
	{onclose}
	onclick={(event) => event.target === dialog && onclose()}
>
	{#if open}{@render children()}{/if}
</dialog>

<style>
	dialog {
		width: min(var(--modal-width), calc(100vw - 32px));
		padding: 0;
		border: var(--border-width) solid var(--frame);
		background: var(--surface);
		color: var(--ink);
		margin-top: 12vh;
	}

	dialog[open] {
		animation: rise-in var(--normal) var(--ease);
	}

	/* Phones: a bottom sheet within thumb reach. */
	@media (max-width: 700px) {
		dialog {
			width: 100%;
			max-width: 100%;
			max-height: 92dvh;
			margin: auto 0 0;
			border-width: var(--border-width) 0 0;
			padding-bottom: env(safe-area-inset-bottom);
			overscroll-behavior: contain;
		}

		dialog[open] {
			animation: sheet-up var(--normal) var(--ease);
		}
	}

	@keyframes sheet-up {
		from {
			transform: translateY(40px);
			opacity: 0;
		}
	}

	dialog::backdrop {
		background: var(--scrim);
		animation: fade-in var(--normal) var(--ease);
	}
</style>
