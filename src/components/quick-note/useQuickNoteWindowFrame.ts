import { LogicalSize, PhysicalPosition, getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";

const FRAME_STORAGE_KEY = "glyph.quickNote.frame";
const MIN_WINDOW_HEIGHT = 210;
const MAX_WINDOW_HEIGHT = 620;
/** Rounding and OS chrome make exact height matches unreliable. */
const HEIGHT_MATCH_TOLERANCE_PX = 3;

interface StoredFrame {
	x: number;
	y: number;
	width?: number;
	height?: number;
}

function isFiniteNumber(value: unknown): value is number {
	return typeof value === "number" && Number.isFinite(value);
}

function readStoredFrame(): StoredFrame | null {
	try {
		const raw = window.localStorage.getItem(FRAME_STORAGE_KEY);
		if (!raw) return null;
		const parsed: unknown = JSON.parse(raw);
		if (!parsed || typeof parsed !== "object") return null;
		const frame: Record<string, unknown> = { ...parsed };
		if (!isFiniteNumber(frame.x) || !isFiniteNumber(frame.y)) return null;
		return {
			x: frame.x,
			y: frame.y,
			width: isFiniteNumber(frame.width) ? frame.width : undefined,
			height: isFiniteNumber(frame.height) ? frame.height : undefined,
		};
	} catch {
		return null;
	}
}

function writeStoredFrame(frame: StoredFrame) {
	try {
		window.localStorage.setItem(FRAME_STORAGE_KEY, JSON.stringify(frame));
	} catch {
		// A full or disabled store only costs us the remembered position.
	}
}

function reportFrameError(action: string) {
	return (cause: unknown) => console.error(`Quick Note window failed to ${action}`, cause);
}

function clampWindowHeight(height: number): number {
	const screenLimit = Math.round(window.screen.availHeight * 0.7);
	const maxHeight = Math.max(MIN_WINDOW_HEIGHT, Math.min(MAX_WINDOW_HEIGHT, screenLimit));
	return Math.round(Math.min(maxHeight, Math.max(MIN_WINDOW_HEIGHT, height)));
}

interface QuickNoteWindowFrameOptions {
	/** Scroll host whose natural height drives the window height. */
	editorAreaElement: HTMLElement | null;
	/** Editor content root; changes here are what make the area grow. */
	contentElement: HTMLElement | null;
}

/**
 * Keeps the floating panel where the user left it and sized to its content.
 * The OS window is an external system, so all of this lives in effects.
 */
export function useQuickNoteWindowFrame({
	editorAreaElement,
	contentElement,
}: QuickNoteWindowFrameOptions) {
	const [windowFocused, setWindowFocused] = useState(true);
	const storedFrameRef = useRef<StoredFrame | null>(null);
	const manualSizeRef = useRef(false);
	const autoHeightRef = useRef<number | null>(null);

	useEffect(() => {
		const appWindow = getCurrentWindow();
		const stored = readStoredFrame();
		storedFrameRef.current = stored;
		if (!stored) return;
		manualSizeRef.current = stored.width !== undefined;
		appWindow
			.setPosition(new PhysicalPosition(stored.x, stored.y))
			.catch(reportFrameError("restore position"));
		if (stored.width !== undefined && stored.height !== undefined) {
			appWindow
				.setSize(new LogicalSize(stored.width, stored.height))
				.catch(reportFrameError("restore size"));
		}
	}, []);

	useEffect(() => {
		const appWindow = getCurrentWindow();
		const unlistenPromises = [
			appWindow.onMoved(({ payload }) => {
				storedFrameRef.current = {
					...storedFrameRef.current,
					x: payload.x,
					y: payload.y,
				};
				writeStoredFrame(storedFrameRef.current);
			}),
			appWindow.onResized(({ payload }) => {
				const size = payload.toLogical(window.devicePixelRatio);
				const autoHeight = autoHeightRef.current;
				const isAutoResize =
					autoHeight !== null && Math.abs(size.height - autoHeight) <= HEIGHT_MATCH_TOLERANCE_PX;
				if (isAutoResize) return;
				manualSizeRef.current = true;
				void (async () => {
					let x = storedFrameRef.current?.x;
					let y = storedFrameRef.current?.y;
					// Never invent (0, 0) — that pins the next launch to the
					// desktop origin when the user resizes before moving.
					if (!isFiniteNumber(x) || !isFiniteNumber(y)) {
						try {
							const position = await appWindow.outerPosition();
							x = position.x;
							y = position.y;
						} catch {
							return;
						}
					}
					storedFrameRef.current = {
						x,
						y,
						width: size.width,
						height: size.height,
					};
					writeStoredFrame(storedFrameRef.current);
				})();
			}),
			appWindow.onFocusChanged(({ payload }) => setWindowFocused(payload)),
		];

		return () => {
			for (const pending of unlistenPromises) {
				void pending.then((unlisten) => unlisten()).catch(() => {});
			}
		};
	}, []);

	useEffect(() => {
		if (!editorAreaElement || !contentElement) return;
		const appWindow = getCurrentWindow();

		const fitWindowToContent = () => {
			if (manualSizeRef.current) return;
			const chromeHeight = window.innerHeight - editorAreaElement.clientHeight;
			// Measure content, not the scroll host — scrollHeight of a host that
			// already fits content equals clientHeight, so the window never shrinks.
			const nextHeight = clampWindowHeight(chromeHeight + contentElement.scrollHeight);
			if (Math.abs(nextHeight - window.innerHeight) <= HEIGHT_MATCH_TOLERANCE_PX) {
				return;
			}
			autoHeightRef.current = nextHeight;
			appWindow
				.setSize(new LogicalSize(window.innerWidth, nextHeight))
				.catch(reportFrameError("fit to content"));
		};

		const observer = new ResizeObserver(fitWindowToContent);
		observer.observe(contentElement);
		fitWindowToContent();
		return () => observer.disconnect();
	}, [contentElement, editorAreaElement]);

	return { windowFocused };
}
