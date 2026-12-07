<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { ArchiveRestore, ArrowUpRight } from '@lucide/svelte';
	import KindMark from '$lib/components/KindMark.svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import PromoteDialog from '$lib/components/PromoteDialog.svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import Tabs from '$lib/components/ui/Tabs.svelte';
	import { nodesApi } from '$lib/api/endpoints';
	import { accentColor, isIdea, notesExcerpt, shortDate } from '$lib/graph/display';
	import { focusLabel, kindLabel, statusLabel } from '$lib/i18n';
	import { openNode, withParam } from '$lib/navigation';
	import { graph } from '$lib/stores/graph.svelte';
	import { notify, notifyError } from '$lib/stores/toasts.svelte';
	import type { EdgeKind } from '$lib/types/EdgeKind';
	import type { NodeFocus } from '$lib/types/NodeFocus';
	import type { NodeKind } from '$lib/types/NodeKind';
	import type { NodeResponse } from '$lib/types/NodeResponse';
	import type { NodeStatus } from '$lib/types/NodeStatus';
	import type { NodeView } from '$lib/types/NodeView';

	const VIEWS: NodeView[] = ['ideas', 'all', 'archived'];
	const view = $derived<NodeView>(
		VIEWS.find((candidate) => candidate === page.url.searchParams.get('tab')) ?? 'ideas'
	);

	let kind = $state<NodeKind | ''>('');
	let status = $state<NodeStatus | ''>('');
	let focus = $state<NodeFocus | ''>('');
	let topicId = $state('');
	let sort = $state<'captured' | 'title' | 'touched'>('captured');

	let rows = $state<NodeResponse[] | null>(null);
	let promoting = $state<NodeResponse | null>(null);

	// Kind/status/focus/view filter server-side; refetch on any change and
	// whenever the graph cache reloads after a mutation.
	$effect(() => {
		void graph.version;
		// Filters hidden on the current tab don't apply (ideas fixes the
		// kind and has no status/focus; archived fixes the flag).
		const ideas = view === 'ideas';
		const query = {
			view,
			kind: ideas ? null : kind || null,
			status: view === 'all' ? status || null : null,
			focus: ideas ? null : focus || null
		};
		nodesApi
			.list(query)
			.then((nodes) => (rows = nodes))
			.catch(notifyError);
	});

	const tabs = $derived([
		{
			value: 'ideas' as const,
			label: m.dash_ideas(),
			count: graph.nodes.filter((node) => isIdea(node) && !node.archived).length
		},
		{ value: 'all' as const, label: m.nodes_tab_all(), count: graph.nodes.length },
		{
			value: 'archived' as const,
			label: m.nodes_tab_archived(),
			count: graph.nodes.filter((node) => node.archived).length
		}
	]);

	const visibleRows = $derived.by(() => {
		// Archived ideas live under the Archived tab, not the Ideas list.
		const filtered = (rows ?? []).filter(
			(node) =>
				(!topicId || node.topic_ids.includes(topicId)) && !(view === 'ideas' && node.archived)
		);
		const touched = (node: NodeResponse) => node.last_poked_at ?? '';
		return filtered.toSorted((left, right) =>
			sort === 'title'
				? left.title.localeCompare(right.title)
				: sort === 'touched'
					? touched(right).localeCompare(touched(left))
					: right.created_at.localeCompare(left.created_at)
		);
	});

	const LINK_MARKS: Record<EdgeKind, string> = {
		requires: '⟵',
		part_of: '↳',
		related: '┈',
		precedes: '⟶'
	};

	function linksOf(node: NodeResponse) {
		return graph.edges
			.filter((edge) => edge.from_node_id === node.id)
			.flatMap((edge) => {
				const target = graph.nodeById.get(edge.to_node_id);
				if (!target) return [];
				const unmet = edge.kind === 'requires' && target.status !== 'done';
				return [{ id: edge.id, mark: LINK_MARKS[edge.kind], title: target.title, unmet }];
			});
	}

	async function restore(node: NodeResponse) {
		const restored = await graph.mutate(() => nodesApi.update(node.id, { archived: false }));
		if (restored) notify(m.restored({ title: node.title }));
	}

	const footer = $derived(
		view === 'ideas'
			? m.nodes_footer_ideas({ count: visibleRows.length })
			: view === 'archived'
				? m.nodes_footer_archived({ count: visibleRows.length })
				: m.nodes_footer_all({ count: visibleRows.length })
	);
</script>

<Tabs
	{tabs}
	value={view}
	onchange={(tab) => goto(withParam('tab', tab), { noScroll: true, keepFocus: true })}
/>

