import { clamp01, easeInOut, easeOut, easeOutBack, mix } from "./curves";
import { INK_GATHER_MS, inkPath } from "./ink";
import { PAPERS, PLUS_LOOK, type PaperId, outlinePath } from "./papers";

export interface Hop {
	from: PaperId | null;
	to: PaperId | null;
	tiltDirection: number;
	still: boolean;
	cancelledAtMs: number | null;
}

export const CROUCH_MS = 67;
const LANDING_MS = 417;
const FULLY_SETTLED_MS = 100_000;
const HOMEWARD_STRENGTH = 0.6;
const HOP_HEIGHT_PERCENT = 17.5;
const RESTING_GLOW = 0.75;
const AIRBORNE_GLOW = 0.55;

export const landingTime = (hop: Hop) => (hop.still ? 0 : LANDING_MS);

const lookOf = (paper: PaperId | null) => (paper ? PAPERS[paper] : PLUS_LOOK);

const RESTING_POSE = { lift: 0, airborne: 0, scaleX: 1, scaleY: 1, tilt: 0, blur: 0 };

function poseAt(hop: Hop, elapsedMs: number) {
	if (hop.still) return RESTING_POSE;
	const headingHome = !hop.to && hop.cancelledAtMs === null;
	const strength = headingHome ? HOMEWARD_STRENGTH : 1;
	if (elapsedMs < CROUCH_MS) {
		const crouch = easeInOut(elapsedMs / CROUCH_MS) * strength;
		return { ...RESTING_POSE, scaleX: 1 + 0.08 * crouch, scaleY: 1 - 0.09 * crouch };
	}
	if (elapsedMs < LANDING_MS) {
		const flight = (elapsedMs - CROUCH_MS) / (LANDING_MS - CROUCH_MS);
		const release = easeInOut((elapsedMs - CROUCH_MS) / 50);
		const speed = Math.abs(2 * flight - 1) * strength;
		const airborne = 4 * flight * (1 - flight) * strength;
		return {
			lift: -airborne * HOP_HEIGHT_PERCENT,
			airborne,
			scaleX: mix(1 + 0.08 * strength, 1 - 0.06 * speed, release),
			scaleY: mix(1 - 0.09 * strength, 1 + 0.07 * speed, release),
			tilt: hop.tiltDirection * 6 * Math.sin(Math.PI * flight) * strength,
			blur: 0,
		};
	}
	const settling = elapsedMs - LANDING_MS;
	const wobble = Math.cos((settling / 300) * 2 * Math.PI) * Math.exp(-settling / 105) * strength;
	return {
		...RESTING_POSE,
		scaleX: 1 + 0.1 * wobble,
		scaleY: 1 - 0.14 * wobble,
		blur: settling < 110 ? 0.3 * Math.sin((Math.PI * settling) / 110) : 0,
	};
}

function sheetAt({ from, to }: Hop, sinceLandingMs: number) {
	const morph = easeOutBack(sinceLandingMs / 310);
	const fromOutline = lookOf(from).outline;
	const toOutline = lookOf(to).outline;
	if (!from) {
		return {
			path: outlinePath(fromOutline, toOutline, morph, mix(0.4, 1, morph)),
			opacity: to ? clamp01(sinceLandingMs / 28) : 0,
		};
	}
	if (!to) {
		const scale = mix(1, 0.35, easeInOut(sinceLandingMs / 170));
		return {
			path: outlinePath(fromOutline, fromOutline, 0, scale),
			opacity: 1 - clamp01(sinceLandingMs / 130),
		};
	}
	return { path: outlinePath(fromOutline, toOutline, morph, 1), opacity: 1 };
}

const risingGlow = (elapsedMs: number) => AIRBORNE_GLOW * easeInOut((elapsedMs - 60) / 340);

function glowAt({ from, to, cancelledAtMs }: Hop, elapsedMs: number, sinceLandingMs: number) {
	if (cancelledAtMs !== null) {
		return risingGlow(cancelledAtMs) * (1 - clamp01((elapsedMs - cancelledAtMs) / 250));
	}
	if (!to) return from ? RESTING_GLOW * (1 - easeInOut(elapsedMs / 640)) : 0;
	const beforeLanding = from ? RESTING_GLOW : risingGlow(elapsedMs);
	const impact = 0.3 * Math.exp(-sinceLandingMs / 170) * clamp01(sinceLandingMs / 30);
	return mix(beforeLanding, RESTING_GLOW, clamp01(sinceLandingMs / 200)) + impact;
}

function foldOpacity({ from, to }: Hop, paper: PaperId, sinceLandingMs: number) {
	if (to === paper && sinceLandingMs >= 150) return clamp01((sinceLandingMs - 150) / 130);
	return from === paper ? 1 - clamp01(sinceLandingMs / 50) : 0;
}

export function frameAt(hop: Hop, elapsedMs: number) {
	const sinceLandingMs = hop.still ? FULLY_SETTLED_MS : elapsedMs - LANDING_MS;
	const { from, to } = hop;
	const pose = poseAt(hop, elapsedMs);
	const sheet = sheetAt(hop, sinceLandingMs);
	const fromLook = lookOf(from);
	const toLook = lookOf(to);
	const colorPercent = easeOut(sinceLandingMs / 420) * 100;
	const color = `color-mix(in oklch, ${fromLook.color}, ${toLook.color} ${colorPercent}%)`;
	const { inkColor } = lookOf(sinceLandingMs < INK_GATHER_MS ? (from ?? to) : to);
	const sparkFlight = to === "asterisk" ? clamp01((sinceLandingMs - 380) / 420) : 0;
	const tilt =
		pose.tilt + mix(fromLook.restingTilt, toLook.restingTilt, easeOutBack(sinceLandingMs / 330));
	return {
		color,
		sheetPath: sheet.path,
		sheetOpacity: sheet.opacity,
		pageFoldOpacity: foldOpacity(hop, "page", sinceLandingMs),
		stickyPeelOpacity: foldOpacity(hop, "sticky", sinceLandingMs),
		inkPath: inkPath(from, to, sinceLandingMs),
		inkColor: `color-mix(in srgb, ${color}, ${inkColor} ${sheet.opacity * 100}%)`,
		inkWidth: mix(1.5, 2, sheet.opacity),
		transform: `translateY(${pose.lift}%) rotate(${tilt}deg) scale(${pose.scaleX}, ${pose.scaleY})`,
		filter: pose.blur > 0 ? `blur(${pose.blur}px)` : "none",
		airborne: pose.airborne,
		sparkDistance: mix(8, 14.5, easeOut(sparkFlight)),
		sparkOpacity: Math.sin(Math.PI * sparkFlight),
		glowOpacity: glowAt(hop, elapsedMs, sinceLandingMs),
	};
}

export type HopFrame = ReturnType<typeof frameAt>;

export const RESTING_FRAME = frameAt(
	{ from: null, to: null, tiltDirection: 1, still: true, cancelledAtMs: null },
	0,
);
