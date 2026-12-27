import { type Point, drawnPortion, easeInOut, easeOut, easeOutBack, mix, toPath } from "./curves";
import { PAPERS, type PaperId } from "./papers";

export const INK_GATHER_MS = 105;

const PLUS_ARM = 8;
const PLUS_REGROW_MS = 240;
const PEN_LIFT_MS = 30;
const CENTER: Point = [0, 0];

function plusStrokes(arm: number, degrees: number): Point[][] {
	const angle = (degrees * Math.PI) / 180;
	const x = Math.cos(angle) * arm;
	const y = Math.sin(angle) * arm;
	return [
		[
			[-x, -y],
			[x, y],
		],
		[
			[y, -x],
			[-y, x],
		],
	];
}

export const PLUS_PATH = plusStrokes(PLUS_ARM, 0).map(toPath).join("");

function gatheredIntoDot(from: PaperId | null, to: PaperId | null, sinceLandingMs: number) {
	const progress = easeInOut(sinceLandingMs / INK_GATHER_MS);
	const [dotX, dotY] = to ? PAPERS[to].strokes[0].points[0] : CENTER;
	const strokes = from
		? PAPERS[from].strokes.map((stroke) => stroke.points)
		: plusStrokes(PLUS_ARM, progress * 90);
	return strokes
		.map((points) =>
			toPath(points.map(([x, y]): Point => [mix(x, dotX, progress), mix(y, dotY, progress)])),
		)
		.join("");
}

function regrownPlus(sinceGatherMs: number) {
	const arm = PLUS_ARM * easeOutBack(sinceGatherMs / PLUS_REGROW_MS);
	const degrees = -90 * (1 - easeOut(sinceGatherMs / PLUS_REGROW_MS));
	return plusStrokes(arm, degrees).map(toPath).join("");
}

function writtenStrokes(paper: PaperId, sinceGatherMs: number) {
	let strokeStartMs = 0;
	let path = "";
	for (const { points, durationMs } of PAPERS[paper].strokes) {
		if (sinceGatherMs < strokeStartMs) break;
		const progress = easeInOut((sinceGatherMs - strokeStartMs) / durationMs);
		path += toPath(drawnPortion(points, progress));
		strokeStartMs += durationMs + PEN_LIFT_MS;
	}
	return path;
}

export function inkPath(from: PaperId | null, to: PaperId | null, sinceLandingMs: number) {
	if (!from && (!to || sinceLandingMs < 0)) return PLUS_PATH;
	if (sinceLandingMs < INK_GATHER_MS) return gatheredIntoDot(from, to, sinceLandingMs);
	const sinceGatherMs = sinceLandingMs - INK_GATHER_MS;
	return to ? writtenStrokes(to, sinceGatherMs) : regrownPlus(sinceGatherMs);
}
