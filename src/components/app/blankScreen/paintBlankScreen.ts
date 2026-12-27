import type { FolderArt } from "./folderArt";
import { type Ripple, crestAt, ditherThreshold, moodAt, pushAt } from "./ripples";

const DOT_SIZES = [0.3, 0.36, 0.43, 0.51, 0.58, 0.66];
const PUSH_CELLS = 4;
const CREST_GROWTH = 0.7;
const CREST_BRIGHTNESS = 0.85;
const CREST_DENSITY = 0.4;
const CREST_TONES = 5;
const CREST_SPACING_PX = 3.5;
const REVEAL_MS = 450;
const REVEAL_STAGGER_MS = 140;
const LAST_PHASE = 3;

export const REVEAL_TOTAL_MS = REVEAL_MS + REVEAL_STAGGER_MS * LAST_PHASE;

interface BlankScreenScene {
	art: FolderArt;
	inks: string[][];
	width: number;
	height: number;
	left: number;
	top: number;
	cell: number;
	ripples: Ripple[];
	settledMood: number;
	revealedMs: number;
}

function paintDot(context: CanvasRenderingContext2D, x: number, y: number, size: number) {
	context.fillRect(x - size / 2, y - size / 2, size, size);
}

function paintFolder(context: CanvasRenderingContext2D, scene: BlankScreenScene) {
	const { art, inks, left, top, cell, ripples, settledMood, revealedMs } = scene;
	const crestInk = inks[0][5];
	for (const { column, row, tone, phase } of art.dots) {
		const opacity = Math.min(1, (revealedMs - phase * REVEAL_STAGGER_MS) / REVEAL_MS);
		if (opacity <= 0) continue;
		const x = left + (column + 0.5) * cell;
		const y = top + (row + 0.5) * cell;
		const crest = crestAt(ripples, x, y);
		const push = pushAt(ripples, x, y);
		const mood = moodAt(ripples, settledMood, x, y, ditherThreshold(column, row));
		const dotX = x + push.x * PUSH_CELLS * cell;
		const dotY = y + push.y * PUSH_CELLS * cell;
		const size = DOT_SIZES[tone - 1] * cell * (1 + crest * CREST_GROWTH);
		context.globalAlpha = opacity;
		context.fillStyle = inks[mood][tone - 1];
		paintDot(context, dotX, dotY, size);
		context.globalAlpha = opacity * crest * CREST_BRIGHTNESS;
		context.fillStyle = crestInk;
		paintDot(context, dotX, dotY, size);
	}
	context.globalAlpha = 1;
}

function paintCrests(context: CanvasRenderingContext2D, scene: BlankScreenScene) {
	const { art, inks, width, height, left, top, cell, ripples, settledMood } = scene;
	const stride = Math.max(1, Math.round(CREST_SPACING_PX / cell));
	const spacing = stride * cell;
	const lastColumn = Math.ceil((width - left) / spacing);
	const lastRow = Math.ceil((height - top) / spacing);
	for (let row = Math.floor(-top / spacing); row <= lastRow; row++) {
		for (let column = Math.floor(-left / spacing); column <= lastColumn; column++) {
			const threshold = ditherThreshold(column, row);
			if (threshold >= CREST_DENSITY) continue;
			const x = left + column * spacing + cell / 2;
			const y = top + row * spacing + cell / 2;
			const crest = crestAt(ripples, x, y);
			if (threshold >= crest * CREST_DENSITY) continue;
			if (art.cells.has(`${column * stride},${row * stride}`)) continue;
			const tone = Math.min(CREST_TONES - 1, Math.floor(crest * CREST_TONES));
			context.fillStyle = inks[moodAt(ripples, settledMood, x, y, threshold)][tone];
			paintDot(context, x, y, DOT_SIZES[tone] * spacing);
		}
	}
}

export function paintBlankScreen(context: CanvasRenderingContext2D, scene: BlankScreenScene) {
	const pixelRatio = window.devicePixelRatio;
	context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
	context.clearRect(0, 0, scene.width, scene.height);
	if (scene.cell === 0) return;
	paintFolder(context, scene);
	if (scene.ripples.length > 0) paintCrests(context, scene);
}
