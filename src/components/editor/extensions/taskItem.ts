import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import type { NodeType } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import {
	TASK_STATUS_CHAR,
	isDoneStatusChar,
	isTaskStatusChar,
} from "../../../lib/taskFields/taskStatus";
import { visitChangedNodes } from "./changedRanges";
import { renderListItemMarkdown } from "./markdownFidelity/listItemMarkdown";
import {
	parseMarkdownList,
	taskStatusOfListItem,
	tokensWithoutTaskMarker,
} from "./markdownFidelity/listMarkdown";
import {
	DEFAULT_BULLET,
	DEFAULT_DELIMITER,
	listItemMarker,
	listStyleAttribute,
	readListStyle,
} from "./markdownFidelity/listStyle";
import { MARKED_NATIVE_LIST_TOKENIZER } from "./markdownFidelity/lists";
import { taskInkPlugin } from "./taskInk";

function statusFromAttrs(attrs: Record<string, unknown> | undefined): string {
	const status = isTaskStatusChar(attrs?.status) ? attrs.status : TASK_STATUS_CHAR.todo;
	const checked = attrs?.checked === true;
	if (checked === isDoneStatusChar(status)) return status;
	return checked ? TASK_STATUS_CHAR.done : TASK_STATUS_CHAR.todo;
}

function orderedTaskListHTMLAttributes(attributes: Record<string, unknown>) {
	const style = readListStyle(attributes);
	if (!style.ordered) return {};
	return {
		"data-ordered": "true",
		"data-delimiter": style.delimiter,
		"data-start": String(style.start),
		style: `counter-reset: glyph-task-number ${String(style.start - 1)}`,
	};
}

function startFromTaskListElement(element: HTMLElement): number {
	const start = Number.parseInt(element.getAttribute("data-start") ?? "", 10);
	return Number.isInteger(start) && start >= 0 ? start : 1;
}

export const GlyphTaskList = TaskList.extend({
	markdownTokenName: "list",
	markdownTokenizer: MARKED_NATIVE_LIST_TOKENIZER,
	addAttributes() {
		return {
			...this.parent?.(),
			bullet: listStyleAttribute(DEFAULT_BULLET),
			delimiter: {
				...listStyleAttribute(DEFAULT_DELIMITER),
				parseHTML: (element: HTMLElement) =>
					element.getAttribute("data-delimiter") ?? DEFAULT_DELIMITER,
			},
			ordered: {
				...listStyleAttribute(false),
				parseHTML: (element: HTMLElement) => element.getAttribute("data-ordered") === "true",
			},
			start: {
				...listStyleAttribute(1),
				rendered: true,
				parseHTML: startFromTaskListElement,
				renderHTML: orderedTaskListHTMLAttributes,
			},
		};
	},
	parseMarkdown: parseMarkdownList,
});

function taskStatusSyncPlugin(taskItemType: NodeType): Plugin {
	return new Plugin({
		key: new PluginKey("glyph-task-status-sync"),
		appendTransaction(transactions, _oldState, newState) {
			if (!transactions.some((transaction) => transaction.docChanged)) return null;
			const tr = newState.tr;
			visitChangedNodes(transactions, newState, (node, pos) => {
				if (node.type !== taskItemType) return;
				const status = statusFromAttrs(node.attrs);
				if (status !== node.attrs.status) tr.setNodeAttribute(pos, "status", status);
			});
			return tr.docChanged ? tr : null;
		},
	});
}

export const GlyphTaskItem = TaskItem.extend({
	addAttributes() {
		return {
			...this.parent?.(),
			status: {
				default: TASK_STATUS_CHAR.todo,
				keepOnSplit: false,
				parseHTML: (element: HTMLElement) => {
					const status = element.getAttribute("data-status");
					if (isTaskStatusChar(status)) return status;
					return element.getAttribute("data-checked") === "true"
						? TASK_STATUS_CHAR.done
						: TASK_STATUS_CHAR.todo;
				},
				renderHTML: (attributes: Record<string, unknown>) => ({
					"data-status": statusFromAttrs(attributes),
				}),
			},
		};
	},
	parseMarkdown: (token, h) => {
		const status = taskStatusOfListItem(token) ?? TASK_STATUS_CHAR.todo;
		const [listItem] = h.parseChildren([
			{ ...token, type: "list_item", tokens: tokensWithoutTaskMarker(token, h) },
		]);
		const blocks = listItem?.content ?? [];
		const content =
			blocks[0]?.type === "paragraph" ? blocks : [h.createNode("paragraph"), ...blocks];
		return h.createNode("taskItem", { checked: isDoneStatusChar(status), status }, content);
	},
	renderMarkdown: (node, h, ctx) =>
		renderListItemMarkdown(node, h, listItemMarker(ctx), `[${statusFromAttrs(node.attrs)}] `),
	addProseMirrorPlugins() {
		return [...(this.parent?.() ?? []), taskStatusSyncPlugin(this.type), taskInkPlugin(this.type)];
	},
}).configure({ nested: true });
