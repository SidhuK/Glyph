import type { Transition } from "motion/react";
import { type OnboardingScene, type OnboardingStep, isPreviewStep } from "./onboardingFlow";

export const EASE_OUT = [0.23, 1, 0.32, 1] as const;
export const HOUSE = { type: "spring", stiffness: 400, damping: 40 } as const;
export const GLIDE = { type: "spring", visualDuration: 0.46, bounce: 0 } as const;
export const GROW = { type: "spring", visualDuration: 0.58, bounce: 0 } as const;
export const INSTANT = { duration: 0 } as const;

export const INTRO = {
	rise: { type: "spring", visualDuration: 0.42, bounce: 0, delay: 0.09 },
	star: { type: "spring", stiffness: 300, damping: 20.5, delay: 0.39 },
	starFade: { duration: 0.1, delay: 0.39 },
	punch: { duration: 0.12, ease: "easeOut", delay: 0.79 },
} as const;

export const ENDING = {
	climb: 0.13,
	grow: 0.46,
	contentFade: 0.52,
	layerFade: 1.02,
} as const;

const CLIMB_FROM_WELCOME_DELAY = 0.27;
const CLIMB_FROM_FOLDER_DELAY = 0.18;
const FOLDER_DROP_LAG = 0.12;
const TUCK_AWAY_DELAY = 0.19;

interface SceneTiming {
	readonly climb: number;
	readonly drop: number;
	readonly tuck: number;
	readonly climbs: boolean;
}

export function timingFor(scene: OnboardingScene, from: OnboardingStep): SceneTiming {
	const climbs = isPreviewStep(scene) && !isPreviewStep(from);
	const climb = from === "folder" ? CLIMB_FROM_FOLDER_DELAY : CLIMB_FROM_WELCOME_DELAY;
	return {
		climbs,
		climb: climbs ? climb : 0,
		drop: climbs ? climb + FOLDER_DROP_LAG : 0,
		tuck: scene === "welcome" && isPreviewStep(from) ? TUCK_AWAY_DELAY : 0,
	};
}

export function delayed(transition: Transition, delay: number): Transition {
	return { ...transition, delay };
}
