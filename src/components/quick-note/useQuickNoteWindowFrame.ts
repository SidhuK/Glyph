import {
	LogicalPosition,
	LogicalSize,
	type Monitor,
	type Window as TauriWindow,
	availableMonitors,
	getCurrentWindow,
} from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";

const FRAME_STORAGE_KEY = "glyph.quickNote.logicalFrame";
const MIN_WINDOW_HEIGHT = 210;
const MAX_WINDOW_HEIGHT = 620;
/** Rounding and OS chrome make exact size matches unreliable. */
const SIZE_MATCH_TOLERANCE_PX = 3;
const MIN_VISIBLE_WIDTH = 200;
const MIN_VISIBLE_HEIGHT = 80;
const MAX_PENDING_AUTO_SIZES = 8;

interface StoredFrame {
	x: number;
	y: number;
	width?: number;
	height?: number;
}

interface AutoSize {
	width: number;
	height: number;
}

function overlap(start: number, length: number, otherStart: number, otherLength: number) {
	return Math.min(start + length, otherStart + otherLength) - Math.max(start, otherStart);
}

function isFrameVisible(frame: StoredFrame, monitors: Monitor[]): boolean {
	return monitors.some((monitor) => {
		const position = monitor.position.toLogical(monitor.scaleFactor);
		const size = monitor.size.toLogical(monitor.scaleFactor);
		const width = frame.width ?? window.innerWidth;
		const height = frame.height ?? window.innerHeight;
		return (
			overlap(frame.x, width, position.x, size.width) >= MIN_VISIBLE_WIDTH &&
			overlap(frame.y, height, position.y, size.height) >= MIN_VISIBLE_HEIGHT
		);
	});
}

async function restoreFrame(appWindow: TauriWindow, frame: StoredFrame) {
	if (frame.width !== undefined && frame.height !== undefined) {
		await appWindow.setSize(new LogicalSize(frame.width, frame.height));
	}
	if (isFrameVisible(frame, await availableMonitors())) {
		await appWindow.setPosition(new LogicalPosition(frame.x, frame.y));
	}
}

function findAutoSize(size: LogicalSize, autoSizes: AutoSize[]): number {
	return autoSizes.findIndex(
		(autoSize) =>
			Math.abs(size.width - autoSize.width) <= SIZE_MATCH_TOLERANCE_PX &&
			Math.abs(size.height - autoSize.height) <= SIZE_MATCH_TOLERANCE_PX,
	);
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
	const pendingAutoSizesRef = useRef<AutoSize[]>([]);
	const lastAutoHeightRef = useRef<number | null>(null);
	const lastReportedSizeRef = useRef<AutoSize | null>(null);

	useEffect(() => {
		const stored = readStoredFrame();
		storedFrameRef.current = stored;
		if (!stored) return;
		manualSizeRef.current = stored.width !== undefined;
		restoreFrame(getCurrentWindow(), stored).catch(reportFrameError("restore its frame"));
	}, []);

	useEffect(() => {
		const appWindow = getCurrentWindow();
		const unlistenPromises = [
			appWindow.onMoved(({ payload }) => {
				const position = payload.toLogical(window.devicePixelRatio);
				storedFrameRef.current = {
					...storedFrameRef.current,
					x: position.x,
					y: position.y,
				};
				writeStoredFrame(storedFrameRef.current);
			}),
			appWindow.onResized(({ payload }) => {
				const size = payload.toLogical(window.devicePixelRatio);
				const previousSize = lastReportedSizeRef.current;
				lastReportedSizeRef.current = { width: size.width, height: size.height };
				if (
					!manualSizeRef.current &&
					previousSize?.width === size.width &&
					previousSize.height === size.height
				) {
					return;
				}
				const pendingIndex = findAutoSize(size, pendingAutoSizesRef.current);
				if (!manualSizeRef.current && pendingIndex !== -1) {
					pendingAutoSizesRef.current = pendingAutoSizesRef.current.filter(
						(_, index) => index !== pendingIndex,
					);
					return;
				}
				manualSizeRef.current = true;
				void (async () => {
					let x = storedFrameRef.current?.x;
					let y = storedFrameRef.current?.y;
					// Never invent (0, 0) — that pins the next launch to the
					// desktop origin when the user resizes before moving.
					if (!isFiniteNumber(x) || !isFiniteNumber(y)) {
						try {
							const position = (await appWindow.outerPosition()).toLogical(window.devicePixelRatio);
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
			if (
				[window.innerHeight, lastAutoHeightRef.current ?? Number.NaN].some(
					(height) => Math.abs(nextHeight - height) <= SIZE_MATCH_TOLERANCE_PX,
				)
			) {
				return;
			}
			const autoSize = { width: window.innerWidth, height: nextHeight };
			lastAutoHeightRef.current = nextHeight;
			pendingAutoSizesRef.current = [
				...pendingAutoSizesRef.current.slice(1 - MAX_PENDING_AUTO_SIZES),
				autoSize,
			];
			appWindow
				.setSize(new LogicalSize(autoSize.width, autoSize.height))
				.catch(reportFrameError("fit to content"));
		};

		const observer = new ResizeObserver(fitWindowToContent);
		observer.observe(contentElement);
		fitWindowToContent();
		return () => observer.disconnect();
	}, [contentElement, editorAreaElement]);

	return { windowFocused };
}
