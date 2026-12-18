import { useCallback, useRef, useState } from "react";

export const UNDO_NOTICE_MS = 5000;

type UndoNoticeKind = "completed" | "updated";

export interface UndoNotice {
	kind: UndoNoticeKind;
	undo: () => void;
}

export interface ShownUndoNotice extends UndoNotice {
	id: number;
}

interface UndoCountdown {
	timer: number | null;
	deadline: number;
	remaining: number;
}

export function useUndoNotice() {
	const [notices, setNotices] = useState<ShownUndoNotice[]>([]);
	const countdownsRef = useRef(new Map<number, UndoCountdown>());
	const nextIdRef = useRef(0);
	const pausedRef = useRef(false);

	const clearTimer = useCallback(() => {
		for (const countdown of countdownsRef.current.values()) {
			if (countdown.timer !== null) window.clearTimeout(countdown.timer);
		}
		countdownsRef.current.clear();
	}, []);

	const dismiss = (id: number) => {
		const countdown = countdownsRef.current.get(id);
		if (countdown?.timer != null) window.clearTimeout(countdown.timer);
		countdownsRef.current.delete(id);
		setNotices((current) => current.filter((notice) => notice.id !== id));
	};

	const startCountdown = (id: number, countdown: UndoCountdown) => {
		countdown.deadline = performance.now() + countdown.remaining;
		countdown.timer = window.setTimeout(() => dismiss(id), countdown.remaining);
	};

	const show = (next: UndoNotice) => {
		const id = nextIdRef.current++;
		const countdown: UndoCountdown = { timer: null, deadline: 0, remaining: UNDO_NOTICE_MS };
		countdownsRef.current.set(id, countdown);
		if (!pausedRef.current) startCountdown(id, countdown);
		setNotices((current) => [{ ...next, id }, ...current]);
	};

	const pause = () => {
		pausedRef.current = true;
		const now = performance.now();
		for (const countdown of countdownsRef.current.values()) {
			if (countdown.timer === null) continue;
			window.clearTimeout(countdown.timer);
			countdown.timer = null;
			countdown.remaining = Math.max(countdown.deadline - now, 0);
		}
	};

	const resume = () => {
		pausedRef.current = false;
		for (const [id, countdown] of countdownsRef.current) {
			if (countdown.timer === null) startCountdown(id, countdown);
		}
	};

	return { notices, show, dismiss, pause, resume, clearTimer };
}
