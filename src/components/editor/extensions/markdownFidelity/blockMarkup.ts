import type { JSONContent, MarkdownRendererHelpers } from "@tiptap/core";
import { prepareInlineContent } from "./inlineContent";
import { escapeParagraphLineStarts } from "./lineStartEscapes";
import { starterKitNode } from "./starterKitExtensions";

const DEFAULT_RULE = "---";
const DEFAULT_HARD_BREAK = "  ";
const THEMATIC_BREAK_RE = /^ {0,3}((?:-[ \t]*){3,}|(?:\*[ \t]*){3,}|(?:_[ \t]*){3,})$/;
const SETEXT_RE = /\n {0,3}(=+|-+)[ \t]*\n?$/;
const CLOSING_HASHES_RE = /[ \t]+(#+)[ \t]*\n?$/;
const TRAILING_HASHES_RE = /([ \t])(#+)$/;
const HARD_BREAK_MARKUP_RE = /^(?: {2,}|\\)\n$/;
const HTML_BREAK_RE = /^<br\s*\/?>$/i;
const SETEXT_CHAR: Record<number, string> = { 1: "=", 2: "-" };

function sourceAttribute<T>(value: T) {
	return { default: value, rendered: false, keepOnSplit: false, parseHTML: () => value };
}

function headingLevel(node: JSONContent): number {
	const level = Number(node.attrs?.level);
	return Number.isInteger(level) && level >= 1 && level <= 6 ? level : 1;
}

function setextUnderline(node: JSONContent, level: number, text: string): string | null {
	const underline = node.attrs?.setextUnderline;
	if (typeof underline !== "string" || !underline || text.includes("\n") || !text.trim())
		return null;
	const char = SETEXT_CHAR[level];
	return char && underline.startsWith(char) ? underline : null;
}

function renderHeading(node: JSONContent, h: MarkdownRendererHelpers): string {
	if (!node.content) return "";
	const level = headingLevel(node);
	const text = h.renderChildren(prepareInlineContent(node.content));
	const underline = setextUnderline(node, level, text);
	if (underline) return `${escapeParagraphLineStarts(text, "block")}\n${underline}`;
	const closing = typeof node.attrs?.closingHashes === "string" ? node.attrs.closingHashes : "";
	const body = text.replace(TRAILING_HASHES_RE, "$1\\$2");
	return closing ? `${"#".repeat(level)} ${body} ${closing}` : `${"#".repeat(level)} ${body}`;
}

export const FidelityHeading = starterKitNode("heading").extend({
	addAttributes() {
		return {
			...this.parent?.(),
			setextUnderline: sourceAttribute(""),
			closingHashes: sourceAttribute(""),
		};
	},
	parseMarkdown: (token, h) => {
		const raw = token.raw ?? "";
		const setext = SETEXT_RE.exec(raw);
		const closing = setext ? null : CLOSING_HASHES_RE.exec(raw.split("\n")[0] ?? "");
		return h.createNode(
			"heading",
			{
				level: token.depth || 1,
				setextUnderline: setext?.[1] ?? "",
				closingHashes: closing?.[1] ?? "",
			},
			h.parseInline(token.tokens ?? []),
		);
	},
	renderMarkdown: renderHeading,
});

export const FidelityHorizontalRule = starterKitNode("horizontalRule").extend({
	addAttributes() {
		return { ...this.parent?.(), markup: sourceAttribute(DEFAULT_RULE) };
	},
	parseMarkdown: (token, h) => {
		const markup = THEMATIC_BREAK_RE.exec((token.raw ?? "").trimEnd())?.[1]?.trim();
		return h.createNode("horizontalRule", { markup: markup ?? DEFAULT_RULE });
	},
	renderMarkdown: (node) => {
		const markup = node.attrs?.markup;
		return typeof markup === "string" && THEMATIC_BREAK_RE.test(markup) ? markup : DEFAULT_RULE;
	},
});

export const FidelityHardBreak = starterKitNode("hardBreak").extend({
	addAttributes() {
		return { ...this.parent?.(), markup: sourceAttribute(DEFAULT_HARD_BREAK) };
	},
	parseMarkdown: (token, h) => {
		const raw = token.raw ?? "";
		if (HTML_BREAK_RE.test(raw)) return h.createNode("hardBreak", { markup: raw });
		return h.createNode("hardBreak", {
			markup: HARD_BREAK_MARKUP_RE.test(raw) ? raw.slice(0, -1) : DEFAULT_HARD_BREAK,
		});
	},
	renderMarkdown: (node) => {
		const markup = typeof node.attrs?.markup === "string" ? node.attrs.markup : DEFAULT_HARD_BREAK;
		if (HTML_BREAK_RE.test(markup)) return markup;
		return `${HARD_BREAK_MARKUP_RE.test(`${markup}\n`) ? markup : DEFAULT_HARD_BREAK}\n`;
	},
});
