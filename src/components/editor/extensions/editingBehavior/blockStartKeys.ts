import { type Editor, Extension } from "@tiptap/core";
import { Selection } from "@tiptap/pm/state";
import { isEmptyListItem, isListItemNode, isListNodeName } from "./listNodes";

const BLOCK_START_KEYS_PRIORITY = 110;

function backspaceAtBlockStart(editor: Editor): boolean {
	const { empty, $from } = editor.state.selection;
	if (!empty || $from.parentOffset !== 0) return false;
	const blockName = $from.parent.type.name;
	if (blockName !== "heading" && blockName !== "codeBlock") return false;
	if (editor.commands.undoInputRule()) return true;
	if (blockName === "codeBlock" && $from.parent.content.size > 0) return true;
	return editor.commands.setNode("paragraph");
}

function backspaceEmptyParagraphAfterList(editor: Editor): boolean {
	const { empty, $from } = editor.state.selection;
	const paragraph = $from.parent;
	if (!empty || paragraph.type.name !== "paragraph" || paragraph.content.size !== 0) return false;
	if ($from.depth < 1) return false;
	const index = $from.index($from.depth - 1);
	const previous = index > 0 ? $from.node($from.depth - 1).child(index - 1) : null;
	if (!previous || !isListNodeName(previous.type.name)) return false;
	const paragraphPos = $from.before();
	return editor.commands.command(({ tr, dispatch }) => {
		if (!dispatch) return true;
		tr.delete(paragraphPos, paragraphPos + paragraph.nodeSize);
		tr.setSelection(Selection.near(tr.doc.resolve(paragraphPos), -1));
		tr.scrollIntoView();
		return true;
	});
}

function deleteEmptyListItemBeforeSibling(editor: Editor): boolean {
	const { empty, $from } = editor.state.selection;
	if (!empty || $from.depth < 3) return false;
	const itemDepth = $from.depth - 1;
	const item = $from.node(itemDepth);
	if (!isListItemNode(item) || !isEmptyListItem(item)) return false;
	const list = $from.node(itemDepth - 1);
	if ($from.index(itemDepth - 1) >= list.childCount - 1) return false;
	const itemPos = $from.before(itemDepth);
	return editor.commands.command(({ tr, dispatch }) => {
		if (!dispatch) return true;
		tr.delete(itemPos, itemPos + item.nodeSize);
		const next = Selection.findFrom(tr.doc.resolve(itemPos), 1, true);
		if (next) tr.setSelection(next);
		tr.scrollIntoView();
		return true;
	});
}

export const BlockStartKeys = Extension.create({
	name: "blockStartKeys",
	priority: BLOCK_START_KEYS_PRIORITY,
	addKeyboardShortcuts() {
		return {
			Backspace: ({ editor }) =>
				backspaceAtBlockStart(editor) || backspaceEmptyParagraphAfterList(editor),
			Delete: ({ editor }) => deleteEmptyListItemBeforeSibling(editor),
		};
	},
});
