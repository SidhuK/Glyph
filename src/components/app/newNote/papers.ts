import { type Point, mix } from "./curves";

export type PaperId = "page" | "sticky" | "todo" | "asterisk";

interface Paper {
	outline: readonly number[];
	color: string;
	inkColor: string;
	restingTilt: number;
	strokes: readonly { points: readonly Point[]; durationMs: number }[];
}

const OUTLINE_SAMPLES = 144;
const OUTLINE_SEARCH_RADIUS = 16;
const OUTLINE_SEARCH_STEPS = 16;

const outlineAngles = Array.from(
	{ length: OUTLINE_SAMPLES },
	(_, index) => (index / OUTLINE_SAMPLES) * 2 * Math.PI,
);

function traceOutline(isInside: (x: number, y: number) => boolean) {
	return outlineAngles.map((angle) => {
		let inner = 0;
		let outer = OUTLINE_SEARCH_RADIUS;
		for (let step = 0; step < OUTLINE_SEARCH_STEPS; step++) {
			const middle = (inner + outer) / 2;
			if (isInside(middle * Math.cos(angle), middle * Math.sin(angle))) inner = middle;
			else outer = middle;
		}
		return inner;
	});
}

function insideRoundedRect(
	x: number,
	y: number,
	halfWidth: number,
	halfHeight: number,
	radius: number,
) {
	const beyondX = Math.max(0, Math.abs(x) - halfWidth + radius);
	const beyondY = Math.max(0, Math.abs(y) - halfHeight + radius);
	return Math.hypot(beyondX, beyondY) <= radius;
}

const scribble = Array.from({ length: 40 }, (_, index): Point => {
	const progress = index / 39;
	const wave = 2.3 * Math.sin(progress * Math.PI * 4) * (1 - 0.45 * progress);
	return [-5.6 + progress * 10.6, 0.6 - progress * 1.6 - wave];
});

export const PLUS_LOOK: Omit<Paper, "strokes"> = {
	outline: outlineAngles.map(() => 9.5),
	color: "var(--interactive-accent)",
	inkColor: "var(--text-inverse)",
	restingTilt: 0,
};

export const PAPERS: Record<PaperId, Paper> = {
	page: {
		...PLUS_LOOK,
		outline: traceOutline((x, y) => insideRoundedRect(x, y, 8.8, 10.9, 2.1) && x - y <= 14.1),
		strokes: [
			{
				points: [
					[-4.3, -0.1],
					[4.3, -0.1],
				],
				durationMs: 170,
			},
			{
				points: [
					[-4.3, 4.5],
					[1, 4.5],
				],
				durationMs: 120,
			},
		],
	},
	sticky: {
		outline: traceOutline((x, y) => insideRoundedRect(x, y, 10, 10, 2.3) && x + y <= 14.2),
		color: "var(--new-note-sticky)",
		inkColor: "var(--new-note-sticky-ink)",
		restingTilt: -5,
		strokes: [{ points: scribble, durationMs: 340 }],
	},
	todo: {
		outline: traceOutline((x, y) => Math.abs(x / 10.3) ** 4.6 + Math.abs(y / 10.3) ** 4.6 <= 1),
		color: "var(--new-note-todo)",
		inkColor: "var(--text-inverse)",
		restingTilt: 0,
		strokes: [
			{
				points: [
					[-4.7, 0.5],
					[-1.5, 3.8],
					[4.9, -3.6],
				],
				durationMs: 230,
			},
		],
	},
	asterisk: {
		...PLUS_LOOK,
		outline: outlineAngles.map(() => 10.6),
		strokes: [
			[0, -5.8],
			[-5.8, 0],
			[-4.1, -4.1],
			[4.1, -4.1],
		].map(([x, y]) => ({
			points: [
				[x, y],
				[-x, -y],
			],
			durationMs: 60,
		})),
	},
};

export function outlinePath(
	from: readonly number[],
	to: readonly number[],
	progress: number,
	scale: number,
) {
	const points = outlineAngles.map((angle, index) => {
		const radius = mix(from[index], to[index], progress) * scale;
		return `${(radius * Math.cos(angle)).toFixed(2)} ${(radius * Math.sin(angle)).toFixed(2)}`;
	});
	return `M${points.join("L")}Z`;
}
