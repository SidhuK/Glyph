import { useRef } from "react";
import { prefersReducedMotion } from "../../lib/motionPreferences";
import { EASE_OUT_QUINT } from "../ui/animations";
import type { SidebarView } from "./SidebarViewStrip";

const PANE_SLIDE_MS = 220;
const PANE_SLIDE_PX = 12;
const FIXED_VIEW_ORDER = ["files", "pinned", "tags", "recents"] as const;

function viewOrder(view: SidebarView, folderTabs: readonly string[]): number {
	if (view.kind === "folder") return FIXED_VIEW_ORDER.length + folderTabs.indexOf(view.path);
	return FIXED_VIEW_ORDER.indexOf(view.kind);
}

function sameView(a: SidebarView, b: SidebarView): boolean {
	if (a.kind === "folder" && b.kind === "folder") return a.path === b.path;
	return a.kind === b.kind;
}

export function useSidebarPaneSlide(activeView: SidebarView, folderTabs: readonly string[]) {
	const paneRef = useRef<HTMLDivElement | null>(null);
	const slideTo = (nextView: SidebarView) => {
		const pane = paneRef.current;
		if (!pane || sameView(activeView, nextView)) return;
		const direction = viewOrder(nextView, folderTabs) > viewOrder(activeView, folderTabs) ? 1 : -1;
		const reduce = prefersReducedMotion();
		pane.animate(
			[
				{
					opacity: 0,
					transform: reduce ? "none" : `translateX(${String(direction * PANE_SLIDE_PX)}px)`,
				},
				{ opacity: 1, transform: "none" },
			],
			{
				duration: reduce ? 150 : PANE_SLIDE_MS,
				easing: `cubic-bezier(${EASE_OUT_QUINT.join(", ")})`,
			},
		);
	};
	return { paneRef, slideTo };
}
