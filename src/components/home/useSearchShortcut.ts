import { useCallback, useRef } from "react";
import { isEditableTarget } from "../../utils/keyboard";
import { isFolioFilterShortcut } from "../folio/FolioFilterField";

function isControlFind(event: KeyboardEvent): boolean {
	return (
		event.ctrlKey &&
		!event.metaKey &&
		!event.altKey &&
		!event.shiftKey &&
		event.key.toLowerCase() === "f" &&
		!isEditableTarget(event.target)
	);
}

function belongsElsewhere(target: EventTarget | null, frame: HTMLElement): boolean {
	return (
		target instanceof Element &&
		!frame.contains(target) &&
		(isEditableTarget(target) || target.closest('[role="dialog"]') !== null)
	);
}

export function useSearchShortcut(focused: boolean) {
	const searchInput = useRef<HTMLInputElement>(null);
	const frame = useCallback(
		(node: HTMLElement | null) => {
			if (!node || !focused) return;
			const focusSearch = (event: KeyboardEvent) => {
				if (event.defaultPrevented || belongsElsewhere(event.target, node)) return;
				if (!isFolioFilterShortcut(event) && !isControlFind(event)) return;
				event.preventDefault();
				searchInput.current?.focus({ preventScroll: true });
				searchInput.current?.select();
			};
			window.addEventListener("keydown", focusSearch);
			return () => window.removeEventListener("keydown", focusSearch);
		},
		[focused],
	);
	return { frame, searchInput };
}
