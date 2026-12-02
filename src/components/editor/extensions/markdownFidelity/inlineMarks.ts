import type { JSONContent, MarkdownParseHelpers, MarkdownToken } from "@tiptap/core";
import { starterKitMark } from "./starterKitExtensions";

const STOCK_MARK_PRIORITY = 101;

interface EmphasisSyntax {
	mark: "bold" | "italic";
	plain: string;
	underscore: string;
	htmlTag: string;
	htmlTags: readonly string[];
}

const HTML_OPEN_TAG_RE = /^<[A-Za-z]+>/;
const BOLD: EmphasisSyntax = {
	mark: "bold",
	plain: "**",
	underscore: "__",
	htmlTag: "strong",
	htmlTags: ["<b>", "<strong>"],
};
const ITALIC: EmphasisSyntax = {
	mark: "italic",
	plain: "*",
	underscore: "_",
	htmlTag: "em",
	htmlTags: ["<i>", "<em>"],
};

function delimiterOf(syntax: EmphasisSyntax, attrs: Record<string, unknown> | undefined) {
	const delimiter = attrs?.delimiter;
	if (typeof delimiter === "string" && syntax.htmlTags.includes(delimiter)) return delimiter;
	return delimiter === syntax.underscore ? syntax.underscore : syntax.plain;
}

function sourceDelimiter(syntax: EmphasisSyntax, raw: string): string {
	const htmlTag = HTML_OPEN_TAG_RE.exec(raw)?.[0].toLowerCase();
	if (htmlTag) return syntax.htmlTags.includes(htmlTag) ? htmlTag : syntax.plain;
	return raw.startsWith("_") ? syntax.underscore : syntax.plain;
}

function closingTag(openingTag: string): string {
	return `</${openingTag.slice(1)}`;
}

function parseEmphasis(syntax: EmphasisSyntax) {
	return (token: MarkdownToken, h: MarkdownParseHelpers) =>
		h.applyMark(syntax.mark, h.parseInline(token.tokens ?? []), {
			delimiter: sourceDelimiter(syntax, token.raw ?? ""),
		});
}

function renderEmphasis(syntax: EmphasisSyntax) {
	return (node: JSONContent, h: { renderChildren: (node: JSONContent) => string }) => {
		const inner = h.renderChildren(node);
		if (node.attrs?.renderAsHtml === true) {
			return `<${syntax.htmlTag}>${inner}</${syntax.htmlTag}>`;
		}
		const delimiter = delimiterOf(syntax, node.attrs);
		if (delimiter.startsWith("<")) return `${delimiter}${inner}${closingTag(delimiter)}`;
		return `${delimiter}${inner}${delimiter}`;
	};
}

function emphasisAttributes(syntax: EmphasisSyntax) {
	return {
		delimiter: { default: syntax.plain, rendered: false, parseHTML: () => syntax.plain },
	};
}

export const FidelityBold = starterKitMark("bold").extend({
	priority: STOCK_MARK_PRIORITY,
	markdownOptions: {},
	addAttributes() {
		return { ...this.parent?.(), ...emphasisAttributes(BOLD) };
	},
	parseMarkdown: parseEmphasis(BOLD),
	renderMarkdown: renderEmphasis(BOLD),
});

export const FidelityItalic = starterKitMark("italic").extend({
	priority: STOCK_MARK_PRIORITY,
	markdownOptions: {},
	addAttributes() {
		return { ...this.parent?.(), ...emphasisAttributes(ITALIC) };
	},
	parseMarkdown: parseEmphasis(ITALIC),
	renderMarkdown: renderEmphasis(ITALIC),
});
