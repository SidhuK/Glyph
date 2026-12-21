import { Extension } from "@tiptap/core";
import type { Node as ProseMirrorNode } from "@tiptap/pm/model";
import { type EditorState, Plugin, PluginKey, type Transaction } from "@tiptap/pm/state";
import { Mapping, ReplaceStep } from "@tiptap/pm/transform";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { prefersReducedMotion } from "../../../lib/motionPreferences";
import { changedRangesFromTransactions, visitNodesInRanges } from "./changedRanges";
import { parseCalloutMarker } from "./calloutDecorations";

const BLOCK_UNFOLD_KEY = new PluginKey<BlockUnfoldState>("glyph-block-unfold");
const UNFOLD_SETTLE_MS = 600;
const STRUCTURAL_NODE_NAMES = new Set(["table", "codeBlock", "blockMath"]);

let nextUnfoldId = 0;

interface Unfold {
	id: string;
	pos: number;
}

interface BlockUnfoldState {
	unfolds: Unfold[];
	decorations: DecorationSet;
}

type BlockUnfoldMeta = { kind: "start"; unfolds: Unfold[] } | { kind: "finish"; id: string };

function isBlockUnfoldMeta(value: unknown): value is BlockUnfoldMeta {
	if (!value || typeof value !== "object" || !("kind" in value)) return false;
	if (value.kind === "finish") return "id" in value && typeof value.id === "string";
	return value.kind === "start" && "unfolds" in value && Array.isArray(value.unfolds);
}

function isStructuralBlock(node: ProseMirrorNode): boolean {
	if (STRUCTURAL_NODE_NAMES.has(node.type.name)) return true;
	if (node.type.name !== "blockquote") return false;
	return parseCalloutMarker(node.firstChild?.textContent ?? "") !== null;
}

function replacesWholeDoc(transactions: readonly Transaction[]): boolean {
	return transactions.some((tr) =>
		tr.steps.some(
			(step) =>
				step instanceof ReplaceStep && step.from === 0 && step.to === tr.before.content.size,
		),
	);
}

function insertedStructuralBlocks(
	transactions: readonly Transaction[],
	newState: EditorState,
): Unfold[] {
	const mapping = new Mapping();
	for (const transaction of transactions) mapping.appendMapping(transaction.mapping);
	const inverse = mapping.invert();
	const { from: selectionFrom } = newState.selection;
	const unfolds: Unfold[] = [];
	const ranges = changedRangesFromTransactions(transactions, newState.doc.content.size);
	visitNodesInRanges(newState, ranges, (node, pos) => {
		if (!node.isBlock || unfolds.length) return false;
		if (!isStructuralBlock(node)) return;
		const end = pos + node.nodeSize;
		const wasCreated = inverse.map(pos, 1) >= inverse.map(end, -1);
		const holdsCursor = selectionFrom >= pos && selectionFrom <= end + 1;
		if (wasCreated && holdsCursor) unfolds.push({ id: `unfold-${String(nextUnfoldId++)}`, pos });
		return false;
	});
	return unfolds;
}

function unfoldDecorations(doc: ProseMirrorNode, unfolds: readonly Unfold[]): DecorationSet {
	const decorations: Decoration[] = [];
	for (const { pos } of unfolds) {
		const node = doc.nodeAt(pos);
		if (node)
			decorations.push(Decoration.node(pos, pos + node.nodeSize, { class: "is-unfolding" }));
	}
	return DecorationSet.create(doc, decorations);
}

export const BlockUnfold = Extension.create({
	name: "block-unfold",
	addProseMirrorPlugins() {
		return [
			new Plugin<BlockUnfoldState>({
				key: BLOCK_UNFOLD_KEY,
				state: {
					init: () => ({ unfolds: [], decorations: DecorationSet.empty }),
					apply(tr, previous) {
						const rawMeta: unknown = tr.getMeta(BLOCK_UNFOLD_KEY);
						const meta = isBlockUnfoldMeta(rawMeta) ? rawMeta : undefined;
						if (!tr.docChanged && !meta) return previous;
						let unfolds = previous.unfolds.map((unfold) => ({
							...unfold,
							pos: tr.mapping.map(unfold.pos),
						}));
						if (meta?.kind === "start") unfolds = [...unfolds, ...meta.unfolds];
						if (meta?.kind === "finish")
							unfolds = unfolds.filter((unfold) => unfold.id !== meta.id);
						return { unfolds, decorations: unfoldDecorations(tr.doc, unfolds) };
					},
				},
				appendTransaction(transactions, _oldState, newState) {
					if (prefersReducedMotion() || !transactions.some((tr) => tr.docChanged)) return null;
					if (replacesWholeDoc(transactions)) return null;
					const unfolds = insertedStructuralBlocks(transactions, newState);
					if (!unfolds.length) return null;
					return newState.tr.setMeta(BLOCK_UNFOLD_KEY, {
						kind: "start",
						unfolds,
					} satisfies BlockUnfoldMeta);
				},
				view() {
					const timers = new Map<string, ReturnType<typeof setTimeout>>();
					return {
						update(view) {
							for (const { id } of BLOCK_UNFOLD_KEY.getState(view.state)?.unfolds ?? []) {
								if (timers.has(id)) continue;
								const finish = () => {
									timers.delete(id);
									if (view.isDestroyed) return;
									view.dispatch(
										view.state.tr.setMeta(BLOCK_UNFOLD_KEY, {
											kind: "finish",
											id,
										} satisfies BlockUnfoldMeta),
									);
								};
								timers.set(id, setTimeout(finish, UNFOLD_SETTLE_MS));
							}
						},
						destroy() {
							for (const timer of timers.values()) clearTimeout(timer);
							timers.clear();
						},
					};
				},
				props: {
					decorations(state) {
						return BLOCK_UNFOLD_KEY.getState(state)?.decorations ?? DecorationSet.empty;
					},
				},
			}),
		];
	},
});
