import { Extension } from "@tiptap/core";
import { Fragment, type Node as ProseMirrorNode, type Schema } from "@tiptap/pm/model";
import { Plugin, PluginKey, TextSelection } from "@tiptap/pm/state";
import { isDoneStatusChar } from "../../../../lib/taskFields/taskStatus";
import { isUserDocumentEdit } from "./transactionScope";

const TASK_PREFIX_PATTERN = /^\[([ xX/-])\]\s+/;
const TASK_TEXT_OFFSET_IN_TASK_LIST = 3;

interface TaskShortcutMatch {
	itemIndex: number;
	list: ProseMirrorNode;
	listPos: number;
	prefixLength: number;
	status: string;
}

function findTaskShortcut(
	doc: ProseMirrorNode,
	paragraph: ProseMirrorNode,
	pos: number,
): TaskShortcutMatch | null {
	const prefix = paragraph.firstChild;
	if (prefix?.marks.some((mark) => mark.type.spec.code)) return null;
	const match = prefix?.text?.match(TASK_PREFIX_PATTERN);
	if (!match) return null;
	const $paragraph = doc.resolve(pos);
	const listDepth = $paragraph.depth - 1;
	if (listDepth < 1 || $paragraph.parent.type.name !== "listItem" || $paragraph.index() !== 0) {
		return null;
	}
	const list = $paragraph.node(listDepth);
	if (list.type.name !== "bulletList") return null;
	return {
		itemIndex: $paragraph.index(listDepth),
		list,
		listPos: $paragraph.before(listDepth),
		prefixLength: match[0].length,
		status: match[1] ?? " ",
	};
}

function childrenBetween(node: ProseMirrorNode, from: number, to: number): Fragment {
	const children: ProseMirrorNode[] = [];
	node.forEach((child, _offset, index) => {
		if (index >= from && index < to) children.push(child);
	});
	return Fragment.fromArray(children);
}

function taskShortcutReplacement(schema: Schema, match: TaskShortcutMatch) {
	const { itemIndex, list, prefixLength, status } = match;
	const item = list.child(itemIndex);
	const paragraph = item.child(0);
	const taskContent = Fragment.from(paragraph.copy(paragraph.content.cut(prefixLength))).append(
		item.content.cut(paragraph.nodeSize),
	);
	const task = schema.nodes.taskItem.create(
		{ checked: isDoneStatusChar(status), status },
		taskContent,
	);
	const before = childrenBetween(list, 0, itemIndex);
	const after = childrenBetween(list, itemIndex + 1, list.childCount);
	const leadingList = before.size ? list.copy(before) : null;
	const taskList = schema.nodes.taskList.create({ bullet: list.attrs.bullet }, task);
	const nodes = [leadingList, taskList];
	if (after.size) nodes.push(list.copy(after));
	return {
		fragment: Fragment.fromArray(nodes.filter((node) => node !== null)),
		taskTextOffset: (leadingList?.nodeSize ?? 0) + TASK_TEXT_OFFSET_IN_TASK_LIST,
	};
}

export const TaskListShortcut = Extension.create({
	name: "taskListShortcut",
	addProseMirrorPlugins() {
		return [
			new Plugin({
				key: new PluginKey("task-list-markdown-shortcut"),
				appendTransaction(transactions, _oldState, newState) {
					const { schema, selection } = newState;
					if (!schema.nodes.taskList || !schema.nodes.taskItem) return null;
					if (!selection.empty || !isUserDocumentEdit(transactions)) return null;
					const { $from } = selection;
					if ($from.parent.type.name !== "paragraph" || $from.depth < 1) return null;
					const match = findTaskShortcut(newState.doc, $from.parent, $from.before());
					if (!match || match.prefixLength !== $from.parentOffset) return null;

					const { fragment, taskTextOffset } = taskShortcutReplacement(schema, match);
					const tr = newState.tr.replaceWith(
						match.listPos,
						match.listPos + match.list.nodeSize,
						fragment,
					);
					return tr.setSelection(TextSelection.create(tr.doc, match.listPos + taskTextOffset));
				},
			}),
		];
	},
});
