import type { JSONContent, MarkdownParseHelpers, MarkdownToken } from "@tiptap/core";
import { isTaskStatusChar } from "../../../../lib/taskFields/taskStatus";
import { listStyleOfSource } from "./listStyle";

const TASK_ITEM_SOURCE_RE = /^[ \t]*(?:[-+*]|\d{1,9}[.)])[ \t]+\[([^\]\n])\](?=[ \t\n]|$)/u;
const TASK_MARKER_TEXT_RE = /^\[[^\]\n]\][ \t]*/u;

interface ListRun {
	task: boolean;
	offset: number;
	items: MarkdownToken[];
}

export function taskStatusOfListItem(item: MarkdownToken): string | null {
	const status = item.raw?.match(TASK_ITEM_SOURCE_RE)?.[1];
	return isTaskStatusChar(status) ? status : null;
}

function listRuns(items: MarkdownToken[]): ListRun[] {
	const runs: ListRun[] = [];
	items.forEach((item, offset) => {
		const task = taskStatusOfListItem(item) !== null;
		const last = runs[runs.length - 1];
		if (last?.task === task) last.items.push(item);
		else runs.push({ task, offset, items: [item] });
	});
	return runs;
}

function withoutCheckbox(tokens: MarkdownToken[] | undefined): MarkdownToken[] {
	return (tokens ?? []).filter((token) => token.type !== "checkbox");
}

export function tokensWithoutTaskMarker(
	item: MarkdownToken,
	h: MarkdownParseHelpers,
): MarkdownToken[] {
	const [first, ...rest] = withoutCheckbox(item.tokens);
	if (!first || (first.type !== "text" && first.type !== "paragraph")) {
		return first ? [first, ...rest] : rest;
	}
	if (item.task === true) return [{ ...first, tokens: withoutCheckbox(first.tokens) }, ...rest];
	const text = (first.text ?? first.raw ?? "").replace(TASK_MARKER_TEXT_RE, "");
	if (!text) return rest;
	const tokens = h.tokenizeInline?.(text) ?? [{ type: "text", raw: text, text }];
	return [{ ...first, raw: text, text, tokens }, ...rest];
}

export function parseMarkdownList(token: MarkdownToken, h: MarkdownParseHelpers): JSONContent[] {
	const ordered = token.ordered === true;
	const firstNumber: unknown = token.start;
	const start = typeof firstNumber === "number" ? firstNumber : 1;
	const { bullet, delimiter } = listStyleOfSource(token.raw ?? "");
	return listRuns(token.items ?? []).map((run) => {
		const runStart = start + run.offset;
		if (run.task) {
			const attrs = ordered ? { ordered, start: runStart, delimiter } : { bullet };
			const items = run.items.map((item) => ({ ...item, type: "taskItem" }));
			return h.createNode("taskList", attrs, h.parseChildren(items));
		}
		const items = h.parseChildren(run.items);
		return ordered
			? h.createNode("orderedList", { start: runStart, delimiter }, items)
			: h.createNode("bulletList", { bullet }, items);
	});
}
