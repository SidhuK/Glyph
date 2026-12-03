import type { Editor, JSONContent } from "@tiptap/core";
import { Selection } from "@tiptap/pm/state";
import { innermostListItemDepth, isEmptyListItem, isListNodeName } from "./listNodes";

export function pasteListItemsAsSiblings(editor: Editor, content: readonly JSONContent[]): boolean {
	const [pasted] = content;
	if (content.length !== 1 || !pasted || !isListNodeName(pasted.type)) return false;
	const tr = editor.state.tr;
	if (!tr.selection.$from.sameParent(tr.selection.$to)) return false;
	if (!tr.selection.empty) tr.deleteSelection();

	const { $from } = tr.selection;
	const itemDepth = innermostListItemDepth($from);
	if (itemDepth === null) return false;
	const list = $from.node(itemDepth - 1);
	if (list.type.name !== pasted.type) return false;

	const items = editor.schema.nodeFromJSON(pasted).content;
	const item = $from.node(itemDepth);
	const itemIndex = $from.index(itemDepth - 1);
	const itemPos = $from.before(itemDepth);
	const replaceItem = isEmptyListItem(item);
	const fromIndex = replaceItem ? itemIndex : itemIndex + 1;
	if (!list.canReplace(fromIndex, itemIndex + 1, items)) return false;

	const from = replaceItem ? itemPos : itemPos + item.nodeSize;
	tr.replaceWith(from, itemPos + item.nodeSize, items);
	tr.setSelection(Selection.near(tr.doc.resolve(from + items.size), -1)).scrollIntoView();
	editor.view.dispatch(tr);
	return true;
}
