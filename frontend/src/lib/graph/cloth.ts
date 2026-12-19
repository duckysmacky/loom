import type { ActivePeriodResponse } from '$lib/types/ActivePeriodResponse';
import type { NodeKind } from '$lib/types/NodeKind';
import type { NodeResponse } from '$lib/types/NodeResponse';
import type { PokeResponse } from '$lib/types/PokeResponse';
import { startOfDay } from './timeline';

export type ClothRange = 'season' | 'year' | 'all';

/** Horizontal threads woven per day. */
export const PICKS_PER_DAY = 2;

// shortcut: "all" stops at ten years, page it if a longer cloth outgrows one canvas.
const RANGE_DAYS: Record<ClothRange, number> = { season: 91, year: 365, all: 3650 };
/** A young graph still gets a piece of cloth, not a strip. */
const MIN_DAYS = 28;

const MIN_ENDS = 8;
const MAX_ENDS = 32;

/** One node's warp thread. Arrays are per day, indexed like `Cloth.days`. */
export type Thread = {
	node: NodeResponse;
	pokes: number[];
	active: boolean[];
	/** Index of the day the node was finished, -1 if it isn't or it's out of range. */
	doneDay: number;
};

/** `days` are local midnights, newest first - the row being woven is on top. */
export type Cloth = { days: number[]; threads: Thread[] };

function daysBack(from: number, count: number): number {
	const date = new Date(from);
	date.setDate(date.getDate() - count);
	// Some zones change clocks at midnight, so a day can start at 01:00.
	return startOfDay(date.getTime());
}

/**
 * Lays pokes and active periods out as warp threads over days. Threads run
 * from the longest-known node to the newest; nodes with nothing to show in
 * the range are left out.
 */
export function weave(
	nodes: NodeResponse[],
	pokes: PokeResponse[],
	periods: ActivePeriodResponse[],
	range: ClothRange,
	now = Date.now()
): Cloth {
	const firstSeen = new Map<string, number>(nodes.map((node) => [node.id, Infinity]));
	const see = (nodeId: string, iso: string) => {
		const seen = firstSeen.get(nodeId);
		if (seen !== undefined) firstSeen.set(nodeId, Math.min(seen, Date.parse(iso)));
	};
	for (const poke of pokes) see(poke.node_id, poke.poked_at);
	for (const period of periods) see(period.node_id, period.started_at);

	const today = startOfDay(now);
	const earliest = Math.min(today, ...firstSeen.values());
	const days: number[] = [];
	for (
		let day = today;
		days.length < RANGE_DAYS[range] && (day >= startOfDay(earliest) || days.length < MIN_DAYS);
		day = daysBack(day, 1)
	) {
		days.push(day);
	}
	const rowOf = new Map(days.map((day, row) => [day, row]));

	const threads = new Map<string, Thread>(
		nodes.map((node) => [
			node.id,
			{
				node,
				pokes: days.map(() => 0),
				active: days.map(() => false),
				doneDay:
					node.status === 'done' && node.completed_at
						? (rowOf.get(startOfDay(Date.parse(node.completed_at))) ?? -1)
						: -1
			}
		])
	);
	for (const poke of pokes) {
		const row = rowOf.get(startOfDay(Date.parse(poke.poked_at)));
		const thread = threads.get(poke.node_id);
		if (thread && row !== undefined) thread.pokes[row]++;
	}
	for (const period of periods) {
		const thread = threads.get(period.node_id);
		if (!thread) continue;
		const start = Date.parse(period.started_at);
		const end = period.ended_at ? Date.parse(period.ended_at) : now;
		days.forEach((day, row) => {
			const nextDay = days[row - 1] ?? daysBack(day, -1);
			if (start < nextDay && end >= day) thread.active[row] = true;
		});
	}

	return {
		days,
		threads: [...threads.values()]
			.filter(
				(thread) =>
					thread.doneDay >= 0 ||
					thread.pokes.some((count) => count > 0) ||
					thread.active.includes(true)
			)
			.sort(
				(left, right) =>
					firstSeen.get(left.node.id)! - firstSeen.get(right.node.id)! ||
					left.node.title.localeCompare(right.node.title)
			)
	};
}

/** Even number of warp ends per node, so the threads fill `width` within sane limits. */
export function endsPerThread(width: number, threadCount: number, threadSize: number): number {
	const fitting = 2 * Math.floor(width / (Math.max(1, threadCount) * threadSize * 2));
	return Math.min(MAX_ENDS, Math.max(MIN_ENDS, fitting));
}

/**
 * The weaving draft: whether a node's own color lies on top where warp `end`
 * (of `ends`) crosses weft `pick`. Picks count through the whole cloth, so a
 * streak of days continues one unbroken pattern.
 */
export function surfaces(
	kind: NodeKind,
	pokes: number,
	active: boolean,
	end: number,
	ends: number,
	pick: number
): boolean {
	if (pokes > 1) return true;
	if (pokes === 1) {
		if (kind === 'study') return (Math.min(end, ends - 1 - end) + pick) % 4 !== 0;
		if (kind === 'idea') return ((end >> 1) + (pick >> 1)) % 2 === 0;
		return (end + pick) % 4 !== 0;
	}
	return active && (end + 2 * pick) % 4 === 0;
}
