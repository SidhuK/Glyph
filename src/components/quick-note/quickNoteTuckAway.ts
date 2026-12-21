import { prefersReducedMotion } from "../../lib/motionPreferences";

const CONTENT_OUT_MS = 180;
const CHECK_IN_MS = 80;
const CHECK_DRAW_MS = 200;
const CRUMB_PULSE_MS = 520;
const CONFIRM_HOLD_MS = 320;
const WINDOW_OUT_MS = 160;

const CONTENT_OUT: Keyframe[] = [
	{ transform: "none", filter: "blur(0px)", opacity: 1 },
	{ transform: "scale(0.98)", filter: "blur(4px)", opacity: 0 },
];

function finished(animation: Animation): Promise<void> {
	return animation.finished.then(
		() => undefined,
		() => undefined,
	);
}

export async function tuckAwayQuickNote(
	root: HTMLElement | null,
	signal: AbortSignal,
): Promise<void> {
	if (!root || typeof root.animate !== "function" || prefersReducedMotion()) return;
	const contentOut = { duration: CONTENT_OUT_MS, easing: "ease-out", fill: "forwards" } as const;
	const content = root.querySelectorAll(".quickNoteEditorArea, .quickNoteFooter");
	const contentAnimations = Array.from(content, (element) =>
		element.animate(CONTENT_OUT, contentOut),
	);
	await Promise.all(contentAnimations.map(finished));
	if (signal.aborted) return;
	const check = root.querySelector(".quickNoteSavedCheck");
	const checkPath = check?.querySelector("path");
	check?.animate([{ opacity: 0 }, { opacity: 1 }], { duration: CHECK_IN_MS, fill: "forwards" });
	root
		.querySelector('.quickNoteTargetButton[aria-current="page"]')
		?.animate(
			[
				{ color: "var(--text-secondary)" },
				{ color: "var(--accent-color)", offset: 0.3 },
				{ color: "var(--accent-color)", offset: 0.7 },
				{ color: "var(--text-secondary)" },
			],
			{ duration: CRUMB_PULSE_MS, easing: "ease-out" },
		);
	if (checkPath) {
		await finished(
			checkPath.animate([{ strokeDashoffset: 1 }, { strokeDashoffset: 0 }], {
				duration: CHECK_DRAW_MS,
				easing: "ease-out",
				fill: "forwards",
			}),
		);
	}
	if (signal.aborted) return;
	await finished(
		root.animate(
			[
				{ opacity: 1, transform: "none" },
				{ opacity: 0, transform: "translateY(4px) scale(0.985)" },
			],
			{ duration: WINDOW_OUT_MS, delay: CONFIRM_HOLD_MS, easing: "ease-in", fill: "forwards" },
		),
	);
}

export function resetQuickNoteTuck(root: HTMLElement | null): void {
	if (!root || typeof root.getAnimations !== "function") return;
	for (const animation of root.getAnimations({ subtree: true })) animation.cancel();
}
