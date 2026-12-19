import { describe, expect, it } from 'vitest';
import type { PokeResponse } from '$lib/types/PokeResponse';
import { endsPerThread, surfaces, weave } from './cloth';
import { makeNode, makePeriod } from './fixtures';
import { startOfDay } from './timeline';

const now = new Date('2026-09-23T12:00:00').getTime();
const iso = (localTime: string) => new Date(localTime).toISOString();
const poke = (nodeId: string, localTime: string): PokeResponse => ({
	id: `${nodeId}-${localTime}`,
	node_id: nodeId,
	poked_at: iso(localTime)
});

describe('weave', () => {
	it('counts pokes per local day, newest day first', () => {
		const cloth = weave(
			[makeNode({ id: 'a' })],
			[
				poke('a', '2026-09-23T00:01:00'),
				poke('a', '2026-09-21T23:59:00'),
				poke('a', '2026-09-21T08:00:00')
			],
			[],
			'season',
			now
		);
		expect(cloth.days[0]).toBe(new Date('2026-09-23T00:00:00').getTime());
		expect(cloth.threads[0].pokes.slice(0, 4)).toEqual([1, 0, 2, 0]);
	});

	it('marks every day a period touches, up to today while it is open', () => {
		const cloth = weave(
			[makeNode({ id: 'a' })],
			[],
			[
				makePeriod({ node_id: 'a', started_at: iso('2026-09-22T18:00:00') }),
				makePeriod({
					node_id: 'a',
					started_at: iso('2026-09-18T10:00:00'),
					ended_at: iso('2026-09-19T10:00:00')
				})
			],
			'season',
			now
		);
		expect(cloth.threads[0].active.slice(0, 7)).toEqual([
			true,
			true,
			false,
			false,
			true,
			true,
			false
		]);
	});

	it('orders threads by first activity and drops nodes idle in the range', () => {
		const nodes = ['new', 'idle', 'old', 'ancient'].map((id) => makeNode({ id }));
		const pokes = [
			poke('new', '2026-09-20T10:00:00'),
			poke('old', '2026-08-01T10:00:00'),
			poke('ancient', '2024-01-01T10:00:00')
		];
		const ids = (range: 'season' | 'all') =>
			weave(nodes, pokes, [], range, now).threads.map((thread) => thread.node.id);
		expect(ids('season')).toEqual(['old', 'new']);
		expect(ids('all')).toEqual(['ancient', 'old', 'new']);
	});

	it('ignores activity of nodes that were filtered out', () => {
		const cloth = weave(
			[makeNode({ id: 'a' })],
			[poke('a', '2026-09-20T10:00:00'), poke('hidden', '2020-01-01T10:00:00')],
			[makePeriod({ node_id: 'hidden', started_at: '2020-01-01T00:00:00Z' })],
			'all',
			now
		);
		expect(cloth.threads).toHaveLength(1);
		expect(cloth.days).toHaveLength(28);
	});

	it('covers the range asked for, but not days before the first activity', () => {
		const length = (range: 'season' | 'year' | 'all', first: string) =>
			weave([makeNode({ id: 'a' })], [poke('a', first)], [], range, now).days.length;
		expect(length('season', '2020-01-01T10:00:00')).toBe(91);
		expect(length('year', '2020-01-01T10:00:00')).toBe(365);
		expect(length('year', '2026-08-01T10:00:00')).toBe(54);
	});

	it('keeps rows on local midnights across clock changes', () => {
		const { days } = weave(
			[makeNode({ id: 'a' })],
			[poke('a', '2025-01-01T10:00:00')],
			[],
			'year',
			now
		);
		expect(days).toEqual(days.map(startOfDay));
		expect(new Set(days).size).toBe(365);
	});

	it('finds the finishing day of done nodes only', () => {
		const completed_at = iso('2026-09-20T10:00:00');
		const pokes = [poke('a', '2026-09-20T09:00:00')];
		const doneDay = (status: 'done' | 'active') =>
			weave([makeNode({ id: 'a', status, completed_at })], pokes, [], 'season', now).threads[0]
				.doneDay;
		expect(doneDay('done')).toBe(3);
		expect(doneDay('active')).toBe(-1);
	});
});

describe('surfaces', () => {
	const share = (kind: 'project' | 'study' | 'idea', pokes: number, active = false) => {
		let up = 0;
		for (let end = 0; end < 16; end++)
			for (let pick = 0; pick < 16; pick++)
				up += Number(surfaces(kind, pokes, active, end, 16, pick));
		return up / 256;
	};

	it('shows more color the more a day was worked', () => {
		for (const kind of ['project', 'study', 'idea'] as const) {
			expect(share(kind, 0)).toBe(0);
			expect(share(kind, 0, true)).toBe(0.25);
			expect(share(kind, 1)).toBeGreaterThan(0.25);
			expect(share(kind, 2)).toBe(1);
		}
	});

	it('mirrors a study around the middle of its thread', () => {
		for (let end = 0; end < 8; end++)
			expect(surfaces('study', 1, true, end, 16, 3)).toBe(
				surfaces('study', 1, true, 15 - end, 16, 3)
			);
	});
});

describe('endsPerThread', () => {
	it('fills the width with an even count, within limits', () => {
		expect(endsPerThread(900, 20, 3)).toBe(14);
		expect(endsPerThread(900, 1, 3)).toBe(32);
		expect(endsPerThread(300, 100, 3)).toBe(8);
	});
});
