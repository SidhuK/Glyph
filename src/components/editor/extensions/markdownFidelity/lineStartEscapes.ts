import type { RenderContext } from "@tiptap/core";

export type ParagraphPosition =
	| "block"
	| "listItemLead"
	| "taskItemLead"
	| "listItemBody"
	| "tableCell";

const LEADING_SPACE_ENTITY: Record<string, string> = { " ": "&#32;", "\t": "&#9;" };
const LEADING_WHITESPACE_RE = /^[ \t]/;
const LEADING_WHITESPACE_RUN_RE = /^[ \t]*/;
const INDENTED_CODE_RE = /^(?: {4}| {0,3}\t)/;
const ATX_HEADING_RE = /^#{1,6}(?=[ \t]|$)/;
const BULLET_RE = /^[-+*](?=[ \t]|$)/;
const DASH_RULE_RE = /^-(?:[ \t]*-){2,}[ \t]*$/;
const ORDERED_MARKER_RE = /^(\d{1,9})(?=[.)](?:[ \t]|$))/;
const PARAGRAPH_INTERRUPTING_ORDERED_MARKER_RE = /^(0*1)(?=[.)][ \t])/;
const SETEXT_UNDERLINE_RE = /^(?:=+|-+)[ \t]*$/;
const TABLE_CELL_TYPES: ReadonlySet<unknown> = new Set(["tableCell", "tableHeader"]);
const LIST_ITEM_TYPES: ReadonlySet<unknown> = new Set(["listItem", "taskItem"]);

export function paragraphPosition(ctx: RenderContext | undefined): ParagraphPosition {
	if (TABLE_CELL_TYPES.has(ctx?.parentType)) return "tableCell";
	if (ctx?.index !== 0) return LIST_ITEM_TYPES.has(ctx?.parentType) ? "listItemBody" : "block";
	if (ctx.parentType === "listItem") return "listItemLead";
	if (ctx.parentType === "taskItem") return "taskItemLead";
	return "block";
}

function encodeLeadingWhitespace(line: string): string {
	return line.replace(LEADING_WHITESPACE_RE, (space) => LEADING_SPACE_ENTITY[space] ?? space);
}

function escapeBlockMarker(text: string, firstLine: boolean, inListItem: boolean): string {
	if (ATX_HEADING_RE.test(text) || BULLET_RE.test(text) || DASH_RULE_RE.test(text)) {
		return `\\${text}`;
	}
	if (!firstLine && SETEXT_UNDERLINE_RE.test(text)) return `\\${text}`;
	const ordered =
		firstLine || inListItem ? ORDERED_MARKER_RE : PARAGRAPH_INTERRUPTING_ORDERED_MARKER_RE;
	return text.replace(ordered, "$1\\");
}

function escapeLineStart(line: string, firstLine: boolean, inListItem: boolean): string {
	if (INDENTED_CODE_RE.test(line)) return firstLine ? encodeLeadingWhitespace(line) : line;
	const indent = LEADING_WHITESPACE_RUN_RE.exec(line)?.[0] ?? "";
	return indent + escapeBlockMarker(line.slice(indent.length), firstLine, inListItem);
}

export function escapeParagraphLineStarts(markdown: string, position: ParagraphPosition): string {
	if (position === "tableCell") return markdown;
	const inListItem = position !== "block";
	return markdown
		.split("\n")
		.map((line, index) => {
			if (index === 0 && position === "taskItemLead") {
				return encodeLeadingWhitespace(line);
			}
			return escapeLineStart(line, index === 0, inListItem);
		})
		.join("\n");
}
