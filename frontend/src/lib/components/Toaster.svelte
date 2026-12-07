<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { flip } from 'svelte/animate';
	import { fade, fly } from 'svelte/transition';
	import { ms } from '$lib/motion';
	import { dismiss, toasts } from '$lib/stores/toasts.svelte';
</script>

<div class="toaster" aria-live="polite">
	{#each toasts as toast (toast.id)}
		<div
			class="toast {toast.tone}"
			role={toast.tone === 'error' ? 'alert' : 'status'}
			in:fly={{ x: 24, duration: ms(200) }}
			out:fade={{ duration: ms(150) }}
			animate:flip={{ duration: ms(200) }}
		>
			<span>{toast.message}</span>
			{#if toast.action}
				<button
					type="button"
					class="action"
					onclick={() => {
						toast.action!.run();
						dismiss(toast.id);
					}}>{toast.action.label}</button
				>
			{/if}
			<button type="button" aria-label={m.action_dismiss()} onclick={() => dismiss(toast.id)}
				>✕</button
			>
		</div>
	{/each}
</div>

<style>
	.toaster {
		position: fixed;
		right: 16px;
		bottom: 16px;
		z-index: 100;
		display: flex;
		flex-direction: column;
		gap: 8px;
		max-width: min(380px, calc(100vw - 32px));
	}

	.toast {
		display: flex;
		align-items: flex-start;
		gap: 12px;
		padding: 11px 13px;
		background: var(--ink);
		color: var(--on-ink);
		border: var(--border-width) solid var(--frame);
		font: 600 12.5px/1.4 var(--font-display);
	}

	.error {
		background: var(--warn-tint);
		color: var(--ink);
		border-color: var(--warn);
	}

	.action {
		font: 700 10.5px/1.4 var(--font-mono);
		letter-spacing: 0.1em;
		text-transform: uppercase;
		text-decoration: underline;
	}

	button:first-of-type {
		margin-left: auto;
	}

	button {
		border: none;
		background: none;
		color: inherit;
		font-size: 11px;
		padding: 0;
	}

	@media (max-width: 700px) {
		.toaster {
			left: 12px;
			right: 12px;
			bottom: calc(68px + env(safe-area-inset-bottom));
			max-width: none;
		}

		.toast {
			align-items: center;
		}

		button {
			min-width: 36px;
			min-height: 36px;
		}
	}
</style>
