import { m } from '$lib/paraglide/messages';
import { accentColor } from './display';
import type { NodeResponse } from '$lib/types/NodeResponse';
import type { PlannerRowResponse } from '$lib/types/PlannerRowResponse';
import type { PlannerSectionResponse } from '$lib/types/PlannerSectionResponse';
import type { TaskResponse } from '$lib/types/TaskResponse';
import type { TaskStatus } from '$lib/types/TaskStatus';

/** Chart zoom bounds, in pixels per unit. */
export const MIN_UNIT_WIDTH = 16;
export const MAX_UNIT_WIDTH = 160;
/** Empty units always shown past the last task. */
const EXTENT_PADDING = 8;
const MIN_EXTENT = 24;

export type PlacedTask = TaskResponse & { row_id: string; start_unit: number };

export const isPlaced = (task: TaskResponse): task is PlacedTask =>
	task.row_id !== null && task.start_unit !== null;

export const taskEnd = (task: PlacedTask) => task.start_unit + task.duration;

/** A task's color: its own, else its node's accent. */
export function taskColor(task: TaskResponse, node: NodeResponse | undefined): string {
	return task.color ?? (node ? accentColor(node) : 'var(--ink-3)');
}

/** The status the Now line gives a placed task (mirrors the backend's auto status). */
export function taskStatusAt(nowUnit: number, task: PlacedTask): TaskStatus {
	if (taskEnd(task) <= nowUnit) return 'completed';
	if (task.start_unit <= nowUnit) return 'in_progress';
	return 'not_started';
}

/** The unit under an x offset on the chart. */
export const unitAt = (x: number, unitWidth: number) => Math.max(0, Math.floor(x / unitWidth));

/** The Now line sits in the middle of its unit. */
export const nowX = (nowUnit: number, unitWidth: number) => (nowUnit + 0.5) * unitWidth;

/** Whether `start .. start + duration` is free in a row (ignoring the tasks being moved). */
export function fitsInRow(
	tasks: TaskResponse[],
	rowId: string,
	start: number,
	duration: number,
	ignoreIds: string[] = []
): boolean {
	if (start < 0) return false;
	return !tasks.some(
		(task) =>
			isPlaced(task) &&
			task.row_id === rowId &&
			!ignoreIds.includes(task.id) &&
			task.start_unit < start + duration &&
			taskEnd(task) > start
	);
}

/** The tasks touching the block of rows and units spanned by two tasks (Shift-click range). */
export function tasksBetween(
	tasks: PlacedTask[],
	rowIds: string[],
	anchor: PlacedTask,
	target: PlacedTask
): PlacedTask[] {
	const anchorRow = rowIds.indexOf(anchor.row_id);
	const targetRow = rowIds.indexOf(target.row_id);
	const inside = rowIds.slice(Math.min(anchorRow, targetRow), Math.max(anchorRow, targetRow) + 1);
	const start = Math.min(anchor.start_unit, target.start_unit);
	const end = Math.max(taskEnd(anchor), taskEnd(target));
	return tasks.filter(
		(task) => inside.includes(task.row_id) && task.start_unit < end && taskEnd(task) > start
	);
}

/** Moves tasks as one block, stopped at unit 0 and at the first and last of `rowIds`. */
export function shiftTasks(
	group: PlacedTask[],
	rowIds: string[],
	rowDelta: number,
	unitDelta: number
): PlacedTask[] {
	const indexes = group.map((task) => rowIds.indexOf(task.row_id));
	const units = Math.max(unitDelta, -Math.min(...group.map((task) => task.start_unit)));
	const down = Math.min(rowDelta, rowIds.length - 1 - Math.max(...indexes));
	const steps = Math.max(down, -Math.min(...indexes));
	return group.map((task, index) => ({
		...task,
		row_id: rowIds[indexes[index] + steps],
		start_unit: task.start_unit + units
	}));
}

/** The first unit after a row's last task (0 for an empty row). */
export function nextFreeStart(tasks: TaskResponse[], rowId: string): number {
	return tasks
		.filter(isPlaced)
		.filter((task) => task.row_id === rowId)
		.reduce((end, task) => Math.max(end, taskEnd(task)), 0);
}

/** How many units the chart spans: past the last task and the Now line, with padding. */
export function chartExtent(tasks: TaskResponse[], nowUnit: number): number {
	const lastEnd = tasks.filter(isPlaced).reduce((end, task) => Math.max(end, taskEnd(task)), 0);
	return Math.max(MIN_EXTENT, lastEnd + EXTENT_PADDING, nowUnit + EXTENT_PADDING);
}

/** First and last unit covered by the given rows' tasks, or null if they hold none. */
export function rowsSpan(
	tasks: TaskResponse[],
	rowIds: string[]
): { start: number; end: number } | null {
	const inside = tasks.filter(isPlaced).filter((task) => rowIds.includes(task.row_id));
	if (!inside.length) return null;
	return {
		start: Math.min(...inside.map((task) => task.start_unit)),
		end: Math.max(...inside.map(taskEnd))
	};
}

export type PlannerGroup = {
	/** Null for the root-level rows, which always come first. */
	section: PlannerSectionResponse | null;
	rows: PlannerRowResponse[];
};

/** Root rows first, then each section with its rows, all by position. */
export function plannerGroups(
	sections: PlannerSectionResponse[],
	rows: PlannerRowResponse[]
): PlannerGroup[] {
	const byPosition = <T extends { position: number }>(items: T[]) =>
		[...items].sort((left, right) => left.position - right.position);
	const ordered = byPosition(rows);
	return [
		{ section: null, rows: ordered.filter((row) => row.section_id === null) },
		...byPosition(sections).map((section) => ({
			section,
			rows: ordered.filter((row) => row.section_id === section.id)
		}))
	];
}

/** "Row 3" / "Section 2": one past the highest number already used with that prefix. */
export function nextDefaultTitle(titles: string[], prefix: string): string {
	const pattern = new RegExp(`^${prefix.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')} (\\d+)$`);
	const highest = titles.reduce((max, title) => {
		const match = pattern.exec(title);
		return match ? Math.max(max, Number(match[1])) : max;
	}, 0);
	return `${prefix} ${Math.max(highest, titles.length) + 1}`;
}

/** Plural unit name for durations: the user's label, else the generic word. */
export const unitLabel = (label: string) => label.trim() || m.planner_units();
