const RIPPLE_DURATION_MS = 1700;
const RISE_RATE = 12;
const DISTANCE_FALLOFF = 0.55;
const CREST_SPREAD = 2600;
const MOOD_EDGE_PX = 70;

export interface Ripple {
	x: number;
	y: number;
	mood: number;
	startedAt: number;
	reach: number;
	radius: number;
	lift: number;
}

export function advanceRipple(ripple: Ripple, now: number): Ripple {
	const progress = Math.min(1, Math.max(0, now - ripple.startedAt) / RIPPLE_DURATION_MS);
	const travelled = 1 - (1 - progress) ** 3;
	return {
		...ripple,
		radius: travelled * ripple.reach,
		lift: Math.min(1, progress * RISE_RATE) * (1 - DISTANCE_FALLOFF * travelled),
	};
}

export function ditherThreshold(column: number, row: number): number {
	let rank = 0;
	for (let bit = 0; bit < 3; bit++) {
		const x = (column >> bit) & 1;
		const y = (row >> bit) & 1;
		rank = rank * 4 + (x ^ y) * 2 + y;
	}
	return (rank + 0.5) / 64;
}

function distanceFrom(ripple: Ripple, x: number, y: number): number {
	const dx = x - ripple.x;
	const dy = y - ripple.y;
	return Math.sqrt(dx * dx + dy * dy);
}

function crestOf(ripple: Ripple, distance: number): number {
	return Math.exp(-((distance - ripple.radius) ** 2) / CREST_SPREAD) * ripple.lift;
}

export function crestAt(ripples: Ripple[], x: number, y: number): number {
	let crest = 0;
	for (const ripple of ripples) {
		crest = Math.max(crest, crestOf(ripple, distanceFrom(ripple, x, y)));
	}
	return crest;
}

export function pushAt(ripples: Ripple[], x: number, y: number): { x: number; y: number } {
	const push = { x: 0, y: 0 };
	for (const ripple of ripples) {
		const distance = Math.max(1, distanceFrom(ripple, x, y));
		const crest = crestOf(ripple, distance);
		push.x += ((x - ripple.x) / distance) * crest;
		push.y += ((y - ripple.y) / distance) * crest;
	}
	return push;
}

export function moodAt(
	ripples: Ripple[],
	settledMood: number,
	x: number,
	y: number,
	threshold: number,
): number {
	let mood = settledMood;
	for (const ripple of ripples) {
		const edge = distanceFrom(ripple, x, y) + threshold * MOOD_EDGE_PX;
		if (edge < ripple.radius) mood = ripple.mood;
	}
	return mood;
}
