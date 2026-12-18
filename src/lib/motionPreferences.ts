const REDUCED_MOTION_QUERY = "(prefers-reduced-motion: reduce)";

export function prefersReducedMotion(): boolean {
	return typeof window !== "undefined" && window.matchMedia(REDUCED_MOTION_QUERY).matches;
}

export function cssEasing(token: string, fallback = "ease-out"): string {
	if (typeof document === "undefined") return fallback;
	const value = getComputedStyle(document.documentElement).getPropertyValue(token).trim();
	return value || fallback;
}

export function isPointerActivation(event: { detail: number }): boolean {
	return event.detail !== 0;
}
