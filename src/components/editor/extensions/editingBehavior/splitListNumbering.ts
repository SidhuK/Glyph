import type { Node as ProseMirrorNode, NodeType } from "@tiptap/pm/model";
import type { Mapping } from "@tiptap/pm/transform";

function enclosingListPosAfterItsStart(
	doc: ProseMirrorNode,
	pos: number,
	listType: NodeType,
): number | null {
	const $pos = doc.resolve(pos);
	for (let depth = $pos.depth; depth > 0; depth -= 1) {
		if ($pos.node(depth).type !== listType) continue;
		return pos > $pos.start(depth) ? $pos.before(depth) : null;
	}
	return null;
}

function areSiblingPositions(doc: ProseMirrorNode, a: number, b: number): boolean {
	const $a = doc.resolve(a);
	const $b = doc.resolve(b);
	return $a.depth === $b.depth && $a.start() === $b.start();
}

function isNumberedList(list: ProseMirrorNode): boolean {
	if (list.type.name === "orderedList") return true;
	return list.type.name === "taskList" && list.attrs.ordered === true;
}

export function continuedStartForSplitList(
	list: ProseMirrorNode,
	pos: number,
	oldDoc: ProseMirrorNode,
	newDoc: ProseMirrorNode,
	mapping: Mapping,
): number | null {
	if (!isNumberedList(list)) return null;
	const oldPos = mapping.invert().map(pos, 1);
	const oldListPos = enclosingListPosAfterItsStart(oldDoc, oldPos, list.type);
	if (oldListPos === null) return null;
	const leadingPos = mapping.map(oldListPos, -1);
	const leading = newDoc.nodeAt(leadingPos);
	if (!leading || leading.type !== list.type || leadingPos >= pos) return null;
	if (!areSiblingPositions(newDoc, leadingPos, pos)) return null;
	const leadingStart: unknown = leading.attrs.start;
	return typeof leadingStart === "number" ? leadingStart + leading.childCount : null;
}
