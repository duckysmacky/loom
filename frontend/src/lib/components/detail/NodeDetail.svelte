<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import {
		Archive,
		ArchiveRestore,
		ArrowUpRight,
		Check,
		Pointer,
		Spline,
		Trash2,
		X
	} from '@lucide/svelte';
	import KindMark from '$lib/components/KindMark.svelte';
	import { goto } from '$app/navigation';
	import { cubicOut } from 'svelte/easing';
	import { fade, fly } from 'svelte/transition';
	import { ms } from '$lib/motion';
	import { page } from '$app/state';
	import AccentPicker from '$lib/components/ui/AccentPicker.svelte';
	import Badge from '$lib/components/ui/Badge.svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import PokeAt from '$lib/components/PokeAt.svelte';
	import PokeHistory from '$lib/components/PokeHistory.svelte';
	import DateInput from '$lib/components/ui/DateInput.svelte';
	import SegmentedControl from '$lib/components/ui/SegmentedControl.svelte';
	import PromoteDialog from '$lib/components/PromoteDialog.svelte';
	import Modal from '$lib/components/ui/Modal.svelte';
	import { nodesApi } from '$lib/api/endpoints';
	import {
		canPoke,
		accentColor,
		fromDateInput,
		incrementedProgress,
		kindChangeLosses,
		relativeDays,
		shortDate,
		toDateInput
	} from '$lib/graph/display';
	import { kindLabel, statusLabel } from '$lib/i18n';
	import { closeNode } from '$lib/navigation';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs } from '$lib/stores/prefs.svelte';
	import { notify, notifyError } from '$lib/stores/toasts.svelte';
	import type { NodeResponse } from '$lib/types/NodeResponse';
	import type { UpdateNodeRequest } from '$lib/types/UpdateNodeRequest';
	import DetailActivePeriods from './DetailActivePeriods.svelte';
	import DetailChecklist from './DetailChecklist.svelte';
	import DetailTasks from './DetailTasks.svelte';
	import DetailConnections from './DetailConnections.svelte';
	import DetailContains from './DetailContains.svelte';
	import DetailNotes from './DetailNotes.svelte';
	import DetailTopics from './DetailTopics.svelte';

	/** Node detail slide-over, deep-linked via `?node=<id>` on any page. */
	const nodeId = $derived(page.url.searchParams.get('node'));
	const node = $derived(nodeId ? graph.nodeById.get(nodeId) : undefined);

	let pokeCount = $state<number | null>(null);
	let confirmingDelete = $state(false);
	let promoting = $state<NodeResponse | null>(null);
	let titleDraft = $state('');
	let progressCurrent = $state<number | null>(null);
	let progressTotal = $state<number | null>(null);
	let progressUnit = $state('');

	// Reset local drafts whenever a different node (or a fresh copy of it
	// after a mutation) is shown.
	$effect(() => {
		if (!node) return;
		titleDraft = node.title;
		progressCurrent = node.progress_current;
		progressTotal = node.progress_total;
		progressUnit = node.progress_unit ?? '';
	});

	$effect(() => {
		confirmingDelete = false;
		if (!nodeId) return;
		void graph.version;
		nodesApi
			.pokes(nodeId)
			.then((pokes) => (pokeCount = pokes.length))
			.catch(() => (pokeCount = null));
	});

	const update = (current: NodeResponse, patch: UpdateNodeRequest) =>
		graph.mutate(() => nodesApi.update(current.id, patch));

	function saveTitle(current: NodeResponse) {
		const title = titleDraft.trim();
		if (!title) titleDraft = current.title;
		else if (title !== current.title) update(current, { title });
	}

	function saveProgress(current: NodeResponse) {
		if (progressCurrent === null || progressTotal === null) return;
		update(current, {
			progress_current: progressCurrent,
			progress_total: progressTotal,
			progress_unit: progressUnit.trim() || null
		});
	}

	async function poke(current: NodeResponse) {
		if (await graph.poke(current)) notify(m.poked({ title: current.title }));
	}

	async function remove(current: NodeResponse) {
		try {
			await nodesApi.remove(current.id);
			closeNode();
			await graph.load();
			notify(m.deleted({ title: current.title }));
		} catch (error) {
			notifyError(error);
		}
	}

	// Kinds are strict: only studies track progress, only projects have a checklist.
	const showProgress = $derived(node?.kind === 'study');

	// A kind change that would drop data waits for confirmation first.
	let pendingKind = $state<NodeResponse['kind'] | null>(null);
	const pendingLosses = $derived(node && pendingKind ? kindChangeLosses(node, pendingKind) : []);

	function requestKindChange(current: NodeResponse, kind: NodeResponse['kind']) {
		if (kindChangeLosses(current, kind).length) pendingKind = kind;
		else update(current, { kind });
	}

	function confirmKindChange(current: NodeResponse) {
		if (pendingKind) update(current, { kind: pendingKind });
		pendingKind = null;
	}
