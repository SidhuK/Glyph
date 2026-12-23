import type { AppState } from "@excalidraw/excalidraw/types";

export function showsPanningHint(appState: AppState): boolean {
	return (
		appState.activeTool.type === "selection" &&
		Object.keys(appState.selectedElementIds).length === 0 &&
		!appState.selectionElement &&
		!appState.editingTextElement &&
		!appState.croppingElementId &&
		appState.searchMatches.length === 0
	);
}
