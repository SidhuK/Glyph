import type { Node as ProseMirrorNode, ResolvedPos } from "@tiptap/pm/model";

const LIST_NODE_NAMES: ReadonlySet<string> = new Set(["bulletList", "orderedList", "taskList"]);
const LIST_ITEM_NODE_NAMES: ReadonlySet<string> = new Set(["listItem", "taskItem"]);

export function isListNodeName(name: string | undefined): boolean {
	return name !== undefined && LIST_NODE_NAMES.has(name);
}

export function isListItemNode(node: ProseMirrorNode): boolean {
	return LIST_ITEM_NODE_NAMES.has(node.type.name);
}

export function isEmptyListItem(item: ProseMirrorNode): boolean {
	const { firstChild } = item;
	return item.childCount === 1 && !!firstChild?.isTextblock && firstChild.content.size === 0;
}

export function areJoinableLists(
	before: ProseMirrorNode | null | undefined,
	after: ProseMirrorNode | null | undefined,
): boolean {
	if (!before || !after || before.type !== after.type || !isListNodeName(before.type.name)) {
		return false;
	}
	return Object.keys(before.attrs).every(
		(key) => key === "start" || before.attrs[key] === after.attrs[key],
	);
}

export function innermostListItemDepth($pos: ResolvedPos): number | null {
	for (let depth = $pos.depth; depth > 0; depth -= 1) {
		if (isListItemNode($pos.node(depth))) return depth;
	}
	return null;
}

export function isInsideNestedListItem($pos: ResolvedPos): boolean {
	const itemDepth = innermostListItemDepth($pos);
	if (itemDepth === null || itemDepth < 2) return false;
	return isListItemNode($pos.node(itemDepth - 2));
}
