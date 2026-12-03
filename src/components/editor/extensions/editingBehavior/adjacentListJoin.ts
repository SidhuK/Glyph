import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { canJoin } from "@tiptap/pm/transform";
import { changedRangesFromTransactions, visitNodesInRanges } from "../changedRanges";
import { areJoinableLists, isListNodeName } from "./listNodes";
import { continuedStartForSplitList } from "./splitListNumbering";
import { composedMapping, isUserDocumentEdit } from "./transactionScope";

export const AdjacentListJoin = Extension.create({
	name: "adjacentListJoin",
	addProseMirrorPlugins() {
		return [
			new Plugin({
				key: new PluginKey("adjacent-list-join"),
				appendTransaction(transactions, oldState, newState) {
					if (!isUserDocumentEdit(transactions)) return null;
					const ranges = changedRangesFromTransactions(transactions, newState.doc.content.size);
					const mapping = composedMapping(transactions);
					const tr = newState.tr;
					const joinPositions = new Set<number>();

					const touched = (pos: number) =>
						ranges.some((range) => pos >= range.from && pos <= range.to);

					visitNodesInRanges(newState, ranges, (node, pos, parent, index) => {
						if (!parent || !isListNodeName(node.type.name)) return;
						const end = pos + node.nodeSize;
						if (touched(pos) && areJoinableLists(parent.maybeChild(index - 1), node)) {
							joinPositions.add(pos);
						}
						if (touched(end) && areJoinableLists(node, parent.maybeChild(index + 1))) {
							joinPositions.add(end);
						}
						if (!touched(pos)) return;
						const start = continuedStartForSplitList(
							node,
							pos,
							oldState.doc,
							newState.doc,
							mapping,
						);
						if (start !== null && node.attrs.start !== start) {
							tr.setNodeAttribute(pos, "start", start);
						}
					});

					for (const pos of [...joinPositions].sort((a, b) => b - a)) {
						if (canJoin(tr.doc, pos)) tr.join(pos);
					}
					return tr.docChanged ? tr : null;
				},
			}),
		];
	},
});
