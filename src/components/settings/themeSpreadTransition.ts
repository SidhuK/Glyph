import { prefersReducedMotion } from "../../lib/motionPreferences";
import type { ThemeMode } from "../../lib/settings";

const DARK_CLASS = "dark";
const LIGHT_CLASS = "light";

export interface SpreadOrigin {
	x: number;
	y: number;
}

function resolvesDark(mode: ThemeMode): boolean {
	if (mode === "system") return window.matchMedia("(prefers-color-scheme: dark)").matches;
	return mode === "dark";
}

function spreadRadius({ x, y }: SpreadOrigin): number {
	return Math.hypot(Math.max(x, window.innerWidth - x), Math.max(y, window.innerHeight - y));
}

export function changeThemeWithSpread(
	mode: ThemeMode,
	origin: SpreadOrigin | null,
	applyMode: (mode: ThemeMode) => void,
): void {
	const root = document.documentElement;
	const dark = resolvesDark(mode);
	const changesAppearance = root.classList.contains(DARK_CLASS) !== dark;
	if (
		!origin ||
		!changesAppearance ||
		prefersReducedMotion() ||
		!("startViewTransition" in document)
	) {
		applyMode(mode);
		return;
	}
	const { x, y } = origin;
	root.style.setProperty("--theme-spread-x", `${String(x)}px`);
	root.style.setProperty("--theme-spread-y", `${String(y)}px`);
	root.style.setProperty("--theme-spread-r", `${String(spreadRadius(origin))}px`);
	document.startViewTransition(() => {
		root.classList.toggle(DARK_CLASS, dark);
		root.classList.toggle(LIGHT_CLASS, !dark);
		applyMode(mode);
	});
}
