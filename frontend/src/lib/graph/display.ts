import { m } from '$lib/paraglide/messages';
import { getLocale } from '$lib/paraglide/runtime';
import type { EdgeResponse } from '$lib/types/EdgeResponse';
import type { NodeFocus } from '$lib/types/NodeFocus';
import type { NodeResponse } from '$lib/types/NodeResponse';

/**
 * Fixed node-accent palette from the design system (identity, never status).
 * Stored on nodes/topics as the hex value - the API only accepts hex colors.
 */
export const ACCENT_PALETTE = [
	'#3f6f8f',
	'#2f6f6a',
	'#7a5c8f',
	'#c26b2c',
	'#b5893a',
	'#c9a13c',
	'#8a7fa3',
	'#6b7b62',
	'#5d6f85',
	'#b0483f'
] as const;

const DEFAULT_ACCENT: Record<NodeResponse['kind'], string> = {
	// The design system names this accent after the old "course" kind.
	study: 'var(--node-course)',
	project: 'var(--node-blue)',
	idea: 'var(--node-idea)',
	path: 'var(--node-path)'
};

/** CSS color for a node's accent - its own color, else its kind's default. */
export function accentColor(node: NodeResponse): string {
	return node.color ?? DEFAULT_ACCENT[node.kind];
}

/** Focus-tier marker colors, shared by the Organized section bars and canvas cards. */
export const TIER_COLOR: Record<NodeFocus, string> = {
	primary: 'var(--accent)',
	secondary: 'var(--ink-2)',
	background: 'var(--line)'
};

/**
 * An idea: uncommitted capture with no status or focus. Ideas stay out of the
 * board views until promoted to a project/study/path.
 */
export function isIdea(node: NodeResponse): boolean {
	return node.kind === 'idea';
}

export type BorderStyle = {
	line: 'solid' | 'dashed' | 'dotted';
	tone: 'frame' | 'warn' | 'ok' | 'muted' | 'faded';
};

/**
 * Card border language. The line says what a node is (solid project/study,
 * dashed idea/path); only "paused" overrides it, with a dotted line. The
 * colour says how it's doing: warn while blocked, green once done, faded
 * while hidden (ideas, archived nodes), muted grey while queued or at idea
 * status.
 */
export function borderStyle(node: NodeResponse): BorderStyle {
	const line =
		node.status === 'paused'
			? 'dotted'
			: node.kind === 'idea' || node.kind === 'path'
				? 'dashed'
				: 'solid';
	const tone =
		node.blocked && node.status !== 'done'
			? 'warn'
			: node.status === 'done'
				? 'ok'
				: node.status === null || node.archived
					? 'faded'
					: node.status === 'queued' || node.status === 'idea'
						? 'muted'
						: 'frame';
	return { line, tone };
}

/**
 * Border thickness by focus tier - width only, never color (that stays
 * `borderStyle`'s kind/status-driven `tone`), so tier reads as an
 * at-a-glance weight difference without competing with the status color.
 */
export function tierBorderWidth(focus: NodeFocus | null): string {
	return {
		primary: '3px',
		secondary: 'var(--border-width)',
		background: 'var(--border-width-hair)'
	}[focus ?? 'background'];
}

/**
 * Whether a node takes a poke: it's being worked on or lined up, and it's
 * not a path (a path's last touch comes from the nodes inside it).
 */
export function canPoke(node: NodeResponse): boolean {
	return (
		node.kind !== 'path' &&
		(node.status === 'active' || node.status === 'queued' || node.status === 'paused')
	);
}

/** Typographic kind marks, shown instead of kind icons in the glyph icon style. */
export const KIND_GLYPH: Record<NodeResponse['kind'], string> = {
	project: '■',
	study: '◆',
	idea: '○',
	path: '▭'
};

export type Requirement = { node: NodeResponse; met: boolean };

/** Nodes this one `requires`, each flagged met (`done`) or unmet. */
export function requirementsOf(
	nodeId: string,
	edges: EdgeResponse[],
	nodeById: Map<string, NodeResponse>
): Requirement[] {
	return edges
		.filter((edge) => edge.kind === 'requires' && edge.from_node_id === nodeId)
		.flatMap((edge) => {
			const target = nodeById.get(edge.to_node_id);
			return target ? [{ node: target, met: target.status === 'done' }] : [];
		});
}

const DAY_MS = 86_400_000;

export function daysSince(iso: string, now = Date.now()): number {
	return Math.max(0, Math.floor((now - Date.parse(iso)) / DAY_MS));
}

/** "today", "1d ago", "34d ago" (in the UI language). */
export function relativeDays(iso: string, now = Date.now()): string {
	const days = daysSince(iso, now);
	return days === 0
		? m.today()
		: new Intl.RelativeTimeFormat(getLocale(), { style: 'narrow' }).format(-days, 'day');
}

/** "Sep 2", or "Jul 2, 2025" outside the current year (in the UI language). */
export function shortDate(iso: string, now = new Date()): string {
	const date = new Date(iso);
	const year = date.getFullYear() === now.getFullYear() ? undefined : 'numeric';
	return new Intl.DateTimeFormat(getLocale(), { day: 'numeric', month: 'short', year }).format(
		date
	);
}

