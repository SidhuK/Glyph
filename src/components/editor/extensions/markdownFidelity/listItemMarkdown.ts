import type { JSONContent, MarkdownRendererHelpers } from "@tiptap/core";
import { continuesMarkdownList } from "./blockSeparators";
import { readListStyle } from "./listStyle";

const ESCAPED_ORDERED_MARKER_RE = /^(\d{1,9})\\([.)])/;
const SURROUNDING_NEWLINES_RE = /^\n+|\n+$/g;
const LIST_TYPES: ReadonlySet<string | undefined> = new Set([
	"bulletList",
	"orderedList",
	"taskList",
]);

interface ItemLead {
	marker: string;
	checkbox: string;
	keepsSameLineNumber: boolean;
}

function isEmptyParagraph(node: JSONContent | undefined): boolean {
	return node?.type === "paragraph" && !node.content?.length;
}

function startsWithEmptyItem(list: JSONContent): boolean {
	const lead = list.content?.[0]?.content?.[0];
	return !lead || isEmptyParagraph(lead);
}

function canInterruptParagraph(child: JSONContent): boolean {
	if (child.type === "codeBlock") return true;
	const style = readListStyle(child.attrs);
	if (child.type === "taskList") return !style.ordered || style.start === 1;
	if (startsWithEmptyItem(child)) return false;
	return child.type === "bulletList" || (child.type === "orderedList" && style.start === 1);
}

function childSeparator(previous: JSONContent | undefined, child: JSONContent): string {
	if (continuesMarkdownList(previous, child)) return "\n";
	return previous?.type === "paragraph" && canInterruptParagraph(child) ? "\n" : "\n\n";
}

function indentBlock(markdown: string, indent: string): string {
	return markdown
		.replace(SURROUNDING_NEWLINES_RE, "")
		.split("\n")
		.map((line) => (line ? indent + line : ""))
		.join("\n");
}

function renderLead(markdown: string, lead: ItemLead): string {
	const [head = "", ...continuation] = markdown.split("\n");
	const indent = " ".repeat(lead.marker.length);
	const opening =
		lead.keepsSameLineNumber && continuation.length === 0
			? head.replace(ESCAPED_ORDERED_MARKER_RE, "$1$2")
			: head;
	const following = continuation.map((line) => (line ? indent + line : line));
	const firstLine =
		lead.checkbox || opening ? `${lead.marker}${lead.checkbox}${opening}` : lead.marker.trimEnd();
	return [firstLine, ...following].join("\n");
}

export function renderListItemMarkdown(
	node: JSONContent,
	h: MarkdownRendererHelpers,
	marker: string,
	checkbox = "",
): string {
	const [first, ...children] = node.content ?? [];
	const lead = renderLead(first ? (h.renderChild?.(first, 0) ?? h.renderChildren([first])) : "", {
		marker,
		checkbox,
		keepsSameLineNumber: !checkbox && first?.type === "paragraph" && children.length === 0,
	});
	const indent = " ".repeat(marker.length);
	const opensOnBareMarker = !checkbox && isEmptyParagraph(first);
	return children.reduce((output, child, index) => {
		const rendered = h.renderChild?.(child, index + 1) ?? h.renderChildren([child]);
		const previous = index === 0 ? first : children[index - 1];
		const separator =
			index === 0 && opensOnBareMarker && LIST_TYPES.has(child.type)
				? "\n"
				: childSeparator(previous, child);
		return `${output}${separator}${indentBlock(rendered, indent)}`;
	}, lead);
}