</script>

<svelte:window
	onkeydown={(event) => {
		// Esc closes the panel unless a dialog or text field is handling it.
		if (event.key !== 'Escape' || !nodeId || document.querySelector('dialog[open]')) return;
		const target = event.target as HTMLElement;
		if (target.matches('input, textarea, select')) return;
		closeNode();
	}}
/>

{#if nodeId}
	<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
	<div class="scrim" onclick={closeNode} transition:fade={{ duration: ms(160) }}></div>
	<div
		class="detail"
		role="dialog"
		aria-modal="true"
		aria-label={m.detail_label()}
		in:fly={{ y: 14, duration: ms(220), easing: cubicOut }}
		out:fade={{ duration: ms(120) }}
	>
		{#if !node}
			<div class="missing">
				<p>{graph.loaded ? m.detail_missing() : m.loading()}</p>
				<Button variant="quiet" onclick={closeNode} icon={X}>{m.action_close()}</Button>
			</div>
		{:else}
			{@const blocked = node.blocked && node.status !== 'done'}
			<div class="stripe" style:background={blocked ? 'var(--warn)' : accentColor(node)}></div>

			<header>
				<div class="meta-row">
					<span class="label"><KindMark kind={node.kind} /> {kindLabel(node.kind)}</span>
					<Badge
						status={node.status}
						kind={node.kind}
						blocked={node.blocked}
						archived={node.archived}
						staleSince={node.stale_since}
					/>
					{#if blocked}<span class="computed">{m.detail_blocked_computed()}</span>{/if}
					<button type="button" class="close" aria-label={m.action_close()} onclick={closeNode}
						>✕</button
					>
				</div>
				<input
					class="title"
					aria-label={m.field_title()}
					bind:value={titleDraft}
					onblur={() => saveTitle(node)}
					onkeydown={(event) => event.key === 'Enter' && event.currentTarget.blur()}
				/>
			</header>

			<div class="columns">
				<div class="main">
					{#if showProgress}
						<section>
							<div class="label">{m.detail_progress()}</div>
							<form
								class="progress"
								onsubmit={(event) => {
									event.preventDefault();
									saveProgress(node);
								}}
							>
								<input
									class="field"
									type="number"
									min="0"
									aria-label={m.detail_done_so_far()}
									bind:value={progressCurrent}
								/>
								<span class="of">/</span>
								<input
									class="field"
									type="number"
									min="1"
									aria-label={m.progress_total()}
									bind:value={progressTotal}
								/>
								<input
									class="field unit"
									maxlength="40"
									placeholder={m.detail_unit_placeholder()}
									aria-label={m.detail_unit_label()}
									bind:value={progressUnit}
								/>
								<Button type="submit" variant="poke" icon={Check}>{m.action_save()}</Button>
								{#if node.progress_total !== null}
									<Button
										variant="poke"
										disabled={incrementedProgress(node) === null}
										onclick={() => update(node, { progress_current: incrementedProgress(node) })}
										>+1</Button
									>
									<Button
										variant="quiet"
										onclick={() =>
											update(node, {
												progress_current: null,
												progress_total: null,
												progress_unit: null
											})}>{m.action_clear()}</Button
									>
								{/if}
							</form>
						</section>
					{/if}

					<DetailNotes {node} />
					<!-- Ideas have no periods; a path's come from the nodes inside it. -->
					{#if node.kind !== 'idea' && node.kind !== 'path'}
						<DetailActivePeriods {node} />
					{/if}
					{#if node.kind === 'path'}
						<DetailContains {node} />
					{/if}
					{#if node.kind === 'project'}
						<DetailChecklist {node} />
					{/if}
					{#if node.kind === 'project' || node.kind === 'study'}
						<DetailTasks {node} />
					{/if}
					<DetailConnections {node} />
				</div>

				<aside class="side">
					<!-- Ideas have no status or focus until promoted. A path's status is
					     derived, set by hand or hidden, per the path status setting. -->
					{#if node.kind === 'path' && prefs.pathStatusMode === 'auto'}
						<div class="control">
							<span class="label">{m.field_status()}</span>
							<span class="computed"
								>{m.detail_status_derived({
									status: node.status ? statusLabel(node.status) : ''
								})}</span
							>
						</div>
					{:else if node.status && !(node.kind === 'path' && prefs.pathStatusMode === 'off')}
						<label class="control">
							<span class="label">{m.field_status()}</span>
							<select
								class="field"
								value={node.status}
								onchange={(event) =>
									update(node, { status: event.currentTarget.value as NodeResponse['status'] })}
							>
								{#each ['idea', 'queued', 'active', 'paused', 'done'] as const as status (status)}
									<option value={status}>{statusLabel(status)}</option>
								{/each}
							</select>
						</label>
					{/if}
					<label class="control">
						<span class="label">{m.field_kind()}</span>
						<!-- The key re-renders the select, so a cancelled change snaps back. -->
						{#key pendingKind}
							<select
								class="field"
								value={pendingKind ?? node.kind}
								onchange={(event) =>
									requestKindChange(node, event.currentTarget.value as NodeResponse['kind'])}
							>
								{#each ['idea', 'project', 'study', 'path'] as const as kind (kind)}
									<option value={kind}>{kindLabel(kind)}</option>
								{/each}
							</select>
						{/key}
					</label>
					{#if node.focus}
						<div class="control">
							<span class="label">{m.field_focus_tier()}</span>
							<SegmentedControl
								label={m.field_focus_tier()}
								value={node.focus}
								onchange={(focus) => update(node, { focus })}
								options={[
									{ value: 'primary', label: m.focus_primary() },
									{ value: 'secondary', label: m.focus_secondary() },
									{ value: 'background', label: m.focus_background() }
								]}
							/>
						</div>
					{/if}
					<div class="control">
						<span class="label">{m.field_accent()}</span>
						<AccentPicker value={node.color} onchange={(color) => update(node, { color })} />
					</div>

					<DetailTopics {node} />

					<dl class="stats">
						<dt class="label">{m.detail_last_touched()}</dt>
						<dd>{node.last_poked_at ? relativeDays(node.last_poked_at) : m.detail_never()}</dd>
						{#if node.kind !== 'path'}
							<dt class="label">{m.detail_pokes()}</dt>
							<dd>{pokeCount ?? '–'}</dd>
						{/if}
						<dt class="label">{m.detail_created()}</dt>
						<dd>{shortDate(node.created_at)}</dd>
						{#if node.stale_since}
							<dt class="label">{m.detail_stale_since()}</dt>
							<dd>{shortDate(node.stale_since)}</dd>
						{/if}
					</dl>

					<!-- Stamped automatically on status changes; editable when the
					     real dates differ (e.g. something started before it was logged).
					     A path's dates come from the nodes inside it. -->
					{#if node.kind !== 'idea'}
						<div class="dates">
							<label class="control">
								<span class="label">{m.field_started()}</span>
								<DateInput
									value={toDateInput(node.started_at)}
									disabled={node.kind === 'path'}
									onchange={(value) => update(node, { started_at: fromDateInput(value) })}
								/>
							</label>
							<label class="control">
								<span class="label">{m.detail_completed()}</span>
								<DateInput
									value={toDateInput(node.completed_at)}
									disabled={node.kind === 'path' || node.status !== 'done'}
									title={node.status === 'done' ? undefined : m.detail_completed_only_done()}
									onchange={(value) => update(node, { completed_at: fromDateInput(value) })}
								/>
							</label>
						</div>
					{/if}

					<div class="actions">
						<span class="label">{m.detail_actions()}</span>
						<!-- For an idea, promoting it is the main action. -->
						{#if node.kind === 'idea'}
							<Button variant="accent" onclick={() => (promoting = node)} icon={ArrowUpRight}
								>{m.promote_submit()}</Button
							>
						{:else if blocked}
							<span class="not-actionable">{m.detail_not_actionable()}</span>
						{:else if canPoke(node)}
							<div class="poke-row">
								<Button variant="poke" onclick={() => poke(node)} icon={Pointer}
									>{m.action_poke()}</Button
								>
								<PokeAt {node} />
								<PokeHistory {node} />
							</div>
						{/if}
						<!-- Paths can't be poked, but show every poke inside them. -->
						{#if node.kind === 'path' || (blocked && node.kind !== 'idea')}
							<div class="poke-row">
								<PokeHistory {node} />
							</div>
						{/if}
						<Button
							variant={node.kind === 'idea' ? 'poke' : 'accent'}
							onclick={() => goto(`/board/canvas?focus=${node.id}&node=${node.id}`)}
							icon={Spline}
						>
							{m.detail_open_canvas()}
						</Button>
						<Button
							variant="quiet"
							onclick={() => update(node, { archived: !node.archived })}
							icon={node.archived ? ArchiveRestore : Archive}
						>
							{node.archived ? m.action_restore() : m.action_archive()}
						</Button>
						{#if confirmingDelete}
							<Button variant="primary" onclick={() => remove(node)} icon={Trash2}
								>{m.action_delete_for_good()}</Button
							>
							<Button variant="quiet" onclick={() => (confirmingDelete = false)}
								>{m.action_keep()}</Button
							>
						{:else}
							<Button variant="quiet" onclick={() => (confirmingDelete = true)} icon={Trash2}
								>{m.action_delete()}</Button
							>
						{/if}
					</div>
				</aside>
			</div>
		{/if}
	</div>
{/if}

<PromoteDialog node={promoting} onclose={() => (promoting = null)} />

<Modal
	open={pendingKind !== null}
	onclose={() => (pendingKind = null)}
	label={m.kind_change_title()}
	width={440}
>
	<div class="confirm">
		<div class="label">
			{pendingKind && m.kind_change_question({ kind: kindLabel(pendingKind).toLocaleLowerCase() })}
		</div>
		<p>{m.kind_change_switch_body()}</p>
		<ul>
			{#each pendingLosses as loss (loss)}
				<li>{loss}</li>
			{/each}
		</ul>
		<div class="confirm-actions">
			<Button variant="quiet" onclick={() => (pendingKind = null)}>{m.action_cancel()}</Button>
			<Button variant="primary" onclick={() => node && confirmKindChange(node)}
				>{m.kind_change_confirm()}</Button
			>
		</div>
	</div>
</Modal>

<style>
	.scrim {
		position: fixed;
		inset: 0;
		z-index: 40;
		background: var(--scrim);
	}

	/* Centered card editor (Trello-style), not a side panel: the eye stays
	   in the middle of the screen. */
	.detail {
		position: fixed;
		z-index: 41;
		top: 5vh;
		left: 50%;
		transform: translateX(-50%);
		width: min(920px, calc(100vw - 32px));
		max-height: 90vh;
		overflow-y: auto;
		background: var(--surface);
		border: var(--border-width) solid var(--frame);
		color: var(--ink);
	}

	.stripe {
		height: 5px;
	}

	.missing {
		padding: 24px;
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 10px;
		color: var(--ink-2);
	}

	header {
		padding: 20px 28px 18px;
		border-bottom: var(--border-width-hair) solid var(--line);
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.meta-row {
		display: flex;
		align-items: center;
		gap: 10px;
		flex-wrap: wrap;
	}

	.computed {
		font: 600 11px/1 var(--font-display);
		color: var(--ink-2);
	}

	.close {
		margin-left: auto;
		border: none;
		background: none;
		font: 600 17px/1 var(--font-display);
		color: var(--ink-2);
		padding: 2px;
	}

	.title {
		border: var(--border-width-hair) solid transparent;
		background: none;
		padding: 3px 5px;
		margin: 0 -6px;
		font: 700 26px/1.2 var(--font-display);
		color: var(--ink);
	}

	.title:hover,
	.title:focus {
		border-color: var(--line);
		outline: none;
	}

	.columns {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 270px;
	}

	.main {
		padding: 22px 28px 28px;
		display: flex;
		flex-direction: column;
		gap: 26px;
		font-size: 14px;
	}

	.side {
		padding: 22px 22px 28px;
		border-left: var(--border-width-hair) solid var(--line);
		background: var(--surface-2);
		display: flex;
		flex-direction: column;
		gap: 18px;
	}

	.control {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.control .field {
		padding: 8px 28px 8px 10px;
		font-size: 13.5px;
		background-color: var(--surface);
	}

	.control :global(.segmented) {
		display: flex;
	}

	.control :global(.segmented button) {
		flex: 1;
		padding: 8px 4px;
	}

	.progress {
		margin-top: 10px;
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.progress .field {
		width: 84px;
		padding: 8px 10px;
	}

	.progress .field.unit {
		width: auto;
		flex: 1;
		min-width: 120px;
	}

	.of {
		font: 600 13px/1 var(--font-display);
		color: var(--ink-2);
	}

	.dates {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.dates :global(.field) {
		padding: 7px 10px;
		font-size: 13px;
		min-width: 0;
	}

	.confirm {
		padding: 20px 22px;
		display: flex;
		flex-direction: column;
		gap: 10px;
		font: 500 13.5px/1.5 var(--font-display);
	}

	.confirm p,
	.confirm ul {
		margin: 0;
	}

	.confirm li {
		color: var(--warn);
		font-weight: 700;
	}

	.confirm-actions {
		display: flex;
		justify-content: flex-end;
		gap: 8px;
		padding-top: 12px;
		border-top: var(--border-width-hair) solid var(--line);
	}

	.stats {
		margin: 0;
		display: grid;
		grid-template-columns: auto 1fr;
		gap: 9px 12px;
		align-items: baseline;
	}

	.stats dd {
		margin: 0;
		text-align: right;
		font: 700 13.5px/1 var(--font-display);
	}

	.actions {
		display: flex;
		flex-direction: column;
		gap: 7px;
	}

	.actions :global(.button) {
		width: 100%;
		justify-content: flex-start;
	}

	.poke-row {
		display: flex;
		gap: 7px;
	}

	.not-actionable {
		font: 700 12.5px/1 var(--font-display);
		color: var(--ink-2);
		border: var(--border-width-hair) solid var(--line);
		padding: 10px 12px;
	}

	@media (max-width: 760px) {
		.detail {
			top: 0;
			max-height: 100dvh;
			width: 100vw;
		}

		.columns {
			grid-template-columns: minmax(0, 1fr);
		}

		.side {
			border-left: none;
			border-top: var(--border-width-hair) solid var(--line);
		}
	}

	/* Phones: a full-screen sheet. Status, kind, focus and poking come first,
	   then the content, then the rest of the side column. */
	@media (max-width: 700px) {
		.detail {
			inset: 0;
			transform: none;
			width: 100%;
			height: 100dvh;
			border: none;
			overscroll-behavior: contain;
			animation: sheet-up var(--normal) var(--ease);
		}

		header {
			position: sticky;
			top: 0;
			z-index: 2;
			padding: 6px 16px 12px;
			gap: 6px;
			background: var(--surface);
		}

		.close {
			width: 44px;
			height: 44px;
			margin-right: -12px;
			font-size: 19px;
		}

		.title {
			font-size: 21px;
		}

		.columns {
			display: flex;
			flex-direction: column;
			gap: 16px;
			padding: 16px 0 calc(32px + env(safe-area-inset-bottom));
		}

		.side,
		.actions {
			display: contents;
		}

		.side > :global(*),
		.actions > :global(*) {
			order: 3;
			margin-inline: 16px;
		}

		.side > .control:has(select),
		.side > .control:has(:global(.segmented)),
		.actions > .poke-row {
			order: 1;
		}

		.actions :global(.button) {
			width: auto;
		}

		.main {
			order: 2;
			padding: 20px 16px;
			gap: 22px;
			border-block: var(--border-width-hair) solid var(--line);
		}

		.poke-row :global(.button) {
			flex: 1;
			min-height: 40px;
		}

		.progress {
			flex-wrap: wrap;
		}
	}

	@keyframes sheet-up {
		from {
			transform: translateY(24px);
			opacity: 0;
		}
	}
</style>
