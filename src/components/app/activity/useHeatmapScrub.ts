import { type PointerEvent, useCallback, useRef } from "react";

const PREVIEW_HOLD_MS = 400;

interface UseHeatmapScrubOptions {
	onScrubDay?: (dateKey: string | null) => void;
	onHold: (cell: HTMLElement) => void;
	onRelease: () => void;
}

function dayCellOf(target: EventTarget | null): HTMLElement | null {
	if (!(target instanceof HTMLElement)) return null;
	return target.dataset.date ? target : null;
}

export function useHeatmapScrub({ onScrubDay, onHold, onRelease }: UseHeatmapScrubOptions) {
	const cursorRef = useRef<HTMLSpanElement | null>(null);
	const holdTimerRef = useRef<number | null>(null);

	const cancelHold = () => {
		if (holdTimerRef.current !== null) window.clearTimeout(holdTimerRef.current);
		holdTimerRef.current = null;
	};

	const attachCursor = useCallback((node: HTMLSpanElement | null) => {
		cursorRef.current = node;
		return () => {
			if (holdTimerRef.current !== null) window.clearTimeout(holdTimerRef.current);
			holdTimerRef.current = null;
		};
	}, []);

	const scrubTo = (event: PointerEvent<HTMLElement>) => {
		const cell = dayCellOf(event.target);
		const cursor = cursorRef.current;
		if (!cell || !cursor || cursor.dataset.date === cell.dataset.date) return;
		cursor.dataset.date = cell.dataset.date;
		cursor.dataset.active = "true";
		cursor.style.translate = `${cell.offsetLeft}px ${cell.offsetTop}px`;
		onScrubDay?.(cell.dataset.date ?? null);
		onRelease();
		cancelHold();
		holdTimerRef.current = window.setTimeout(() => {
			holdTimerRef.current = null;
			onHold(cell);
		}, PREVIEW_HOLD_MS);
	};

	const endScrub = () => {
		cancelHold();
		const cursor = cursorRef.current;
		if (cursor) {
			delete cursor.dataset.active;
			delete cursor.dataset.date;
		}
		onScrubDay?.(null);
		onRelease();
	};

	return { attachCursor, scrubTo, endScrub };
}
