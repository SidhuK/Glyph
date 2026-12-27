import { prefersReducedMotion } from "@/lib/motionPreferences";
import { ART_COLUMNS, FOLDER_ART } from "./folderArt";
import { resolveFolderInks } from "./folderInks";
import { REVEAL_TOTAL_MS, paintBlankScreen } from "./paintBlankScreen";
import { type Ripple, advanceRipple } from "./ripples";

const RIPPLE_OVERSHOOT_PX = 140;

export function mountBlankScreenArt(canvas: HTMLCanvasElement | null) {
	const frame = canvas?.parentElement?.querySelector(".blankScreenArtFrame");
	const context = canvas?.getContext("2d");
	if (!canvas || !frame || !context) return;

	const root = document.documentElement;
	const revealStartedAt = prefersReducedMotion() ? -Infinity : performance.now();
	let inks = resolveFolderInks(canvas);
	let ripples: Ripple[] = [];
	let settledMood = 0;
	let frameRequest = 0;

	const render = (now: number) => {
		cancelAnimationFrame(frameRequest);
		const advanced = ripples.map((ripple) => advanceRipple(ripple, now));
		ripples = advanced.filter(({ radius, reach }) => radius < reach);
		settledMood = advanced[advanced.length - ripples.length - 1]?.mood ?? settledMood;
		const revealedMs = now - revealStartedAt;
		const canvasRect = canvas.getBoundingClientRect();
		const frameRect = frame.getBoundingClientRect();
		paintBlankScreen(context, {
			art: root.classList.contains("dark") ? FOLDER_ART.dark : FOLDER_ART.light,
			inks,
			width: canvasRect.width,
			height: canvasRect.height,
			left: Math.round(frameRect.left - canvasRect.left),
			top: Math.round(frameRect.top - canvasRect.top),
			cell: frameRect.width / ART_COLUMNS,
			ripples,
			settledMood,
			revealedMs,
		});
		if (ripples.length > 0 || revealedMs < REVEAL_TOTAL_MS) {
			frameRequest = requestAnimationFrame(render);
		}
	};

	const startRipple = (event: MouseEvent) => {
		const mood = ((ripples[ripples.length - 1]?.mood ?? settledMood) + 1) % inks.length;
		const startedAt = performance.now();
		if (prefersReducedMotion()) {
			settledMood = mood;
		} else {
			const { left, top, width, height } = canvas.getBoundingClientRect();
			const x = event.clientX - left;
			const y = event.clientY - top;
			const farthestCorner = Math.hypot(Math.max(x, width - x), Math.max(y, height - y));
			const reach = farthestCorner + RIPPLE_OVERSHOOT_PX;
			ripples = [...ripples, { x, y, mood, startedAt, reach, radius: 0, lift: 0 }];
		}
		render(startedAt);
	};

	const sizeObserver = new ResizeObserver(() => {
		canvas.width = Math.round(canvas.clientWidth * window.devicePixelRatio);
		canvas.height = Math.round(canvas.clientHeight * window.devicePixelRatio);
		render(performance.now());
	});
	sizeObserver.observe(canvas);

	const themeObserver = new MutationObserver(() => {
		inks = resolveFolderInks(canvas);
		render(performance.now());
	});
	themeObserver.observe(root, {
		attributeFilter: ["class", "data-light-theme", "data-dark-theme", "style"],
	});
	themeObserver.observe(document.head, { childList: true, characterData: true, subtree: true });

	canvas.addEventListener("click", startRipple);

	return () => {
		cancelAnimationFrame(frameRequest);
		sizeObserver.disconnect();
		themeObserver.disconnect();
		canvas.removeEventListener("click", startRipple);
	};
}
