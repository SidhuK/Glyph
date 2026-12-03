import type { JSONContent } from "@tiptap/core";
import { autolinkStyle } from "./autolink";
import { type InlineMark, type SegmentedText, segmentMarks } from "./markSegments";

export interface TextBoundary {
	before: string | null;
	after: string | null;
}

const WORD_CHAR_RE = /[\p{L}\p{N}]/u;
const WHITESPACE_RE = /\s/u;
const DEFAULT_HARD_BREAK = "  ";
const BACKSLASH_HARD_BREAK = "\\";
const UNDERSCORE_DELIMITER: Record<string, { plain: string; underscore: string }> = {
	bold: { plain: "**", underscore: "__" },
	italic: { plain: "*", underscore: "_" },
};

const BARE_URL_SAFE_MARKS: ReadonlySet<string> = new Set(["bold", "italic", "strike"]);

const textBoundaries = new WeakMap<JSONContent, TextBoundary>();

export function textBoundaryOf(node: JSONContent): TextBoundary | undefined {
	return textBoundaries.get(node);
}

function edgeChar(node: JSONContent | undefined, edge: "first" | "last"): string | null {
	if (!node) return "";
	if (node.type !== "text") return null;
	const text = node.text ?? "";
	return edge === "first" ? text.charAt(0) : text.charAt(text.length - 1);
}

function endsBareUrl(node: JSONContent | undefined): boolean {
	if (!node) return true;
	return node.type === "hardBreak" && node.attrs?.markup !== BACKSLASH_HARD_BREAK;
}

function followingText(content: readonly JSONContent[], index: number): string | null {
	const node = content[index];
	if (endsBareUrl(node)) return "";
	if (node?.type !== "text") return null;
	const text = node.text ?? "";
	return WHITESPACE_RE.test(text) || endsBareUrl(content[index + 1]) ? text : null;
}

function carriesMarkType(node: JSONContent | undefined, type: string): boolean {
	return node?.type === "text" && (node.marks ?? []).some((mark) => mark.type === type);
}

function mayTouchWord(char: string | null): boolean {
	return char === null || WORD_CHAR_RE.test(char);
}

function isSpaceOrEdge(char: string | null): boolean {
	return char === "" || (char !== null && WHITESPACE_RE.test(char));
}

interface SegmentContext {
	mark: InlineMark;
	start: number;
	end: number;
	reopened: boolean;
	content: readonly JSONContent[];
}

function emphasisAttrs(context: SegmentContext): Record<string, unknown> | null {
	const delimiters = UNDERSCORE_DELIMITER[context.mark.type];
	const delimiter = context.mark.attrs?.delimiter;
	if (!delimiters || (typeof delimiter === "string" && delimiter.startsWith("<"))) return null;
	const { content, start, end } = context;
	const before = edgeChar(content[start - 1], "last");
	const after = edgeChar(content[end + 1], "first");
	if (
		context.reopened &&
		!isSpaceOrEdge(before) &&
		!isSpaceOrEdge(edgeChar(content[start], "first"))
	) {
		return mayTouchWord(after) ? { renderAsHtml: true } : { delimiter: delimiters.underscore };
	}
	if (delimiter !== delimiters.underscore) return null;
	const joinsBefore = carriesMarkType(content[start - 1], context.mark.type);
	const joinsAfter = carriesMarkType(content[end + 1], context.mark.type);
	const touchesWord =
		(!joinsBefore && mayTouchWord(before)) || (!joinsAfter && mayTouchWord(after));
	if (!touchesWord) return null;
	return joinsBefore || joinsAfter ? { renderAsHtml: true } : { delimiter: delimiters.plain };
}

function linkAttrs(context: SegmentContext): Record<string, unknown> | null {
	if (context.mark.type !== "link" || context.start !== context.end) return null;
	const node = context.content[context.start];
	const otherMarks = (node?.marks ?? []).filter((mark) => mark.type !== "link");
	if (!otherMarks.every((mark) => BARE_URL_SAFE_MARKS.has(mark.type))) return null;
	const style = autolinkStyle(context.mark.attrs, context.content[context.start]?.text ?? "", {
		before: edgeChar(context.content[context.start - 1], "last"),
		afterText: followingText(context.content, context.end + 1),
	});
	return style ? { autolink: style } : null;
}

function resolveSegmentMarks(segmented: readonly SegmentedText[], content: readonly JSONContent[]) {
	const resolved = new Map<InlineMark, InlineMark>();
	segmented.forEach((item, index) => {
		for (const mark of item.node.marks ?? []) {
			if (resolved.has(mark)) continue;
			const context = {
				mark,
				start: index,
				end: item.segmentEnd.get(mark) ?? index,
				reopened: item.reopened.has(mark),
				content,
			};
			const extra = emphasisAttrs(context) ?? linkAttrs(context);
			resolved.set(mark, extra ? { ...mark, attrs: { ...mark.attrs, ...extra } } : mark);
		}
	});
	return resolved;
}

function withSafeTrailingBreak(content: JSONContent[]): JSONContent[] {
	const last = content[content.length - 1];
	if (last?.type !== "hardBreak" || last.attrs?.markup !== BACKSLASH_HARD_BREAK) return content;
	return [
		...content.slice(0, -1),
		{ ...last, attrs: { ...last.attrs, markup: DEFAULT_HARD_BREAK } },
	];
}

export function prepareInlineContent(content: readonly JSONContent[]): JSONContent[] {
	const segmented = segmentMarks(content);
	const resolved = resolveSegmentMarks(segmented, content);
	const prepared = segmented.map(({ node }) =>
		node.type === "text"
			? { ...node, marks: (node.marks ?? []).map((mark) => resolved.get(mark) ?? mark) }
			: node,
	);
	prepared.forEach((node, index) => {
		if (node.type !== "text") return;
		textBoundaries.set(node, {
			before: edgeChar(prepared[index - 1], "last"),
			after: edgeChar(prepared[index + 1], "first"),
		});
	});
	return withSafeTrailingBreak(prepared);
}
