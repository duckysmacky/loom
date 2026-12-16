<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { Trash2 } from '@lucide/svelte';
	import './settings.css';
	import Button from '$lib/components/ui/Button.svelte';
	import Modal from '$lib/components/ui/Modal.svelte';
	import { errorMessage } from '$lib/i18n';
	import { deleteAccount } from '$lib/stores/session.svelte';

	let confirming = $state(false);
	let password = $state('');
	let error = $state('');
	let deleting = $state(false);

	function close() {
		confirming = false;
		password = error = '';
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		error = '';
		deleting = true;
		try {
			await deleteAccount(password);
		} catch (caught) {
			error = errorMessage(caught);
		} finally {
			deleting = false;
		}
	}
</script>

<section class="settings-section">
	<h2>{m.account_delete()}</h2>
	<p class="explain">{m.account_delete_help()}</p>
	<div>
		<Button onclick={() => (confirming = true)} icon={Trash2}>{m.account_delete()}</Button>
	</div>
</section>

<Modal open={confirming} onclose={close} label={m.account_delete()} width={440}>
	<form onsubmit={submit}>
		<div class="label">{m.account_delete()}</div>
		<p>{m.account_delete_body()}</p>
		{#if error}<div class="error" role="alert">{error}</div>{/if}
		<label>
			<span class="label">{m.account_current_password()}</span>
			<input
				class="field"
				type="password"
				autocomplete="current-password"
				required
				bind:value={password}
			/>
		</label>
		<div class="actions">
			<Button variant="quiet" onclick={close}>{m.action_cancel()}</Button>
			<Button variant="primary" type="submit" disabled={deleting} icon={Trash2}
				>{m.action_delete_for_good()}</Button
			>
		</div>
	</form>
</Modal>

<style>
	form {
		padding: 20px 22px;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	p {
		margin: 0;
		font: 500 13.5px/1.45 var(--font-display);
		color: var(--ink-2);
	}

	label {
		display: flex;
		flex-direction: column;
		gap: 7px;
	}

	.error {
		background: var(--warn-tint);
		border: var(--border-width-hair) solid var(--warn);
		padding: 9px 11px;
		font: 600 12.5px/1.4 var(--font-display);
	}

	.actions {
		display: flex;
		justify-content: flex-end;
		gap: 8px;
	}
</style>
