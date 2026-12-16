<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { tick } from 'svelte';
	import { page } from '$app/state';
	import {
		ChevronDown,
		ChevronRight,
		ChevronUp,
		FolderPlus,
		GripVertical,
		Pencil,
		Plus,
		Rows3,
		Trash2,
		X
	} from '@lucide/svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import Icon from '$lib/components/ui/Icon.svelte';
	import { plannerApi, tasksApi } from '$lib/api/endpoints';
	import {
		MAX_UNIT_WIDTH,
		MIN_UNIT_WIDTH,
		chartExtent,
		fitsInRow,
		isPlaced,
		nextDefaultTitle,
		nowX,
		plannerGroups,
		rowsSpan,
		shiftTasks,
		taskColor,
		tasksBetween,
		taskStatusAt,
		unitAt,
		unitLabel,
		type PlacedTask
	} from '$lib/graph/planner';
	import { graph } from '$lib/stores/graph.svelte';
	import { prefs, savePrefs } from '$lib/stores/prefs.svelte';
	import { notify, notifyError } from '$lib/stores/toasts.svelte';
	import type { PlannerResponse } from '$lib/types/PlannerResponse';
	import type { PlannerRowResponse } from '$lib/types/PlannerRowResponse';
	import type { PlannerSectionResponse } from '$lib/types/PlannerSectionResponse';
	import type { TaskResponse } from '$lib/types/TaskResponse';
	import { phone } from '$lib/stores/ui.svelte';
	import GroupEditDialog from './GroupEditDialog.svelte';
	import PlannerTask from './PlannerTask.svelte';
	import TaskDialog from './TaskDialog.svelte';
	import UnplacedTasks, { TASK_DRAG_TYPE } from './UnplacedTasks.svelte';

	/** Width of the row-title column, which stays put while the units scroll. */
	// Narrower on phones so the chart keeps most of the width.
	const LABEL_COLUMN = $derived(phone.current ? 116 : 220);
	const ZOOM_STEP = 1.25;
	const MAX_NOW = 10_000;
	const ROW_DRAG_TYPE = 'application/x-loom-planner-row';

	let planner = $state.raw<PlannerResponse | null>(null);
	let loadFailed = $state(false);
	type Placement = Pick<PlacedTask, 'id' | 'row_id' | 'start_unit' | 'duration'>;
	// Dropped tasks / a moved Now line keep their new spot until the refetch confirms it.
	let pending = $state.raw<Placement[]>([]);
	let draftNow = $state<number | null>(null);

	$effect(() => {
		void graph.version;
		plannerApi
			.get()
			.then((loaded) => {
				planner = loaded;
				pending = [];
				draftNow = null;
				loadFailed = false;
			})
			.catch((error) => {
				loadFailed = true;
				notifyError(error);
			});
	});

	const tasks = $derived(
		(planner?.tasks ?? []).map((task) => ({
			...task,
			...pending.find((placement) => placement.id === task.id)
		}))
	);
	const unplaced = $derived(tasks.filter((task) => !isPlaced(task)));
	const rows = $derived(planner?.rows ?? []);
	const sections = $derived(planner?.sections ?? []);
	const groups = $derived(plannerGroups(sections, rows));
	const nowUnit = $derived(draftNow ?? planner?.now_unit ?? 0);
	const unitWidth = $derived(prefs.plannerUnitWidth);
	const extent = $derived(chartExtent(tasks, nowUnit));
	const axisWidth = $derived(extent * unitWidth);
	// Thin the ruler's numbers out when zoomed far out.
	const labelEvery = $derived(unitWidth >= 28 ? 1 : 5);
	const unitName = $derived(unitLabel(prefs.plannerUnitLabel));
	const rulerUnits = $derived(
		Array.from({ length: Math.ceil(extent / labelEvery) }, (_, index) => index * labelEvery)
	);

	const isCollapsed = (sectionId: string) => prefs.collapsedPlannerSections[sectionId] ?? false;
	function toggleSection(sectionId: string) {
		prefs.collapsedPlannerSections[sectionId] = !isCollapsed(sectionId);
		savePrefs();
	}

	/** Status as shown: previewed from the (possibly dragged) Now line when auto status is on. */
	const shownStatus = (task: PlacedTask) =>
		prefs.plannerAutoStatus ? taskStatusAt(nowUnit, task) : task.status;

	// ---- Task dialog ----

	let dialog = $state<{
		task: TaskResponse | null;
		placement: { rowId: string; start: number } | null;
	} | null>(null);

	const openTask = (task: TaskResponse) => (dialog = { task, placement: null });

	// ---- Selecting several tasks (Ctrl/Cmd toggles one, Shift takes a range) ----

	let selectedIds = $state.raw<string[]>([]);
	let anchorId: string | null = null;
	let groupEditing = $state(false);
	let confirmingDelete = $state(false);

	const visibleRowIds = $derived(
		groups
			.filter((group) => !group.section || !isCollapsed(group.section.id))
			.flatMap((group) => group.rows.map((row) => row.id))
	);
	const visibleTasks = $derived(
		tasks.filter(isPlaced).filter((task) => visibleRowIds.includes(task.row_id))
	);
	// Only what's on screen: nothing in a collapsed section is changed unseen.
	const selected = $derived(visibleTasks.filter((task) => selectedIds.includes(task.id)));

	function select(ids: string[]) {
		selectedIds = ids;
		confirmingDelete = false;
	}

	/** Applies a Ctrl/Cmd/Shift click or key press; false without a modifier. */
	function selectWith(event: PointerEvent | KeyboardEvent, task: PlacedTask): boolean {
		if (event.shiftKey) {
			const anchor = visibleTasks.find((candidate) => candidate.id === anchorId) ?? task;
			anchorId = anchor.id;
			select(tasksBetween(visibleTasks, visibleRowIds, anchor, task).map(({ id }) => id));
			return true;
		}
		anchorId = task.id;
		if (!event.ctrlKey && !event.metaKey) return false;
		const ids = selected.map(({ id }) => id);
		select(ids.includes(task.id) ? ids.filter((id) => id !== task.id) : [...ids, task.id]);
		return true;
	}

	function onSelectionKey(event: KeyboardEvent) {
		if (event.key === 'Escape' && !document.querySelector('dialog[open]')) select([]);
	}

	async function deleteSelected() {
		confirmingDelete = false;
		await graph.mutate(() => tasksApi.removeMany(selected.map(({ id }) => id)));
	}

	// ---- Dragging task cards (pointer events: snapped to units, across rows) ----

	type TaskDrag = {
		origin: PlacedTask;
		mode: 'move' | 'resize';
		pointerX: number;
		pointerY: number;
		moved: boolean;
		/** The dragged tasks before the drag, and where they'd land now. */
		group: PlacedTask[];
		spots: PlacedTask[];
		valid: boolean;
	};
	let taskDrag = $state.raw<TaskDrag | null>(null);

	function startTaskDrag(event: PointerEvent, task: PlacedTask, mode: 'move' | 'resize') {
		if (event.button !== 0) return;
		event.preventDefault();
		if (selectWith(event, task)) return;
		const inSelection = selectedIds.includes(task.id);
		if (!inSelection) select([]);
		const group = inSelection && mode === 'move' ? selected : [task];
		taskDrag = {
			origin: task,
			mode,
			pointerX: event.clientX,
			pointerY: event.clientY,
			moved: false,
			group,
			spots: group,
			valid: true
		};
	}

	/** The row under a viewport point (its title cell or its track). */
	function rowAt(clientX: number, clientY: number): string | null {
		const element = document.elementFromPoint(clientX, clientY)?.closest('[data-row-id]');
		return element?.getAttribute('data-row-id') ?? null;
	}

	function moveTaskDrag(event: PointerEvent) {
		if (!taskDrag) return;
		const dx = event.clientX - taskDrag.pointerX;
		const dy = event.clientY - taskDrag.pointerY;
		if (!taskDrag.moved && Math.hypot(dx, dy) < 4) return;
		const { origin, mode, group } = taskDrag;
		const delta = Math.round(dx / unitWidth);
		let spots: PlacedTask[];
		if (mode === 'resize') {
			spots = [{ ...origin, duration: Math.max(1, origin.duration + delta) }];
		} else {
			const rowId = rowAt(event.clientX, event.clientY) ?? spotOf(origin).row_id;
			const rowDelta = visibleRowIds.indexOf(rowId) - visibleRowIds.indexOf(origin.row_id);
			spots = shiftTasks(group, visibleRowIds, rowDelta, delta);
		}
		const groupIds = group.map(({ id }) => id);
		const valid = spots.every((spot) =>
			fitsInRow(tasks, spot.row_id, spot.start_unit, spot.duration, groupIds)
		);
		taskDrag = { ...taskDrag, moved: true, spots, valid };
	}

	async function endTaskDrag() {
		const drag = taskDrag;
		taskDrag = null;
		if (!drag) return;
		if (!drag.moved) {
			select([]);
			return openTask(drag.origin);
		}
		if (!drag.valid) return notify(m.planner_overlap(), 'error');
		const unchanged = drag.spots.every((spot, index) => {
			const before = drag.group[index];
			return (
				spot.row_id === before.row_id &&
				spot.start_unit === before.start_unit &&
				spot.duration === before.duration
			);
		});
		if (!unchanged) await placeTasks(drag.spots);
	}

	async function placeTasks(spots: Placement[]) {
		pending = spots.map(({ id, row_id, start_unit, duration }) => ({
			id,
			row_id,
			start_unit,
			duration
		}));
		const saved = await graph.mutate(() => tasksApi.updateMany(pending));
		if (!saved) pending = [];
	}

	/** Where a task is drawn: the drag's spot while it's being dragged. */
	const spotOf = (task: PlacedTask) =>
		(taskDrag?.moved && taskDrag.spots.find((spot) => spot.id === task.id)) || task;

	const tasksByRow = $derived.by(() => {
		// Built fresh on every change and never mutated after, so a plain Map is enough.
		// eslint-disable-next-line svelte/prefer-svelte-reactivity
		const byRow = new Map<string, PlacedTask[]>();
		for (const task of tasks.filter(isPlaced)) {
			const { row_id } = spotOf(task);
			byRow.set(row_id, [...(byRow.get(row_id) ?? []), task]);
		}
		return byRow;
	});

	// ---- Dropping an unplaced task from the side panel ----

	let incoming = $state<TaskResponse | null>(null);
	let dropGhost = $state<{ rowId: string; start: number; valid: boolean } | null>(null);

	function unitUnder(event: MouseEvent, track: HTMLElement) {
		return unitAt(event.clientX - track.getBoundingClientRect().left, unitWidth);
	}

	function overTrack(event: DragEvent, rowId: string) {
		if (!incoming || !event.dataTransfer?.types.includes(TASK_DRAG_TYPE)) return;
		event.preventDefault();
		const start = unitUnder(event, event.currentTarget as HTMLElement);
		dropGhost = { rowId, start, valid: fitsInRow(tasks, rowId, start, incoming.duration) };
	}

	async function dropOnTrack(event: DragEvent, rowId: string) {
		const task = incoming;
		const ghost = dropGhost;
		incoming = null;
		dropGhost = null;
		if (!task || !ghost || ghost.rowId !== rowId) return;
		event.preventDefault();
		if (!ghost.valid) return notify(m.planner_overlap(), 'error');
		await placeTasks([
			{ id: task.id, row_id: rowId, start_unit: ghost.start, duration: task.duration }
		]);
	}

	function createAt(event: MouseEvent, rowId: string) {
		if (event.target !== event.currentTarget) return;
		const start = unitUnder(event, event.currentTarget as HTMLElement);
		if (!fitsInRow(tasks, rowId, start, 1)) return;
		dialog = { task: null, placement: { rowId, start } };
	}

	// ---- The Now line ----

	let ruler: HTMLDivElement | undefined = $state();
	let draggingNow = false;

	function nowUnder(clientX: number) {
		if (!ruler) return nowUnit;
		return Math.min(MAX_NOW, unitAt(clientX - ruler.getBoundingClientRect().left, unitWidth));
	}

	function startNowDrag(event: PointerEvent) {
		if (event.button !== 0) return;
		event.preventDefault();
		draggingNow = true;
		draftNow = nowUnder(event.clientX);
	}

	async function commitNow(unit: number) {
		if (!planner) return;
		const next = Math.max(0, Math.min(MAX_NOW, unit));
		if (next === planner.now_unit) {
			draftNow = null;
			return;
		}
		draftNow = next;
		const saved = await graph.mutate(() => plannerApi.setNow(next));
		if (!saved) draftNow = null;
	}

	function onNowKey(event: KeyboardEvent) {
		const step = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
		if (step !== undefined) {
			event.preventDefault();
			commitNow(nowUnit + step);
		} else if (event.key === 'Home') {
			event.preventDefault();
			commitNow(0);
		}
	}

	function onPointerMove(event: PointerEvent) {
		if (draggingNow) draftNow = nowUnder(event.clientX);
		else moveTaskDrag(event);
	}

	function onPointerUp() {
		if (draggingNow) {
			draggingNow = false;
			commitNow(draftNow ?? nowUnit);
		} else {
			endTaskDrag();
		}
	}

	// ---- Rows and sections ----

	const allTitles = (items: { title: string }[]) => items.map((item) => item.title);

	function addRow(sectionId: string | null = null) {
		const title = nextDefaultTitle(allTitles(rows), m.planner_row_prefix());
		graph.mutate(() => plannerApi.createRow({ title, section_id: sectionId }));
	}

	function addSection() {
		const title = nextDefaultTitle(allTitles(sections), m.planner_section_prefix());
		const rowTitle = nextDefaultTitle(allTitles(rows), m.planner_row_prefix());
		// A section starts with one row, ready for tasks.
		graph.mutate(async () => {
			const section = await plannerApi.createSection({ title });
			return plannerApi.createRow({ title: rowTitle, section_id: section.id });
		});
	}

	/** Moves a row one place up or down within its group. */
	function shiftRow(row: PlannerRowResponse, siblings: PlannerRowResponse[], step: -1 | 1) {
		const position = siblings.indexOf(row) + step;
		if (position < 0 || position >= siblings.length) return;
		graph.mutate(() => plannerApi.updateRow(row.id, { position }));
	}

	function shiftSection(section: PlannerSectionResponse, step: -1 | 1) {
		const ordered = groups.flatMap((group) => (group.section ? [group.section] : []));
		const position = ordered.indexOf(section) + step;
		if (position < 0 || position >= ordered.length) return;
		graph.mutate(() => plannerApi.updateSection(section.id, { position }));
	}

	// Inline title editing, keyed `row:<id>` / `section:<id>`.
	let editing = $state<string | null>(null);
	let draft = $state('');

	function startEdit(key: string, title: string) {
		editing = key;
		draft = title;
	}

	function saveTitle(kind: 'row' | 'section', id: string, current: string) {
		const title = draft.trim();
		editing = null;
		if (!title || title === current) return;
		graph.mutate(() =>
			kind === 'row' ? plannerApi.updateRow(id, { title }) : plannerApi.updateSection(id, { title })
		);
	}

	// Reordering rows: drag a row's grip onto another row (before/after) or a section header.
	let rowDrag = $state<string | null>(null);
	let rowTarget = $state<
		| { kind: 'row'; rowId: string; before: boolean }
		| { kind: 'section'; sectionId: string }
		| { kind: 'root' }
		| null
	>(null);

	function overRowLabel(event: DragEvent, rowId: string) {
		if (!rowDrag || rowId === rowDrag) return;
		event.preventDefault();
		const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
		rowTarget = { kind: 'row', rowId, before: event.clientY < box.top + box.height / 2 };
	}

	function overSection(event: DragEvent, sectionId: string) {
		if (!rowDrag) return;
		event.preventDefault();
		rowTarget = { kind: 'section', sectionId };
	}

	function overRoot(event: DragEvent) {
		if (!rowDrag) return;
		event.preventDefault();
		rowTarget = { kind: 'root' };
	}

	function dropRow(event: DragEvent) {
		const moved = rowDrag;
		const target = rowTarget;
		rowDrag = null;
		rowTarget = null;
		if (!moved || !target) return;
		event.preventDefault();
		if (target.kind === 'section') {
			graph.mutate(() => plannerApi.updateRow(moved, { section_id: target.sectionId }));
		} else if (target.kind === 'root') {
			graph.mutate(() => plannerApi.updateRow(moved, { section_id: null }));
		} else {
			const targetRow = rows.find((row) => row.id === target.rowId);
			if (!targetRow) return;
			const siblings = groups
				.find((group) => (group.section?.id ?? null) === targetRow.section_id)!
				.rows.filter((row) => row.id !== moved);
			const position = siblings.indexOf(targetRow) + (target.before ? 0 : 1);
			graph.mutate(() =>
				plannerApi.updateRow(moved, { section_id: targetRow.section_id, position })
			);
		}
	}

	// ---- Zoom and scrolling ----

	let viewport: HTMLDivElement | undefined = $state();

	function zoomTo(next: number, pointerX = (viewport?.clientWidth ?? LABEL_COLUMN) / 2) {
		if (!viewport) return;
		const clamped = Math.min(MAX_UNIT_WIDTH, Math.max(MIN_UNIT_WIDTH, Math.round(next)));
		const axisPointer = Math.max(0, pointerX - LABEL_COLUMN);
		const unitUnderPointer = (viewport.scrollLeft + axisPointer) / unitWidth;
		prefs.plannerUnitWidth = clamped;
		savePrefs();
		requestAnimationFrame(() => {
			if (viewport) viewport.scrollLeft = unitUnderPointer * clamped - axisPointer;
		});
	}

	function jumpToNow(behavior: ScrollBehavior = 'smooth') {
		if (!viewport) return;
		const visible = viewport.clientWidth - LABEL_COLUMN;
		viewport.scrollTo({ left: nowX(nowUnit, unitWidth) - visible * 0.3, behavior });
	}

	// Over the chart the wheel scrolls the units sideways (Shift+wheel scrolls
	// the rows); over the title column it scrolls the rows. Ctrl+wheel zooms
	// around the pointer. Non-passive to stop the page zoom / native scroll.
	$effect(() => {
		if (!viewport) return;
		const element = viewport;
		const onWheel = (event: WheelEvent) => {
			const pointerX = event.clientX - element.getBoundingClientRect().left;
			if (event.ctrlKey) {
				event.preventDefault();
				const factor = event.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP;
				zoomTo(unitWidth * factor, pointerX);
				return;
			}
			// Line-based wheels (Firefox) report rows, not pixels.
			const scale = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
			if (event.shiftKey) {
				// Some browsers already swap Shift+wheel into deltaX.
				event.preventDefault();
				element.scrollTop += (event.deltaY || event.deltaX) * scale;
				return;
			}
			// Title column, or a trackpad's own sideways swipe: scroll natively.
			if (pointerX < LABEL_COLUMN || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return;
			event.preventDefault();
			element.scrollLeft += event.deltaY * scale;
		};
		element.addEventListener('wheel', onWheel, { passive: false });
		return () => element.removeEventListener('wheel', onWheel);
	});

	// `?task=<id>` (dashboard, node card): scroll to it and flash it once loaded.
	const linkedTask = $derived(page.url.searchParams.get('task'));
	let shownLink: string | null = null;
	$effect(() => {
		if (!planner || !linkedTask || shownLink === linkedTask) return;
		shownLink = linkedTask;
		const task = planner.tasks.find((candidate) => candidate.id === linkedTask);
		if (!task) return;
		if (!isPlaced(task)) {
			prefs.unplacedPanelOpen = true;
			return;
		}
		const row = planner.rows.find((candidate) => candidate.id === task.row_id);
		if (row?.section_id && isCollapsed(row.section_id)) toggleSection(row.section_id);
		tick().then(() =>
			document
				.querySelector(`[data-task-id="${task.id}"]`)
				?.scrollIntoView({ block: 'center', inline: 'center', behavior: 'smooth' })
		);
	});
</script>

<svelte:window onpointermove={onPointerMove} onpointerup={onPointerUp} onkeydown={onSelectionKey} />

<div class="page">
	<div class="toolbar">
		<Button variant="secondary" icon={Rows3} onclick={() => addRow()}>{m.planner_add_row()}</Button>
		<Button variant="secondary" icon={FolderPlus} onclick={addSection}
			>{m.planner_add_section()}</Button
		>
		<Button variant="primary" icon={Plus} onclick={() => (dialog = { task: null, placement: null })}
			>{m.task_new()}</Button
		>
		<span class="divider"></span>
		<button
			type="button"
			class="tool"
			aria-label={m.zoom_out()}
			onclick={() => zoomTo(unitWidth / ZOOM_STEP)}>−</button
		>
		<span class="zoom">{m.planner_zoom({ px: unitWidth })}</span>
		<button
			type="button"
			class="tool"
			aria-label={m.zoom_in()}
			onclick={() => zoomTo(unitWidth * ZOOM_STEP)}>+</button
		>
		<button type="button" class="tool now" onclick={() => jumpToNow()}>
			<span class="now-swatch"></span>{m.planner_now_at({ unit: nowUnit })}
		</button>
		{#if selected.length}
			<div class="selection">
				{#if confirmingDelete}
					<span>{m.planner_delete_selected({ count: selected.length })}</span>
					<Button variant="primary" icon={Trash2} onclick={deleteSelected}
						>{m.action_delete()}</Button
					>
					<Button onclick={() => (confirmingDelete = false)}>{m.action_cancel()}</Button>
				{:else}
					<span role="status">{m.planner_selected({ count: selected.length })}</span>
					<Button icon={Pencil} onclick={() => (groupEditing = true)}
						>{m.tasks_edit({ count: selected.length })}</Button
					>
					<Button icon={Trash2} onclick={() => (confirmingDelete = true)}
						>{m.action_delete()}</Button
					>
					<Button variant="quiet" icon={X} onclick={() => select([])}>{m.action_clear()}</Button>
				{/if}
			</div>
		{:else}
			<span class="hint">{m.planner_hint()}</span>
		{/if}
	</div>

	<div class="workspace">
		{#if !planner}
			<p class="muted">{loadFailed ? m.dash_load_failed() : m.loading()}</p>
		{:else}
			<div
				class="viewport"
				bind:this={viewport}
				style:--unit="{unitWidth}px"
				style:--label-column="{LABEL_COLUMN}px"
			>
				<div class="sheet" style:width="{LABEL_COLUMN + axisWidth}px">
					<div class="line head">
						<div class="label-cell corner">
							<span class="label">{unitName}</span>
						</div>
						<!-- svelte-ignore a11y_no_static_element_interactions -->
						<div
							class="ruler"
							bind:this={ruler}
							style:width="{axisWidth}px"
							onpointerdown={startNowDrag}
						>
							{#each rulerUnits as unit (unit)}
								<span
									class={['tick', { current: unit === nowUnit }]}
									style:left="{unit * unitWidth}px">{unit}</span
								>
							{/each}
							<div
								class="now-handle"
								style:left="{nowX(nowUnit, unitWidth)}px"
								role="slider"
								tabindex="0"
								aria-label={m.planner_now_line()}
								aria-valuemin={0}
								aria-valuemax={MAX_NOW}
								aria-valuenow={nowUnit}
								onkeydown={onNowKey}
							>
								{m.planner_now()}
							</div>
						</div>
					</div>

					{#if !rows.length && !sections.length}
						<div class="empty">
							<p>{m.planner_empty()}</p>
							<Button variant="primary" icon={Rows3} onclick={() => addRow()}
								>{m.planner_add_row()}</Button
							>
						</div>
					{/if}

					{#each groups as group (group.section?.id ?? 'root')}
						{#if group.section}
							{@const section = group.section}
							{@const collapsed = isCollapsed(section.id)}
							{@const rowIds = group.rows.map((row) => row.id)}
							{@const span = rowsSpan(tasks, rowIds)}
							{@const count = tasks.filter(
								(task) => task.row_id !== null && rowIds.includes(task.row_id)
							).length}
							<!-- svelte-ignore a11y_no_static_element_interactions -->
							<div
								class={[
									'line section-line',
									{
										'drop-into': rowTarget?.kind === 'section' && rowTarget.sectionId === section.id
									}
								]}
								ondragover={(event) => overSection(event, section.id)}
								ondrop={dropRow}
							>
								<div class="label-cell section-head">
									<button
										type="button"
										class="icon-button"
										aria-expanded={!collapsed}
										aria-label={collapsed
											? m.planner_expand_section()
											: m.planner_collapse_section()}
										onclick={() => toggleSection(section.id)}
									>
										<Icon
											icon={collapsed ? ChevronRight : ChevronDown}
											glyph={collapsed ? '+' : '−'}
										/>
									</button>
									{@render titleCell(
										'section',
										section.id,
										section.title,
										m.planner_section_title()
									)}
									<span class="count">{count}</span>
									<!-- Keeps the title field in edit mode while its actions are tapped (touch shows them only then). -->
									<!-- svelte-ignore a11y_no_static_element_interactions -->
									<span class="actions" onmousedown={(event) => event.preventDefault()}>
										<button
											type="button"
											class="icon-button"
											aria-label={m.planner_add_row_to({ title: section.title })}
											onclick={() => addRow(section.id)}
											><Icon icon={Plus} glyph="+" always /></button
										>
										<button
											type="button"
											class="icon-button"
											aria-label={m.planner_move_up({ title: section.title })}
											onclick={() => shiftSection(section, -1)}
											><Icon icon={ChevronUp} glyph="↑" always /></button
										>
										<button
											type="button"
											class="icon-button"
											aria-label={m.planner_move_down({ title: section.title })}
											onclick={() => shiftSection(section, 1)}
											><Icon icon={ChevronDown} glyph="↓" always /></button
										>
										<button
											type="button"
											class="icon-button danger"
											aria-label={m.planner_delete_section({ title: section.title })}
											title={m.planner_delete_section({ title: section.title })}
											onclick={() => graph.mutate(() => plannerApi.removeSection(section.id))}
											><Icon icon={X} glyph="✕" always /></button
										>
									</span>
								</div>
								<div class="track section-track" style:width="{axisWidth}px">
									{#if collapsed && span}
										<div
											class="summary"
											style:left="{span.start * unitWidth}px"
											style:width="{(span.end - span.start) * unitWidth - 4}px"
										>
											{m.planner_section_tasks({ count })}
										</div>
									{/if}
								</div>
							</div>
						{:else if rowDrag && !group.rows.length}
							<!-- svelte-ignore a11y_no_static_element_interactions -->
							<div
								class={['line root-drop', { 'drop-into': rowTarget?.kind === 'root' }]}
								ondragover={overRoot}
								ondrop={dropRow}
							></div>
						{/if}

						{#if !group.section || !isCollapsed(group.section.id)}
							{#each group.rows as row (row.id)}
								{@const rowTasks = tasksByRow.get(row.id) ?? []}
								<div
									class={[
										'line task-line',
										{
											'in-section': group.section !== null,
											'drop-before':
												rowTarget?.kind === 'row' && rowTarget.rowId === row.id && rowTarget.before,
											'drop-after':
												rowTarget?.kind === 'row' && rowTarget.rowId === row.id && !rowTarget.before
										}
									]}
								>
									<!-- svelte-ignore a11y_no_static_element_interactions -->
									<div
										class="label-cell row-label"
										data-row-id={row.id}
										ondragover={(event) => overRowLabel(event, row.id)}
										ondrop={dropRow}
									>
										<span
											class="grip"
											draggable="true"
											role="button"
											tabindex="-1"
											aria-label={m.planner_drag_row({ title: row.title })}
											ondragstart={(event) => {
												event.dataTransfer?.setData(ROW_DRAG_TYPE, row.id);
												if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
												rowDrag = row.id;
											}}
											ondragend={() => {
												rowDrag = null;
												rowTarget = null;
											}}><Icon icon={GripVertical} glyph="⠿" always /></span
										>
										{@render titleCell('row', row.id, row.title, m.planner_row_title())}
										<!-- Keeps the title field in edit mode while its actions are tapped (touch shows them only then). -->
										<!-- svelte-ignore a11y_no_static_element_interactions -->
										<span class="actions" onmousedown={(event) => event.preventDefault()}>
											<button
												type="button"
												class="icon-button"
												aria-label={m.planner_move_up({ title: row.title })}
												onclick={() => shiftRow(row, group.rows, -1)}
												><Icon icon={ChevronUp} glyph="↑" always /></button
											>
											<button
												type="button"
												class="icon-button"
												aria-label={m.planner_move_down({ title: row.title })}
												onclick={() => shiftRow(row, group.rows, 1)}
												><Icon icon={ChevronDown} glyph="↓" always /></button
											>
											<button
												type="button"
												class="icon-button danger"
												aria-label={m.planner_delete_row({ title: row.title })}
												title={m.planner_delete_row({ title: row.title })}
												onclick={() => graph.mutate(() => plannerApi.removeRow(row.id))}
												><Icon icon={X} glyph="✕" always /></button
											>
										</span>
									</div>
									<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
									<div
										class="track"
										data-row-id={row.id}
										style:width="{axisWidth}px"
										onclick={(event) => event.target === event.currentTarget && select([])}
										ondblclick={(event) => createAt(event, row.id)}
										ondragover={(event) => overTrack(event, row.id)}
										ondragleave={() => (dropGhost = null)}
										ondrop={(event) => dropOnTrack(event, row.id)}
									>
										{#each rowTasks as task (task.id)}
											{@const spot = spotOf(task)}
											{@const dragging = spot !== task}
											<PlannerTask
												{task}
												node={graph.nodeById.get(task.node_id)}
												color={taskColor(task, graph.nodeById.get(task.node_id))}
												status={shownStatus(spot)}
												left={spot.start_unit * unitWidth}
												width={spot.duration * unitWidth - 4}
												{dragging}
												invalid={dragging && !taskDrag?.valid}
												highlight={task.id === linkedTask}
												selected={selectedIds.includes(task.id)}
												ondragstart={(event, mode) => startTaskDrag(event, task, mode)}
												onactivate={(event) => {
													if (!selectWith(event, task)) openTask(task);
												}}
											/>
										{/each}
										{#if dropGhost?.rowId === row.id && incoming}
											<div
												class={['ghost', { invalid: !dropGhost.valid }]}
												style:left="{dropGhost.start * unitWidth}px"
												style:width="{incoming.duration * unitWidth - 4}px"
											></div>
										{/if}
									</div>
								</div>
							{/each}
						{/if}
					{/each}

					<div class="now-line" style:left="{LABEL_COLUMN + nowX(nowUnit, unitWidth)}px"></div>
					<!-- Covers the units under the title column down the whole sheet, so the
					     Now line slides under it; the sticky child needs a full-size parent. -->
					<div class="gutter" aria-hidden="true"><div class="gutter-panel"></div></div>
				</div>
			</div>
		{/if}

		<UnplacedTasks
			tasks={unplaced}
			highlight={linkedTask}
			onopen={openTask}
			oncreate={() => (dialog = { task: null, placement: null })}
			ondrag={(task) => {
				incoming = task;
				if (!task) dropGhost = null;
			}}
		/>
	</div>

	<div class="legend">
		<span><span class="swatch not-started"></span>{m.planner_legend_not_started()}</span>
		<span><span class="swatch in-progress"></span>{m.planner_legend_in_progress()}</span>
		<span><span class="swatch completed"></span>{m.planner_legend_completed()}</span>
		<span><span class="now-swatch"></span>{m.planner_now_line()}</span>
	</div>
</div>

{#if dialog}
	<TaskDialog
		task={dialog.task}
		placement={dialog.placement}
		{rows}
		onclose={() => (dialog = null)}
	/>
{/if}

{#if groupEditing}
	<GroupEditDialog tasks={selected} onclose={() => (groupEditing = false)} />
{/if}

{#snippet titleCell(kind: 'row' | 'section', id: string, title: string, label: string)}
	{#if editing === `${kind}:${id}`}
		<!-- svelte-ignore a11y_autofocus -->
		<input
			class="field title-edit"
			aria-label={label}
			maxlength="200"
			autofocus
			bind:value={draft}
			onblur={() => saveTitle(kind, id, title)}
			onkeydown={(event) => {
				if (event.key === 'Enter') event.currentTarget.blur();
				if (event.key === 'Escape') {
					event.stopPropagation();
					editing = null;
				}
			}}
		/>
	{:else}
		<button
			type="button"
			class={['title', kind]}
			{title}
			onclick={() => startEdit(`${kind}:${id}`, title)}>{title}</button
		>
	{/if}
{/snippet}

<style>
	.page {
		padding: var(--page-pad);
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.toolbar {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-wrap: wrap;
	}

	.divider {
		width: 1px;
		height: 24px;
		margin: 0 6px;
		background: var(--line);
	}

	.tool {
		min-width: 28px;
		height: 28px;
		padding: 0 10px;
		display: inline-flex;
		align-items: center;
		gap: 7px;
		border: var(--border-width-hair) solid var(--line);
		background: var(--surface);
		color: var(--ink);
		font: 700 12px/1 var(--font-mono);
	}

	.tool:hover {
		border-color: var(--ink);
	}

	.zoom {
		min-width: 92px;
		text-align: center;
		font: 600 11px/1 var(--font-mono);
		color: var(--ink-2);
	}

	.hint {
		margin-left: 8px;
		font: 600 11.5px/1.3 var(--font-display);
		color: var(--ink-2);
	}

	.selection {
		margin-left: 8px;
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 6px;
		font: 700 12px/1 var(--font-mono);
	}

	.workspace {
		display: flex;
		min-height: 300px;
		height: calc(100dvh - 230px);
		border: var(--border-width) solid var(--line);
		background: var(--surface);
	}

	.muted {
		flex: 1;
		padding: 24px;
		color: var(--ink-2);
	}

	/* Both axes scroll; the ruler and the title column stick. */
	.viewport {
		flex: 1;
		min-width: 0;
		position: relative;
		overflow: auto;
		overscroll-behavior: contain;
	}

	.sheet {
		position: relative;
		min-width: 100%;
		min-height: 100%;
	}

	.line {
		display: flex;
		border-bottom: var(--border-width-hair) solid var(--line);
	}

	.head {
		position: sticky;
		top: 0;
		z-index: 6;
		background: var(--surface-2);
	}

	.label-cell {
		position: sticky;
		left: 0;
		z-index: 5;
		width: var(--label-column);
		flex: none;
		display: flex;
		align-items: center;
		gap: 6px;
		padding: 0 10px;
		background: var(--surface);
		border-right: var(--border-width) solid var(--frame);
	}

	.corner {
		z-index: 7;
		background: var(--surface-2);
	}

	.ruler {
		position: relative;
		flex: none;
		height: 40px;
		cursor: col-resize;
		touch-action: none;
	}

	.tick {
		position: absolute;
		top: 0;
		height: 100%;
		padding: 8px 0 0 4px;
		border-left: var(--border-width-hair) solid var(--line);
		font: 500 10px/1 var(--font-mono);
		color: var(--ink-2);
		pointer-events: none;
	}

	.tick.current {
		color: var(--ink);
		font-weight: 700;
	}

	.now-handle {
		position: absolute;
		bottom: 3px;
		transform: translateX(-50%);
		padding: 3px 6px;
		background: var(--now-line);
		color: var(--note-ink);
		font: 700 9px/1 var(--font-mono);
		letter-spacing: 0.1em;
		text-transform: uppercase;
		white-space: nowrap;
		cursor: grab;
	}

	.now-handle:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}

	.now-line {
		position: absolute;
		top: 40px;
		bottom: 0;
		width: 2px;
		margin-left: -1px;
		background: var(--now-line);
		z-index: 3;
		pointer-events: none;
	}

	/* Above the Now line (3), below the title cells (5). */
	.gutter {
		position: absolute;
		inset: 0;
		z-index: 4;
		pointer-events: none;
	}

	.gutter-panel {
		position: sticky;
		left: 0;
		width: var(--label-column);
		height: 100%;
		background: var(--surface);
		border-right: var(--border-width) solid var(--frame);
	}

	/* One faint line per unit, a stronger one every 5. */
	.track {
		position: relative;
		flex: none;
		height: 64px;
		background-image:
			repeating-linear-gradient(90deg, var(--line) 0 1px, transparent 1px calc(5 * var(--unit))),
			repeating-linear-gradient(90deg, var(--surface-2) 0 1px, transparent 1px var(--unit));
	}

	.section-line {
		background: var(--surface-2);
	}

	.section-line .label-cell {
		background: var(--surface-2);
		border-left: 3px solid var(--ink-2);
	}

	.section-track {
		height: 40px;
		background-image: none;
	}

	.summary {
		position: absolute;
		top: 9px;
		bottom: 9px;
		margin-left: 2px;
		padding: 0 8px;
		display: flex;
		align-items: center;
		background: repeating-linear-gradient(135deg, var(--chip) 0 6px, var(--surface) 6px 12px);
		border: var(--border-width-hair) solid var(--ink-2);
		font: 600 10px/1 var(--font-mono);
		color: var(--ink-2);
		white-space: nowrap;
		overflow: hidden;
	}

	/* Rows inside a section hang off its bracket. */
	.in-section .label-cell {
		border-left: 3px solid var(--ink-2);
		padding-left: 16px;
	}

	.drop-before {
		box-shadow: inset 0 2px 0 var(--accent);
	}

	.drop-after {
		box-shadow: inset 0 -2px 0 var(--accent);
	}

	.drop-into {
		box-shadow: inset 0 0 0 2px var(--accent);
	}

	.root-drop {
		height: 18px;
	}

	.grip {
		display: inline-flex;
		color: var(--ink-2);
		cursor: grab;
	}

	.title {
		flex: 1;
		min-width: 0;
		border: none;
		background: none;
		padding: 2px 0;
		text-align: left;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		color: var(--ink);
		font: 700 13px/1.2 var(--font-display);
	}

	.title.section {
		font: 700 11px/1 var(--font-mono);
		letter-spacing: 0.1em;
		text-transform: uppercase;
	}

	.title:hover {
		color: var(--accent);
	}

	.title-edit {
		flex: 1;
		min-width: 0;
		padding: 4px 6px;
	}

	.count {
		font: 600 10px/1 var(--font-mono);
		color: var(--ink-2);
	}

	/* Overlaid on hover, so titles get the full column the rest of the time. */
	.actions {
		position: absolute;
		top: 50%;
		right: 6px;
		transform: translateY(-50%);
		display: flex;
		gap: 1px;
		padding: 2px;
		background: inherit;
		opacity: 0;
		pointer-events: none;
	}

	.actions:focus-within {
		opacity: 1;
		pointer-events: auto;
	}

	/* Hover only where it is real: a tap's sticky hover would put the actions under the finger. */
	@media (hover: hover) {
		.label-cell:hover .actions {
			opacity: 1;
			pointer-events: auto;
		}
	}

	.icon-button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 22px;
		height: 22px;
		padding: 0;
		border: none;
		background: none;
		color: var(--ink-2);
	}

	.icon-button:hover {
		color: var(--ink);
		background: var(--chip);
	}

	.icon-button.danger:hover {
		color: var(--warn);
	}

	.ghost {
		position: absolute;
		top: 8px;
		bottom: 8px;
		margin-left: 2px;
		border: var(--border-width) dashed var(--accent);
		background: var(--selection-tint);
		pointer-events: none;
	}

	.ghost.invalid {
		border-color: var(--warn);
		background: var(--warn-tint);
	}

	.empty {
		position: sticky;
		left: 0;
		z-index: 5;
		width: fit-content;
		padding: 28px 18px;
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 12px;
		color: var(--ink-2);
	}

	.empty p {
		margin: 0;
	}

	.legend {
		display: flex;
		align-items: center;
		gap: 14px;
		flex-wrap: wrap;
		font: 600 11.5px/1 var(--font-display);
		color: var(--ink-2);
	}

	.legend > span {
		display: flex;
		align-items: center;
		gap: 7px;
	}

	.swatch {
		width: 18px;
		height: 10px;
		display: inline-block;
		border: var(--border-width) solid var(--accent);
		border-left-width: 4px;
	}

	.swatch.in-progress {
		background: var(--accent);
	}

	.swatch.completed {
		border-style: dashed;
		border-left-style: solid;
		background: color-mix(in srgb, var(--accent) 14%, var(--surface));
	}

	.now-swatch {
		width: 3px;
		height: 14px;
		display: inline-block;
		background: var(--now-line);
	}

	@media (max-width: 900px) {
		.hint {
			display: none;
		}
	}

	/* No hover on touch: a row's actions show while its title is being edited. */
	@media (hover: none) {
		/* While a title is being edited its actions sit below the field, not over it:
		   the column is narrow on phones. */
		.label-cell:has(.title-edit) {
			flex-wrap: wrap;
			align-content: center;
			padding-block: 6px;
		}

		.label-cell:has(.title-edit) .actions {
			position: static;
			transform: none;
			opacity: 1;
			pointer-events: auto;
		}

		.actions :global(.icon-button) {
			min-width: 30px;
			min-height: 30px;
			justify-content: center;
		}
	}

	@media (max-width: 700px) {
		.page {
			padding: 12px;
			gap: 10px;
		}

		/* One swipeable row instead of three wrapped ones. */
		.toolbar {
			flex-wrap: nowrap;
			overflow-x: auto;
			scrollbar-width: none;
			margin: 0 -12px;
			padding: 0 12px;
		}

		.toolbar > :global(*) {
			flex: none;
		}

		.tool {
			min-width: 40px;
			height: 40px;
		}

		.zoom {
			min-width: 0;
		}

		.workspace {
			position: relative;
			height: calc(100dvh - 250px);
		}
	}
</style>
