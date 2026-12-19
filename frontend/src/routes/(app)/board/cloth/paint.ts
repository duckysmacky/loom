import { PICKS_PER_DAY, surfaces, type Cloth } from '$lib/graph/cloth';
import { accentColor } from '$lib/graph/display';
import type { NodeResponse } from '$lib/types/NodeResponse';

/** Width of one thread on screen, in CSS pixels. */
export const THREAD = 3;
export const DAY_HEIGHT = PICKS_PER_DAY * THREAD;

// Browsers refuse bigger canvases (iOS has the lowest area limit).
const MAX_CANVAS_SIDE = 16_000;
const MAX_CANVAS_AREA = 16_000_000;

const ACTIVE_OPACITY = 0.6;

/** Draws the cloth crossing by crossing, in whole device pixels so threads stay crisp. */
export function paintCloth(
	canvas: HTMLCanvasElement,
	cloth: Cloth,
	ends: number,
	scale = window.devicePixelRatio
) {
	const columns = cloth.threads.length * ends;
	const picks = cloth.days.length * PICKS_PER_DAY;
	const size = Math.max(
		1,
		Math.floor(
			Math.min(
				Math.round(THREAD * scale),
				MAX_CANVAS_SIDE / Math.max(columns, picks),
				Math.sqrt(MAX_CANVAS_AREA / (columns * picks))
			)
		)
	);
	canvas.width = columns * size;
	canvas.height = picks * size;
	const context = canvas.getContext('2d')!;
	const styles = getComputedStyle(document.documentElement);
	const token = (name: string) => styles.getPropertyValue(name).trim();

	// The undyed plain weave everything else lies on.
	const ground = document.createElement('canvas');
	ground.width = ground.height = size * 2;
	const groundContext = ground.getContext('2d')!;
	groundContext.fillStyle = token('--surface-2');
	groundContext.fillRect(0, 0, size * 2, size * 2);
	groundContext.fillStyle = token('--chip');
	groundContext.fillRect(0, 0, size, size);
	groundContext.fillRect(size, size, size, size);
	context.fillStyle = context.createPattern(ground, 'repeat')!;
	context.fillRect(0, 0, canvas.width, canvas.height);

	const gold = token('--now-line');
	cloth.threads.forEach((thread, column) => {
		const left = column * ends * size;
		const accent = accentColor(thread.node);
		const color = accent.startsWith('var(') ? token(accent.slice(4, -1)) : accent;

		cloth.days.forEach((_, row) => {
			const pokes = thread.pokes[row];
			if (!pokes && !thread.active[row]) return;
			for (let pick = row * PICKS_PER_DAY; pick < (row + 1) * PICKS_PER_DAY; pick++) {
				for (let end = 0; end < ends; end++) {
					if (!surfaces(thread.node.kind, pokes, thread.active[row], end, ends, pick)) continue;
					context.globalAlpha = pokes ? 1 : ACTIVE_OPACITY;
					context.fillStyle = color;
					context.fillRect(left + end * size, pick * size, size, size);
					if (size < 3) continue;
					// The shaded side of a round thread.
					context.globalAlpha = 0.22;
					context.fillStyle = '#000000';
					context.fillRect(left + (end + 1) * size - 1, pick * size, 1, size);
				}
			}
		});
		context.globalAlpha = 1;

		if (thread.doneDay >= 0) {
			context.fillStyle = gold;
			context.fillRect(
				left,
				thread.doneDay * PICKS_PER_DAY * size,
				ends * size,
				PICKS_PER_DAY * size
			);
		}
	});
}

const SWATCH_DAYS = [0, 1, 2];

/** A scrap of cloth for the legend: three equal days of one node. */
export function makeSwatch(kind: NodeResponse['kind'], pokes: number, done = false): Cloth {
	const node = { kind, color: null } as NodeResponse;
	return {
		days: SWATCH_DAYS,
		threads: [
			{
				node,
				pokes: SWATCH_DAYS.map(() => pokes),
				active: SWATCH_DAYS.map(() => true),
				doneDay: done ? 1 : -1
			}
		]
	};
}
