import { describe, expect, it } from 'vitest';
import {
	canPoke,
	combineDateTime,
	accentColor,
	displayToIsoDate,
	fromDateInput,
	incrementedProgress,
	isoDateToDisplay,
	kindChangeLosses,
	isIdea,
	borderStyle,
	notesExcerpt,
	progressText,
	relativeDays,
	requirementsOf,
	shortDate,
	toDateInput,
	toTimeInput
} from './display';
import { makeEdge, makeNode } from './fixtures';

describe('display helpers', () => {
	it('treats every idea-kind node as an idea, and nothing else', () => {
		expect(isIdea(makeNode({ kind: 'idea', status: null, focus: null }))).toBe(true);
		expect(isIdea(makeNode({ kind: 'project', status: 'idea' }))).toBe(false);
	});

	it('picks the border line from the kind, with paused as the one override', () => {
		expect(borderStyle(makeNode({ kind: 'project', status: 'queued' })).line).toBe('solid');
		expect(borderStyle(makeNode({ kind: 'study' })).line).toBe('solid');
		expect(borderStyle(makeNode({ kind: 'idea', status: 'queued' })).line).toBe('dashed');
		expect(borderStyle(makeNode({ kind: 'path' })).line).toBe('dashed');
		expect(borderStyle(makeNode({ kind: 'idea', status: 'paused' })).line).toBe('dotted');
	});

	it('colours the border by status', () => {
		expect(borderStyle(makeNode({ blocked: true })).tone).toBe('warn');
		expect(borderStyle(makeNode({ status: 'done', blocked: true })).tone).toBe('ok');
		expect(borderStyle(makeNode({ archived: true })).tone).toBe('faded');
		expect(borderStyle(makeNode({ kind: 'idea', status: null })).tone).toBe('faded');
		expect(borderStyle(makeNode({ status: 'idea' })).tone).toBe('muted');
		expect(borderStyle(makeNode({ status: 'queued' })).tone).toBe('muted');
		expect(borderStyle(makeNode({ status: 'paused' })).tone).toBe('frame');
		expect(borderStyle(makeNode({ status: 'active' })).tone).toBe('frame');
	});

	it('pokes only open, non-path nodes', () => {
		expect(canPoke(makeNode({ status: 'queued' }))).toBe(true);
		expect(canPoke(makeNode({ status: 'done' }))).toBe(false);
		expect(canPoke(makeNode({ kind: 'path', status: 'active' }))).toBe(false);
		expect(canPoke(makeNode({ kind: 'idea', status: null, focus: null }))).toBe(false);
	});

	it('uses the node color, falling back to the kind default', () => {
		expect(accentColor(makeNode({ color: '#123456' }))).toBe('#123456');
		expect(accentColor(makeNode({ kind: 'study' }))).toBe('var(--node-course)');
		expect(accentColor(makeNode({ kind: 'path' }))).toBe('var(--node-path)');
	});

	it('flags requirements met only when the target is done', () => {
		const renderer = makeNode({ id: 'renderer' });
		const course = makeNode({ id: 'course', status: 'active' });
		const math = makeNode({ id: 'math', status: 'done' });
		const byId = new Map([renderer, course, math].map((node) => [node.id, node]));
		const edges = [
			makeEdge('renderer', 'course', 'requires'),
			makeEdge('renderer', 'math', 'requires'),
			makeEdge('renderer', 'math', 'related')
		];

		expect(requirementsOf('renderer', edges, byId).map(({ node, met }) => [node.id, met])).toEqual([
			['course', false],
			['math', true]
		]);
	});

	it('takes progress from the one source each kind has', () => {
		const children = { container_progress: { done: 1, total: 2 } };
		const checklist = { checklist_progress: { done: 3, total: 5 } };
		const tracked = { progress_current: 15, progress_total: 30 };
		const everything = { ...children, ...checklist, ...tracked };
		expect(progressText(makeNode({ kind: 'study', ...everything }))).toBe('15 / 30');
		expect(progressText(makeNode({ kind: 'study', ...tracked, progress_unit: 'videos' }))).toBe(
			'15 / 30 videos'
		);
		expect(progressText(makeNode({ kind: 'project', ...everything }))).toBe('3 / 5 tasks');
		expect(progressText(makeNode({ kind: 'path', ...everything }))).toBe('1 / 2 done');
		const overall = { path_progress: { done: 15, total: 20 } };
		expect(progressText(makeNode({ kind: 'path', ...everything, ...overall }))).toBe(
			'15 / 20 · 1 / 2 done'
		);
		expect(progressText(makeNode({ kind: 'idea', ...everything }))).toBeNull();
	});

	it('lists what a kind change would drop', () => {
		const study = makeNode({ kind: 'study', progress_current: 2, progress_total: 9 });
		expect(kindChangeLosses(study, 'study')).toEqual([]);
		expect(kindChangeLosses(study, 'project')).toEqual(['the progress counter (2 / 9)']);
		const project = makeNode({ kind: 'project', checklist_progress: { done: 0, total: 3 } });
		expect(kindChangeLosses(project, 'idea')).toEqual([
			'3 checklist item(s)',
			'its status and focus tier'
		]);
		// Tasks survive project <-> study, not a move to idea or path.
		const planned = makeNode({ kind: 'study', task_progress: { done: 1, total: 2 } });
		expect(kindChangeLosses(planned, 'project')).toEqual([]);
		expect(kindChangeLosses(planned, 'path')).toEqual(['2 planner task(s)']);
	});

	it('bumps tracked progress by one, never past the total', () => {
		expect(incrementedProgress(makeNode({ progress_current: 3, progress_total: 5 }))).toBe(4);
		expect(incrementedProgress(makeNode({ progress_current: 5, progress_total: 5 }))).toBeNull();
		expect(incrementedProgress(makeNode())).toBeNull();
	});

	it('formats relative days', () => {
		const now = Date.parse('2026-09-10T12:00:00Z');
		expect(relativeDays('2026-09-10T08:00:00Z', now)).toBe('today');
		expect(relativeDays('2026-09-05T12:00:00Z', now)).toBe('5d ago');
	});

	it('formats short dates, adding the year outside the current one', () => {
		const now = new Date('2026-09-10T12:00:00');
		expect(shortDate('2026-09-02T12:00:00', now)).toBe('Sep 2');
		expect(shortDate('2025-07-02T12:00:00', now)).toBe('Jul 2, 2025');
	});

	it('round-trips dates through date inputs in local time', () => {
		expect(toDateInput(null)).toBe('');
		expect(fromDateInput('')).toBeNull();
		expect(toDateInput(fromDateInput('2026-09-02'))).toBe('2026-09-02');
		expect(toDateInput(new Date('2026-09-02T23:30:00').toISOString())).toBe('2026-09-02');
	});

	it('combines a date and a 24h time in local time', () => {
		const iso = combineDateTime('2026-09-02', '14:30');
		expect(toDateInput(iso)).toBe('2026-09-02');
		expect(toTimeInput(iso as string)).toBe('14:30');
		expect(toTimeInput(combineDateTime('2026-09-02', '9:05') as string)).toBe('09:05');
		expect(combineDateTime('2026-09-02', '24:00')).toBeNull();
		expect(combineDateTime('2026-09-02', '12:60')).toBeNull();
		expect(combineDateTime('2026-09-02', 'noon')).toBeNull();
		expect(combineDateTime('', '12:00')).toBeNull();
	});

	it('shows and parses dates as dd.mm.yyyy', () => {
		expect(isoDateToDisplay('2026-09-02')).toBe('02.09.2026');
		expect(isoDateToDisplay('')).toBe('');
		expect(displayToIsoDate('02.09.2026')).toBe('2026-09-02');
		expect(displayToIsoDate('2/9/2026')).toBe('2026-09-02');
		expect(displayToIsoDate(' 02-09-2026 ')).toBe('2026-09-02');
		expect(displayToIsoDate('')).toBe('');
		expect(displayToIsoDate('31.02.2026')).toBeNull();
		expect(displayToIsoDate('09.2026')).toBeNull();
		expect(displayToIsoDate('02.09.26')).toBeNull();
	});

	it('takes the first prose line of the notes as the excerpt', () => {
		expect(notesExcerpt('# Plan\n\nA **from-scratch** renderer.\nMore')).toBe(
			'A from-scratch renderer.'
		);
		expect(notesExcerpt(null)).toBe('');
		expect(notesExcerpt('# Plan\nOne.\n\n- two\nthree', 2)).toBe('One. two');
	});
});
