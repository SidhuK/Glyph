import type { Node as ProseMirrorNode, NodeType } from "@tiptap/pm/model";
import { type EditorState, Plugin, PluginKey, type Transaction } from "@tiptap/pm/state";
import { Mapping } from "@tiptap/pm/transform";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { changedRangesFromTransactions, visitNodesInRanges } from "./changedRanges";

const TASK_INK_KEY = new PluginKey<TaskInkState>("glyph-task-ink");
const TASK_INK_CLASS = "taskInk";
const FINALE_MIN_TASKS = 3;
const FINALE_PULSE_MS = 220;
const FINALE_STAGGER_MS = 25;

let nextFinaleId = 0;

interface TaskFinale {
	id: string;
	listPos: number;
	durationMs: number;
}

interface TaskInkState {
	ink: DecorationSet;
	finale: TaskFinale | null;
	decorations: DecorationSet;
}

type TaskInkMeta = { kind: "finale"; finale: TaskFinale } | { kind: "finish"; id: string };

function isTaskInkMeta(value: unknown): value is TaskInkMeta {
	if (!value || typeof value !== "object" || !("kind" in value)) return false;
	if (value.kind === "finish") return "id" in value && typeof value.id === "string";
	return value.kind === "finale" && "finale" in value && typeof value.finale === "object";
}

function prefersReducedMotion(): boolean {
	return (
		typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches
	);
}

function inkRange(node: ProseMirrorNode, pos: number): { from: number; to: number } | null {
	const paragraph = node.firstChild;
	if (!paragraph || paragraph.type.name !== "paragraph" || paragraph.content.size === 0) {
		return null;
	}
	return { from: pos + 2, to: pos + 2 + paragraph.content.size };
}

function inkDecoration(node: ProseMirrorNode, pos: number): Decoration | null {
	const range = inkRange(node, pos);
	return range
		? Decoration.inline(range.from, range.to, { class: TASK_INK_CLASS }, { taskInk: true })
		: null;
}

function buildInk(doc: ProseMirrorNode, taskItemType: NodeType): DecorationSet {
	const decorations: Decoration[] = [];
	doc.descendants((node, pos) => {
		if (node.type !== taskItemType) return;
		const decoration = inkDecoration(node, pos);
		if (decoration) decorations.push(decoration);
	});
	return DecorationSet.create(doc, decorations);
}

function updateInk(tr: Transaction, previous: DecorationSet, taskItemType: NodeType) {
	let ink = previous.map(tr.mapping, tr.doc);
	const ranges = changedRangesFromTransactions([tr], tr.doc.content.size);
	for (const range of ranges) {
		ink = ink.remove(ink.find(range.from, range.to));
		tr.doc.nodesBetween(range.from, range.to, (node, pos) => {
			if (node.type !== taskItemType) return;
			const span = inkRange(node, pos);
			if (span) ink = ink.remove(ink.find(span.from, span.to));
			const decoration = inkDecoration(node, pos);
			if (decoration) ink = ink.add(tr.doc, [decoration]);
		});
	}
	return ink;
}

function finaleDecorations(doc: ProseMirrorNode, finale: TaskFinale | null): DecorationSet {
	const list = finale ? doc.nodeAt(finale.listPos) : null;
	if (!finale || !list) return DecorationSet.empty;
	const decorations: Decoration[] = [];
	list.forEach((item, offset, index) => {
		const from = finale.listPos + 1 + offset;
		decorations.push(
			Decoration.node(from, from + item.nodeSize, {
				class: "is-task-finale",
				style: `--task-finale-index: ${String(index)}`,
			}),
		);
	});
	return DecorationSet.create(doc, decorations);
}

function checkedCount(list: ProseMirrorNode, taskItemType: NodeType): number | null {
	let checked = 0;
	let tasks = 0;
	list.forEach((item) => {
		if (item.type !== taskItemType) return;
		tasks += 1;
		if (item.attrs.checked === true) checked += 1;
	});
	return tasks === list.childCount ? checked : null;
}

function findCompletedList(
	transactions: readonly Transaction[],
	oldState: EditorState,
	newState: EditorState,
	taskItemType: NodeType,
): number | null {
	const mapping = new Mapping();
	for (const transaction of transactions) mapping.appendMapping(transaction.mapping);
	const inverse = mapping.invert();
	let completedPos: number | null = null;
	const ranges = changedRangesFromTransactions(transactions, newState.doc.content.size);
	visitNodesInRanges(newState, ranges, (node, pos) => {
		if (completedPos !== null || node.childCount < FINALE_MIN_TASKS) return;
		if (checkedCount(node, taskItemType) !== node.childCount) return;
		const previous = oldState.doc.nodeAt(inverse.map(pos));
		if (!previous || previous.type !== node.type || previous.childCount !== node.childCount) return;
		if (checkedCount(previous, taskItemType) === node.childCount - 1) completedPos = pos;
	});
	return completedPos;
}

export function taskInkPlugin(taskItemType: NodeType): Plugin<TaskInkState> {
	return new Plugin<TaskInkState>({
		key: TASK_INK_KEY,
		state: {
			init: (_config, state) => {
				const ink = buildInk(state.doc, taskItemType);
				return { ink, finale: null, decorations: ink };
			},
			apply(tr, previous) {
				const rawMeta: unknown = tr.getMeta(TASK_INK_KEY);
				const meta = isTaskInkMeta(rawMeta) ? rawMeta : undefined;
				if (!tr.docChanged && !meta) return previous;
				const ink = tr.docChanged ? updateInk(tr, previous.ink, taskItemType) : previous.ink;
				let finale = previous.finale;
				if (finale && tr.docChanged)
					finale = { ...finale, listPos: tr.mapping.map(finale.listPos) };
				if (meta?.kind === "finale") finale = meta.finale;
				if (meta?.kind === "finish" && finale?.id === meta.id) finale = null;
				const pulse = finaleDecorations(tr.doc, finale);
				return { ink, finale, decorations: ink.add(tr.doc, pulse.find()) };
			},
		},
		appendTransaction(transactions, oldState, newState) {
			if (prefersReducedMotion() || !transactions.some((tr) => tr.docChanged)) return null;
			const listPos = findCompletedList(transactions, oldState, newState, taskItemType);
			const list = listPos === null ? null : newState.doc.nodeAt(listPos);
			if (listPos === null || !list) return null;
			const finale: TaskFinale = {
				id: `task-finale-${String(nextFinaleId++)}`,
				listPos,
				durationMs: FINALE_PULSE_MS + FINALE_STAGGER_MS * (list.childCount - 1),
			};
			return newState.tr.setMeta(TASK_INK_KEY, { kind: "finale", finale } satisfies TaskInkMeta);
		},
		view() {
			let activeId: string | null = null;
			let finishTimer: ReturnType<typeof setTimeout> | undefined;
			return {
				update(view) {
					const finale = TASK_INK_KEY.getState(view.state)?.finale ?? null;
					if (!finale || finale.id === activeId) return;
					activeId = finale.id;
					clearTimeout(finishTimer);
					finishTimer = setTimeout(() => {
						if (view.isDestroyed) return;
						view.dispatch(
							view.state.tr.setMeta(TASK_INK_KEY, {
								kind: "finish",
								id: finale.id,
							} satisfies TaskInkMeta),
						);
					}, finale.durationMs);
				},
				destroy() {
					clearTimeout(finishTimer);
				},
			};
		},
		props: {
			decorations(state) {
				return TASK_INK_KEY.getState(state)?.decorations ?? DecorationSet.empty;
			},
		},
	});
}
