import type { JSONContent, MarkdownRendererHelpers } from "@tiptap/core";
import { readListStyle } from "./listStyle";
import { starterKitNode } from "./starterKitExtensions";

const BLOCKQUOTE_PREFIX = ">";

interface MarkdownListRun {
	task: boolean;
	ordered: boolean;
	marker: string;
	start: number;
	end: number;
}

function markdownListRun(node: JSONContent | undefined): MarkdownListRun | null {
	if (!node) return null;
	const style = readListStyle(node.attrs);
	const count = node.content?.length ?? 0;
	const task = node.type === "taskList";
	const ordered = node.type === "orderedList" || (task && style.ordered);
	if (!task && node.type !== "bulletList" && node.type !== "orderedList") return null;
	const marker = ordered ? style.delimiter : style.bullet;
	return { task, ordered, marker, start: style.start, end: style.start + count };
}

export function continuesMarkdownList(previous: JSONContent | undefined, next: JSONContent) {
	const before = markdownListRun(previous);
	const after = markdownListRun(next);
	if (!before || !after || before.task === after.task) return false;
	if (before.ordered !== after.ordered || before.marker !== after.marker) return false;
	return !after.ordered || after.start === before.end;
}

function renderBlocks(
	node: JSONContent,
	h: MarkdownRendererHelpers,
	renderBlock: (markdown: string) => string,
	separator: { block: string; list: string },
): string {
	const children = node.content ?? [];
	return children
		.map((child, index) => {
			const markdown = renderBlock(h.renderChild?.(child, index) ?? h.renderChildren([child]));
			if (index === 0) return markdown;
			const joint = continuesMarkdownList(children[index - 1], child)
				? separator.list
				: separator.block;
			return joint + markdown;
		})
		.join("");
}

function quoteLines(markdown: string): string {
	return markdown
		.split("\n")
		.map((line) => (line.trim() === "" ? BLOCKQUOTE_PREFIX : `${BLOCKQUOTE_PREFIX} ${line}`))
		.join("\n");
}

export const FidelityDocument = starterKitNode("doc").extend({
	renderMarkdown: (node, h) =>
		renderBlocks(node, h, (markdown) => markdown, { block: "\n\n", list: "\n" }),
});

export const FidelityBlockquote = starterKitNode("blockquote").extend({
	renderMarkdown: (node, h) =>
		renderBlocks(node, h, quoteLines, { block: `\n${BLOCKQUOTE_PREFIX}\n`, list: "\n" }),
});