/** ISO timestamp → `yyyy-mm-dd` in local time, for `<input type="date">`. */
export function toDateInput(iso: string | null): string {
	if (!iso) return '';
	const date = new Date(iso);
	const pad = (value: number) => String(value).padStart(2, '0');
	return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** `yyyy-mm-dd` → `dd.mm.yyyy` for display; empty → empty. */
export function isoDateToDisplay(value: string): string {
	if (!value) return '';
	const [year, month, day] = value.split('-');
	return `${day}.${month}.${year}`;
}

/**
 * Typed `dd.mm.yyyy` (`/` and `-` also accepted, day/month may be one digit) →
 * `yyyy-mm-dd`. Empty → empty; unparsable or impossible dates (31.02.2026) → null.
 */
export function displayToIsoDate(text: string): string | null {
	const trimmed = text.trim();
	if (!trimmed) return '';
	const match = /^(\d{1,2})[./-](\d{1,2})[./-](\d{4})$/.exec(trimmed);
	if (!match) return null;
	const [day, month, year] = [Number(match[1]), Number(match[2]), Number(match[3])];
	const date = new Date(year, month - 1, day);
	if (date.getFullYear() !== year || date.getMonth() !== month - 1 || date.getDate() !== day) {
		return null;
	}
	const pad = (value: number) => String(value).padStart(2, '0');
	return `${year}-${pad(month)}-${pad(day)}`;
}

/** `yyyy-mm-dd` from a date input → ISO timestamp at local midnight; empty → null. */
export function fromDateInput(value: string): string | null {
	return value ? new Date(`${value}T00:00:00`).toISOString() : null;
}

/** ISO timestamp → 24h `HH:MM` in local time. */
export function toTimeInput(iso: string): string {
	const date = new Date(iso);
	const pad = (value: number) => String(value).padStart(2, '0');
	return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** `yyyy-mm-dd` + 24h `HH:MM` (local time) → ISO timestamp; malformed → null. */
export function combineDateTime(isoDate: string, time: string): string | null {
	const match = /^(\d{1,2}):(\d{2})$/.exec(time.trim());
	if (!isoDate || !match || Number(match[1]) > 23 || Number(match[2]) > 59) return null;
	const [year, month, day] = isoDate.split('-').map(Number);
	return new Date(year, month - 1, day, Number(match[1]), Number(match[2])).toISOString();
}

/**
 * The progress a node shows - each kind has exactly one source: a study's
 * tracked counter, a project's checklist, a path's contained nodes. Ideas
 * have none.
 */
export function progressOf(
	node: NodeResponse
): { done: number; total: number; unit: 'tracked' | 'tasks' | 'overall' | 'children' } | null {
	if (node.kind === 'study' && node.progress_current !== null && node.progress_total !== null) {
		return { done: node.progress_current, total: node.progress_total, unit: 'tracked' };
	}
	if (node.kind === 'project' && node.checklist_progress) {
		return { ...node.checklist_progress, unit: 'tasks' };
	}
	// A path's bar is its overall progress (every counter inside it summed),
	// falling back to how many of its nodes are done.
	if (node.kind === 'path' && node.path_progress) {
		return { ...node.path_progress, unit: 'overall' };
	}
	if (node.kind === 'path' && node.container_progress) {
		return { ...node.container_progress, unit: 'children' };
	}
	return null;
}

/**
 * What a node would lose by switching to `kind` - kinds are strict, so the
 * server drops data the new kind can't have. Empty when nothing is lost.
 */
export function kindChangeLosses(node: NodeResponse, kind: NodeResponse['kind']): string[] {
	const losses: string[] = [];
	if (kind !== 'study' && node.progress_total !== null) {
		losses.push(
			m.lose_progress({ current: node.progress_current ?? 0, total: node.progress_total })
		);
	}
	if (kind !== 'project' && node.checklist_progress) {
		losses.push(m.lose_checklist({ count: node.checklist_progress.total }));
	}
	if (kind !== 'project' && kind !== 'study' && node.task_progress) {
		losses.push(m.lose_tasks({ count: node.task_progress.total }));
	}
	if (kind !== 'path' && node.container_progress) {
		losses.push(m.lose_children({ count: node.container_progress.total }));
	}
	if (kind === 'idea' && node.kind !== 'idea') losses.push(m.lose_status_focus());
	return losses;
}

/**
 * "15 / 30 videos" (unit label optional), "3 / 5 tasks", "1 / 2 done", or
 * null. A path with overall progress reads "15 / 20 · 1 / 2 done".
 */
export function progressText(node: NodeResponse): string | null {
	const progress = progressOf(node);
	if (!progress) return null;
	if (progress.unit === 'overall') {
		const count = node.container_progress;
		const done = count ? ` · ${m.progress_done_suffix(count)}` : '';
		return `${progress.done} / ${progress.total}${done}`;
	}
	if (progress.unit === 'tasks') return m.progress_tasks(progress);
	if (progress.unit === 'children') return m.progress_done_suffix(progress);
	const unit = node.progress_unit ? ` ${node.progress_unit}` : '';
	return `${progress.done} / ${progress.total}${unit}`;
}

/** The tracked counter after a quick "+1", or null when there's nothing to bump. */
export function incrementedProgress(node: NodeResponse): number | null {
	const { progress_current: current, progress_total: total } = node;
	if (current === null || total === null || current >= total) return null;
	return current + 1;
}

/** [done, total] of whichever progress the node shows. */
export function progressPair(node: NodeResponse): [number, number] | null {
	const progress = progressOf(node);
	return progress ? [progress.done, progress.total] : null;
}

/** The first `lines` prose lines of the markdown notes (headings skipped), stripped of markup. */
export function notesExcerpt(notes: string | null, lines = 1): string {
	return (notes ?? '')
		.split('\n')
		.map((text) => text.trim())
		.filter((text) => text && !text.startsWith('#'))
		.slice(0, lines)
		.map((text) => text.replace(/[*_`>[\]]|^[-+] /g, '').trim())
		.join(' ');
}