<div class="page">
	<div class="filters">
		{#if view !== 'ideas'}
			<label class="filter">
				<span>{m.field_kind()}</span>
				<select bind:value={kind}>
					<option value="">{m.filter_any()}</option>
					{#each ['idea', 'project', 'study', 'path'] as const as option (option)}
						<option value={option}>{kindLabel(option)}</option>
					{/each}
				</select>
			</label>
		{/if}
		{#if view === 'all'}
			<label class="filter">
				<span>{m.field_status()}</span>
				<select bind:value={status}>
					<option value="">{m.filter_any()}</option>
					{#each ['idea', 'queued', 'active', 'paused', 'done'] as const as option (option)}
						<option value={option}>{statusLabel(option)}</option>
					{/each}
				</select>
			</label>
		{/if}
		{#if view !== 'ideas'}
			<label class="filter">
				<span>{m.field_focus()}</span>
				<select bind:value={focus}>
					<option value="">{m.filter_any()}</option>
					{#each ['primary', 'secondary', 'background'] as const as option (option)}
						<option value={option}>{focusLabel(option)}</option>
					{/each}
				</select>
			</label>
		{/if}
		<label class="filter">
			<span>{m.field_tag()}</span>
			<select bind:value={topicId}>
				<option value="">{m.filter_any()}</option>
				{#each graph.topics as topic (topic.id)}
					<option value={topic.id}>{topic.name}</option>
				{/each}
			</select>
		</label>
		<label class="filter sort">
			<span>{m.nodes_sort()}</span>
			<select bind:value={sort}>
				<option value="captured">{m.nodes_sort_captured()}</option>
				<option value="touched">{m.nodes_sort_touched()}</option>
				<option value="title">{m.nodes_sort_title()}</option>
			</select>
		</label>
	</div>

	<div class="table-wrap">
		<table>
			<thead>
				<tr>
					<th class="dot-col"><span class="visually-hidden">{m.field_accent()}</span></th>
					<th>{m.field_node()}</th>
					<th class="links-col">{m.nodes_col_links()}</th>
					<th class="tags-col">{m.nodes_col_tags()}</th>
					<th class="date-col">{m.nodes_col_captured()}</th>
					<th class="action-col">{m.nodes_col_action()}</th>
				</tr>
			</thead>
			<tbody>
				{#if rows === null}
					<tr><td colspan="6" class="empty">{m.loading()}</td></tr>
				{:else if !visibleRows.length}
					<tr>
						<td colspan="6" class="empty">
							{view === 'ideas'
								? m.nodes_no_ideas()
								: view === 'archived'
									? m.nodes_nothing_archived()
									: m.board_no_match()}
						</td>
					</tr>
				{/if}
				{#each visibleRows as node (node.id)}
					{@const links = linksOf(node)}
					<tr onclick={() => openNode(node.id)}>
						<td class="dot-col">
							<span class="dot" style:background={accentColor(node)}></span>
						</td>
						<td>
							<!-- Focusable handle for keyboard users; its click bubbles to the row. -->
							<button type="button" class="title">
								{node.title}
							</button>
							<div class="sub">
								<span class="kind">
									<KindMark kind={node.kind} />
									{[kindLabel(node.kind), node.status && statusLabel(node.status)]
										.filter(Boolean)
										.join(' · ')
										.toLocaleLowerCase()}
								</span>
								{notesExcerpt(node.notes)}
							</div>
						</td>
						<td class="links-col">
							{#each links.slice(0, 2) as link (link.id)}
								<div class="link" class:unmet={link.unmet}>{link.mark} {link.title}</div>
							{:else}
								<span class="link">{m.nodes_no_links()}</span>
							{/each}
							{#if links.length > 2}<div class="link">
									{m.nodes_more_links({ count: links.length - 2 })}
								</div>{/if}
						</td>
						<td class="tags-col">
							<div class="tags">
								{#each node.topic_ids as id (id)}
									{@const topic = graph.topicById.get(id)}
									{#if topic}<span class="tag">{topic.name}</span>{/if}
								{/each}
							</div>
						</td>
						<td class="date-col">{shortDate(node.created_at)}</td>
						<td class="action-col">
							<!-- stopPropagation: the row itself opens the detail panel. -->
							<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
							<span onclick={(event) => event.stopPropagation()}>
								{#if node.archived}
									<Button variant="poke" onclick={() => restore(node)} icon={ArchiveRestore}
										>{m.action_restore()}</Button
									>
								{:else if isIdea(node)}
									<Button variant="poke" onclick={() => (promoting = node)} icon={ArrowUpRight}
										>{m.nodes_to_board()}</Button
									>
								{/if}
							</span>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>

	<div class="footer">{footer}</div>
</div>

<PromoteDialog node={promoting} onclose={() => (promoting = null)} />

<style>
	.page {
		padding: 16px 22px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.filters {
		display: flex;
		align-items: center;
		gap: 9px;
		flex-wrap: wrap;
	}

	.filter {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		background: var(--surface);
		border: var(--border-width-hair) solid var(--line);
		padding: 0 0 0 12px;
		font: 600 12.5px/1 var(--font-display);
		color: var(--ink-3);
	}

	.filter span::after {
		content: ':';
	}

	.filter select {
		border: none;
		background: transparent;
		padding: 8px 10px 8px 2px;
		font: 700 12.5px/1 var(--font-display);
		color: var(--ink);
		cursor: pointer;
	}

	.sort {
		margin-left: auto;
	}

	.table-wrap {
		background: var(--surface);
		border: var(--border-width) solid var(--line);
		overflow-x: auto;
	}

	table {
		width: 100%;
		border-collapse: collapse;
		min-width: 640px;
	}

	th {
		text-align: left;
		padding: 10px 14px;
		background: var(--surface-2);
		border-bottom: var(--border-width-hair) solid var(--line);
		font: 700 10.5px/1 var(--font-mono);
		letter-spacing: 0.11em;
		text-transform: uppercase;
		color: var(--ink-2);
		white-space: nowrap;
	}

	td {
		padding: var(--row-pad);
		padding-left: 14px;
		padding-right: 14px;
		border-bottom: var(--border-width-hair) solid var(--line);
		vertical-align: middle;
	}

	tbody tr {
		cursor: pointer;
	}

	tbody tr:hover {
		background: var(--surface-2);
	}

	tbody tr:last-child td {
		border-bottom: none;
	}

	.dot-col {
		width: 16px;
		padding-right: 0;
	}

	.dot {
		display: block;
		width: 7px;
		height: 7px;
		margin: auto;
	}

	.title {
		border: none;
		background: none;
		padding: 0;
		text-align: left;
		font: 700 14.5px/1.2 var(--font-display);
		color: var(--ink);
	}

	.sub {
		margin-top: 4px;
		font: 500 12px/1.3 var(--font-display);
		color: var(--ink-2);
	}

	.kind {
		font: 500 10px/1 var(--font-mono);
		letter-spacing: 0.1em;
		text-transform: uppercase;
		margin-right: 6px;
	}

	.links-col {
		width: 190px;
	}

	.link {
		font: 500 11.5px/1.4 var(--font-mono);
		color: var(--ink-2);
	}

	.link.unmet {
		color: var(--warn);
	}

	.tags-col {
		width: 130px;
	}

	.tags {
		display: flex;
		gap: 5px;
		flex-wrap: wrap;
	}

	.tag {
		font: 600 10.5px/1 var(--font-display);
		color: var(--ink-3);
		background: var(--chip);
		padding: 5px 8px;
	}

	.date-col {
		width: 90px;
		font: 600 12px/1 var(--font-display);
		color: var(--ink-2);
		white-space: nowrap;
	}

	.action-col {
		width: 100px;
		text-align: right;
	}

	.empty {
		padding: 28px 18px;
		text-align: center;
		color: var(--ink-2);
		cursor: default;
	}

	.footer {
		font: 600 12px/1 var(--font-display);
		color: var(--ink-2);
	}

	/* Phones: each row becomes a card - title and kind first, links, tags and actions below. */
	@media (max-width: 700px) {
		.page {
			padding: 12px;
			gap: 12px;
		}

		.filters {
			display: grid;
			grid-template-columns: 1fr 1fr;
			gap: 8px;
		}

		.filter {
			min-width: 0;
		}

		.filter select {
			flex: 1;
			min-width: 0;
			padding: 11px 8px 11px 2px;
		}

		.sort {
			margin-left: 0;
		}

		.table-wrap {
			overflow: visible;
			background: none;
			border: none;
		}

		table,
		tbody {
			display: block;
			min-width: 0;
		}

		thead {
			display: none;
		}

		tbody {
			display: flex;
			flex-direction: column;
			gap: 8px;
		}

		tbody tr {
			position: relative;
			display: flex;
			flex-wrap: wrap;
			align-items: center;
			gap: 8px 12px;
			padding: 12px 14px 12px 30px;
			background: var(--surface);
			border: var(--border-width-hair) solid var(--line);
		}

		tbody tr:last-child td,
		td {
			display: block;
			width: auto;
			padding: 0;
			border: none;
		}

		.dot-col {
			position: absolute;
			left: 14px;
			top: 18px;
		}

		td:nth-child(2) {
			flex: 1 0 100%;
		}

		.sub {
			display: -webkit-box;
			-webkit-line-clamp: 2;
			line-clamp: 2;
			-webkit-box-orient: vertical;
			overflow: hidden;
		}

		/* Empty cells ("no links", no tags) are noise on a small card. */
		.links-col:has(span.link),
		.tags-col:has(.tags:empty) {
			display: none;
		}

		.action-col {
			margin-left: auto;
		}

		.empty {
			flex: 1;
		}
	}
</style>
