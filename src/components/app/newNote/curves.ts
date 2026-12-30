export type Point = readonly [x: number, y: number];

export const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

export const mix = (from: number, to: number, progress: number) => from + (to - from) * progress;

export const easeOut = (value: number) => 1 - (1 - clamp01(value)) ** 3;

export function easeInOut(value: number) {
	const progress = clamp01(value);
	return progress * progress * (3 - 2 * progress);
}

export function easeOutBack(value: number) {
	const remaining = clamp01(value) - 1;
	return 1 + 2.3 * remaining ** 3 + 1.3 * remaining ** 2;
}

export function toPath(points: readonly Point[]) {
	return `M${points.map(([x, y]) => `${x.toFixed(2)} ${y.toFixed(2)}`).join("L")}`;
}

export function drawnPortion(points: readonly Point[], progress: number): Point[] {
	const segments = points.slice(1).map((end, index) => {
		const start = points[index];
		return { start, end, length: Math.hypot(end[0] - start[0], end[1] - start[1]) };
	});
	const totalLength = segments.reduce((total, segment) => total + segment.length, 0);
	let remaining = totalLength * clamp01(progress);
	const drawn: Point[] = points.slice(0, 1);
	for (const { start, end, length } of segments) {
		const portion = Math.min(1, remaining / length);
		drawn.push([mix(start[0], end[0], portion), mix(start[1], end[1], portion)]);
		if (portion < 1) break;
		remaining -= length;
	}
	return drawn;
}
