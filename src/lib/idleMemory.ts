import { clearMarkdownDocCache } from "../components/preview/markdownCache";
import { queryClient } from "./queryClient";
import { invoke } from "./tauri";

const INITIAL_TRIM_DELAY_MS = 10_000;
const IDLE_TRIM_DELAY_MS = 30_000;
const BACKGROUND_TRIM_DELAY_MS = 3_000;
const MIN_TRIM_INTERVAL_MS = 10_000;

let lastTrimAt = 0;

function pruneInactiveQueries() {
	const cache = queryClient.getQueryCache();
	for (const query of cache.getAll()) {
		if (query.getObserversCount() === 0) {
			cache.remove(query);
		}
	}
}

export function trimIdleMemoryNow() {
	const now = Date.now();
	if (now - lastTrimAt < MIN_TRIM_INTERVAL_MS) return;
	lastTrimAt = now;
	pruneInactiveQueries();
	clearMarkdownDocCache();
	void invoke("trim_idle_memory").catch(() => {});
}

export function installIdleMemoryTrim() {
	let timer: ReturnType<typeof setTimeout> | null = null;

	const scheduleTrim = (delayMs: number) => {
		if (timer !== null) clearTimeout(timer);
		timer = setTimeout(() => {
			timer = null;
			trimIdleMemoryNow();
		}, delayMs);
	};

	const onActivity = () => {
		scheduleTrim(IDLE_TRIM_DELAY_MS);
	};

	const onBackground = () => {
		if (document.visibilityState === "hidden") {
			scheduleTrim(BACKGROUND_TRIM_DELAY_MS);
		}
	};

	const onBlur = () => {
		scheduleTrim(BACKGROUND_TRIM_DELAY_MS);
	};

	const activityEvents = ["pointerdown", "keydown", "wheel", "input"] as const;
	for (const event of activityEvents) {
		window.addEventListener(event, onActivity, { passive: true });
	}
	window.addEventListener("blur", onBlur);
	document.addEventListener("visibilitychange", onBackground);
	scheduleTrim(INITIAL_TRIM_DELAY_MS);

	return () => {
		if (timer !== null) clearTimeout(timer);
		for (const event of activityEvents) {
			window.removeEventListener(event, onActivity);
		}
		window.removeEventListener("blur", onBlur);
		document.removeEventListener("visibilitychange", onBackground);
	};
}
