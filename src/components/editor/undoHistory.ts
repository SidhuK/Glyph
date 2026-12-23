import type { Editor } from "@tiptap/core";
import { redoDepth, undoDepth } from "@tiptap/pm/history";

export function hasUndoHistory({ state }: Editor): boolean {
	return undoDepth(state) > 0 || redoDepth(state) > 0;
}

export function clearUndoHistory(editor: Editor) {
	if (!hasUndoHistory(editor)) return;
	const { plugins } = editor.state;
	const stateWithoutHistory = editor.unregisterPlugin("history");
	if (!stateWithoutHistory) return;
	editor.view.updateState(stateWithoutHistory.reconfigure({ plugins }));
}
