import { useSyncExternalStore } from "react";

const BASE_ROOT_FONT_PX = 16;

function subscribe(onChange: () => void) {
	const observer = new MutationObserver(onChange);
	observer.observe(document.documentElement, { attributes: true, attributeFilter: ["style"] });
	return () => observer.disconnect();
}

function readTextScale() {
	return Number.parseFloat(document.documentElement.style.fontSize) / BASE_ROOT_FONT_PX || 1;
}

export function useTextScale() {
	return useSyncExternalStore(subscribe, readTextScale);
}
