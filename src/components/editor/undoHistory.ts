import type { Editor } from "@tiptap/core";
import { redoDepth, undoDepth } from "@tiptap/pm/history";

export function clearUndoHistory(editor: Editor) {
	const { state } = editor;
	if (undoDepth(state) === 0 && redoDepth(state) === 0) return;
	const stateWithoutHistory = editor.unregisterPlugin("history");
	if (!stateWithoutHistory) return;
	editor.view.updateState(stateWithoutHistory.reconfigure({ plugins: state.plugins }));
}
