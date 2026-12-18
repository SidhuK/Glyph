import { type HTMLMotionProps, useReducedMotion } from "motion/react";

const CHIP_SNAP = { type: "spring", bounce: 0.15, visualDuration: 0.26 } as const;
const CHIP_SLIDE = { type: "spring", bounce: 0, visualDuration: 0.22 } as const;
const CHIP_PINCH = { duration: 0.14, ease: "easeIn" } as const;
const CHIP_FADE_IN = { duration: 0.07, ease: "linear" } as const;

const SNAPPING_CHIP = {
	layout: "position",
	initial: { opacity: 0, scale: 0.9, y: -10 },
	animate: {
		opacity: 1,
		scale: 1,
		scaleX: 1,
		y: 0,
		filter: "blur(0px)",
		transition: { ...CHIP_SNAP, opacity: CHIP_FADE_IN },
	},
	exit: { opacity: 0, scaleX: 0.6, filter: "blur(2px)", transition: CHIP_PINCH },
	transition: { layout: CHIP_SLIDE },
} satisfies HTMLMotionProps<"span">;

const STILL_CHIP = {
	initial: false,
	exit: { opacity: 0, transition: { duration: 0 } },
	transition: { layout: { duration: 0 } },
} satisfies HTMLMotionProps<"span">;

export function useQuickAddChipMotion() {
	return useReducedMotion() ? STILL_CHIP : SNAPPING_CHIP;
}
