import { describe, expect, it } from 'vitest';
import { makeTask } from './fixtures';
import {
	chartExtent,
	fitsInRow,
	isPlaced,
	nextDefaultTitle,
	nextFreeStart,
	nowX,
	plannerGroups,
	rowsSpan,
	shiftTasks,
	tasksBetween,
	taskStatusAt,
	unitAt,
	type PlacedTask
} from './planner';

const placed = (id: string, row: string, start: number, duration: number) =>
	makeTask({ id, row_id: row, start_unit: start, duration }) as PlacedTask;

describe('taskStatusAt', () => {
	const task = placed('a', 'r', 0, 5);
	it('is in progress while the line is inside the task', () => {
		expect(taskStatusAt(0, task)).toBe('in_progress');
		expect(taskStatusAt(4, task)).toBe('in_progress');
	});
	it('is completed once the line passes its end', () => {
		expect(taskStatusAt(5, task)).toBe('completed');
	});
	it('is not started before the line reaches it', () => {
		expect(taskStatusAt(1, placed('b', 'r', 2, 1))).toBe('not_started');
	});
});

describe('units and the Now line', () => {
	it('snaps x offsets to whole units, never below 0', () => {
		expect(unitAt(95, 48)).toBe(1);
		expect(unitAt(96, 48)).toBe(2);
		expect(unitAt(-10, 48)).toBe(0);
	});
	it('draws the Now line in the middle of its unit', () => {
		expect(nowX(0, 40)).toBe(20);
		expect(nowX(2, 40)).toBe(100);
	});
});

describe('row placement', () => {
	const tasks = [placed('a', 'r', 0, 4), placed('b', 'r', 6, 2), placed('c', 'other', 0, 9)];
	it('rejects overlaps but allows back-to-back tasks', () => {
		expect(fitsInRow(tasks, 'r', 3, 2)).toBe(false);
		expect(fitsInRow(tasks, 'r', 4, 2)).toBe(true);
		expect(fitsInRow(tasks, 'r', 4, 3)).toBe(false);
		expect(fitsInRow(tasks, 'r', -1, 1)).toBe(false);
	});
	it('ignores the task being moved', () => {
		expect(fitsInRow(tasks, 'r', 1, 4, ['a'])).toBe(true);
	});
	it('appends after the last task of a row', () => {
		expect(nextFreeStart(tasks, 'r')).toBe(8);
		expect(nextFreeStart(tasks, 'empty')).toBe(0);
	});
	it('spans the given rows', () => {
		expect(rowsSpan(tasks, ['r'])).toEqual({ start: 0, end: 8 });
		expect(rowsSpan(tasks, ['empty'])).toBeNull();
	});
	it('extends the chart past the last task and the line', () => {
		expect(chartExtent([], 0)).toBe(24);
		expect(chartExtent(tasks, 0)).toBe(24);
		expect(chartExtent([placed('x', 'r', 30, 2)], 0)).toBe(40);
		expect(chartExtent([], 50)).toBe(58);
	});
	it('tells placed from unplaced tasks', () => {
		expect(isPlaced(makeTask())).toBe(false);
		expect(isPlaced(tasks[0])).toBe(true);
	});
});

describe('plannerGroups', () => {
	it('puts root rows first, then sections with their rows, by position', () => {
		const sections = [
			{ id: 's2', title: 'B', position: 1 },
			{ id: 's1', title: 'A', position: 0 }
		];
		const rows = [
			{ id: 'r3', section_id: 's1', title: 'x', position: 0 },
			{ id: 'r2', section_id: null, title: 'y', position: 1 },
			{ id: 'r1', section_id: null, title: 'z', position: 0 }
		];
		const groups = plannerGroups(sections, rows);
		expect(groups.map((group) => group.section?.id ?? null)).toEqual([null, 's1', 's2']);
		expect(groups[0].rows.map((row) => row.id)).toEqual(['r1', 'r2']);
		expect(groups[1].rows.map((row) => row.id)).toEqual(['r3']);
		expect(groups[2].rows).toEqual([]);
	});
});

describe('nextDefaultTitle', () => {
	it('numbers past the highest and the count', () => {
		expect(nextDefaultTitle([], 'Row')).toBe('Row 1');
		expect(nextDefaultTitle(['Row 1', 'Row 4'], 'Row')).toBe('Row 5');
		expect(nextDefaultTitle(['Main', 'Side'], 'Row')).toBe('Row 3');
	});
});

describe('tasksBetween', () => {
	const rowIds = ['r1', 'r2', 'r3'];
	const first = placed('first', 'r1', 2, 2);
	const last = placed('last', 'r2', 6, 2);
	const tasks = [
		first,
		last,
		placed('early', 'r1', 0, 2),
		placed('reaching in', 'r2', 0, 3),
		placed('late', 'r1', 8, 1),
		placed('other row', 'r3', 4, 1)
	];
	const ids = (found: PlacedTask[]) => found.map((task) => task.id);

	it('takes every task touching the block, in either direction', () => {
		const expected = ['first', 'last', 'reaching in'];
		expect(ids(tasksBetween(tasks, rowIds, first, last))).toEqual(expected);
		expect(ids(tasksBetween(tasks, rowIds, last, first))).toEqual(expected);
	});
	it('is just the task itself when both ends are the same', () => {
		expect(ids(tasksBetween(tasks, rowIds, first, first))).toEqual(['first']);
	});
});

describe('shiftTasks', () => {
	const rowIds = ['r1', 'r2', 'r3'];
	const group = [placed('a', 'r1', 2, 2), placed('b', 'r2', 5, 1)];
	const spots = (moved: PlacedTask[]) => moved.map((task) => [task.row_id, task.start_unit]);

	it('moves every task by the same rows and units', () => {
		expect(spots(shiftTasks(group, rowIds, 1, 3))).toEqual([
			['r2', 5],
			['r3', 8]
		]);
	});
	it('keeps its shape at the edges of the chart', () => {
		expect(spots(shiftTasks(group, rowIds, 5, -9))).toEqual([
			['r2', 0],
			['r3', 3]
		]);
		expect(spots(shiftTasks(group, rowIds, -2, 0))).toEqual([
			['r1', 2],
			['r2', 5]
		]);
	});
});
