import { useMemo, useSyncExternalStore } from "react";

export interface WindowSize {
	readonly width: number;
	readonly height: number;
}

function subscribeToResize(notify: () => void) {
	window.addEventListener("resize", notify);
	return () => {
		window.removeEventListener("resize", notify);
	};
}

const readWidth = () => window.innerWidth;
const readHeight = () => window.innerHeight;

export function useWindowSize(): WindowSize {
	const width = useSyncExternalStore(subscribeToResize, readWidth);
	const height = useSyncExternalStore(subscribeToResize, readHeight);
	return useMemo(() => ({ width, height }), [width, height]);
}
