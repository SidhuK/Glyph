import {
	Mark,
	Node,
	type JSONContent,
	type MarkdownLexerConfiguration,
	type MarkdownToken,
} from "@tiptap/core";
import { INLINE_TAG_RE } from "./htmlSyntax";

const TAG_NAME_RE = /^<\/?([A-Za-z][A-Za-z0-9-]*)/;
const INLINE_TAG_START_RE = /<\/?[A-Za-z]/;
const HTML_BREAK_RE = /^<br\s*\/?>$/i;
const EMPHASIS_TOKEN_TYPE: ReadonlyMap<string, string> = new Map([
	["b", "strong"],
	["strong", "strong"],
	["i", "em"],
	["em", "em"],
]);
const GLYPH_DATA_ATTRIBUTE_RE = /\sdata-glyph-/i;
const TAGS_WITH_EDITOR_SUPPORT: ReadonlySet<string> = new Set([
	"a",
	"b",
	"code",
	"del",
	"em",
	"i",
	"kbd",
	"s",
	"strike",
	"strong",
	"sub",
	"sup",
	"u",
]);

function htmlTagMark(name: string, tag: string) {
	return Mark.create({
		name,
		parseHTML() {
			return [{ tag }];
		},
		renderHTML() {
			return [tag, 0];
		},
		renderMarkdown: (node, h) => `<${tag}>${h.renderChildren(node)}</${tag}>`,
	});
}

const HTML_MARK_TAGS: ReadonlySet<string> = new Set(["kbd", "sub", "sup"]);

export const KeyboardInput = htmlTagMark("kbd", "kbd");
export const Subscript = htmlTagMark("subscript", "sub");
export const Superscript = htmlTagMark("superscript", "sup");

const HTML_TAG_MARK_NAMES: ReadonlySet<string> = new Set([
	KeyboardInput.name,
	Subscript.name,
	Superscript.name,
]);

export function isHtmlTagMarkedText(node: JSONContent): boolean {
	return (node.marks ?? []).some((mark) => HTML_TAG_MARK_NAMES.has(mark.type));
}

export function encodeHtmlTagText(text: string): string {
	return text.replace(/&/g, "&amp;").replace(/</g, "&lt;");
}

function inlineTagRaw(value: unknown): string {
	if (typeof value !== "string" || !INLINE_TAG_RE.test(value)) {
		throw new Error("Invalid inline HTML tag node");
	}
	return value;
}

function glyphElementToken(source: string, name: string): MarkdownToken | undefined {
	const closing = new RegExp(`</${name}\\s*>`, "i").exec(source);
	if (!closing) return undefined;
	const raw = source.slice(0, closing.index + closing[0].length);
	return { type: "html", raw, text: raw, block: false };
}

function emphasisElementToken(
	source: string,
	name: string,
	lexer: MarkdownLexerConfiguration,
): MarkdownToken | undefined {
	const type = EMPHASIS_TOKEN_TYPE.get(name);
	const element = new RegExp(`^<${name}>((?:(?!<\\/?${name}\\b)[\\s\\S])+?)</${name}>`).exec(
		source,
	);
	if (!type || !element) return undefined;
	const [raw, inner = ""] = element;
	return { type, raw, text: inner, tokens: lexer.inlineTokens(inner) };
}

function tokenizeInlineTag(
	source: string,
	lexer: MarkdownLexerConfiguration,
): MarkdownToken | undefined {
	const raw = INLINE_TAG_RE.exec(source)?.[0];
	if (!raw) return undefined;
	const name = (TAG_NAME_RE.exec(raw)?.[1] ?? "").toLowerCase();
	if (HTML_BREAK_RE.test(raw)) return { type: "br", raw, text: raw };
	if (EMPHASIS_TOKEN_TYPE.has(name)) return emphasisElementToken(source, name, lexer);
	if (HTML_MARK_TAGS.has(name) && !raw.startsWith("</")) return glyphElementToken(source, name);
	if (TAGS_WITH_EDITOR_SUPPORT.has(name)) return undefined;
	if (GLYPH_DATA_ATTRIBUTE_RE.test(raw)) return glyphElementToken(source, name);
	return { type: "inlineHtmlTag", raw, text: raw };
}

export const InlineHtmlTag = Node.create({
	name: "inlineHtmlTag",
	group: "inline",
	inline: true,
	atom: true,
	selectable: true,
	addAttributes() {
		return { raw: { default: "", rendered: false } };
	},
	parseHTML() {
		return [
			{
				tag: "span[data-inline-html-tag]",
				getAttrs: (element) => {
					const raw = element.textContent;
					return INLINE_TAG_RE.test(raw) ? { raw } : false;
				},
			},
		];
	},
	renderHTML({ node }) {
		return [
			"span",
			{ "data-inline-html-tag": "", class: "inlineHtmlTag" },
			inlineTagRaw(node.attrs.raw),
		];
	},
	renderText({ node }) {
		return inlineTagRaw(node.attrs.raw);
	},
	parseMarkdown: (token, h) => h.createNode("inlineHtmlTag", { raw: inlineTagRaw(token.raw) }),
	renderMarkdown: (node) => inlineTagRaw(node.attrs?.raw),
	markdownTokenizer: {
		name: "inlineHtmlTag",
		level: "inline",
		start: (source) => source.search(INLINE_TAG_START_RE),
		tokenize: (source, _tokens, lexer) => tokenizeInlineTag(source, lexer),
	},
});
