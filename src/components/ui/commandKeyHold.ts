import { useSyncExternalStore } from "react";

const COMMAND_HOLD_DELAY_MS = 500;

const listeners = new Set<() => void>();
let held = false;
let holdTimer: number | null = null;

function setHeld(next: boolean) {
	if (held === next) return;
	held = next;
	for (const listener of listeners) listener();
}

function cancelHold() {
	if (holdTimer !== null) window.clearTimeout(holdTimer);
	holdTimer = null;
	setHeld(false);
}

function handleKeyDown(event: KeyboardEvent) {
	if (event.key !== "Meta") {
		if (holdTimer !== null) cancelHold();
		return;
	}
	if (event.repeat || holdTimer !== null || held) return;
	holdTimer = window.setTimeout(() => {
		holdTimer = null;
		setHeld(true);
	}, COMMAND_HOLD_DELAY_MS);
}

function handleKeyUp(event: KeyboardEvent) {
	if (event.key === "Meta") cancelHold();
}

function subscribe(listener: () => void) {
	if (listeners.size === 0) {
		window.addEventListener("keydown", handleKeyDown, true);
		window.addEventListener("keyup", handleKeyUp, true);
		window.addEventListener("blur", cancelHold);
	}
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
		if (listeners.size > 0) return;
		window.removeEventListener("keydown", handleKeyDown, true);
		window.removeEventListener("keyup", handleKeyUp, true);
		window.removeEventListener("blur", cancelHold);
		cancelHold();
	};
}

const getHeld = () => held;
const getServerHeld = () => false;

export function useCommandKeyHeld(enabled: boolean): boolean {
	const value = useSyncExternalStore(enabled ? subscribe : subscribeNever, getHeld, getServerHeld);
	return enabled && value;
}

function subscribeNever() {
	return () => {};
}
