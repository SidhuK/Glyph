import type { JSONContent } from "@tiptap/core";
import { Markdown } from "@tiptap/markdown";
import { createIsolatedMarked } from "../markdown/isolatedMarkdown";
import { escapeMeaningfulLessThan } from "./markdownFidelity/htmlSyntax";
import { encodeHtmlTagText, isHtmlTagMarkedText } from "./markdownFidelity/inlineHtml";
import { isAutolinkText, relaxMarkdownEscapes } from "./markdownFidelity/textEscapes";

// TipTap entity-encodes every `&`, `<` and `>` in plain text on save (#649). Undo that, then
// re-encode only the spots that would change meaning when the markdown is parsed again.
const TIPTAP_TEXT_ENTITY_RE = /&(amp|lt|gt);/g;
const ENTITY_LIKE_AMPERSAND_RE = /&(?=#\d{1,7};|#[xX][0-9a-fA-F]{1,6};|(?:lt|gt|quot|amp|nbsp);)/g;
const BLOCKQUOTE_LIKE_GREATER_THAN_RE = /^([ \t]*)>/gm;

function decodeTipTapTextEntity(_match: string, name: string): string {
	if (name === "amp") return "&";
	if (name === "lt") return "<";
	return ">";
}

export function narrowMarkdownTextEncoding(encoded: string): string {
	return escapeMeaningfulLessThan(
		encoded
			.replace(TIPTAP_TEXT_ENTITY_RE, decodeTipTapTextEntity)
			.replace(ENTITY_LIKE_AMPERSAND_RE, "&amp;"),
	).replace(BLOCKQUOTE_LIKE_GREATER_THAN_RE, "$1&gt;");
}

function isJSONContent(value: unknown): value is JSONContent {
	return typeof value === "object" && value !== null;
}

export const GlyphMarkdown = Markdown.extend({
	onBeforeCreate(event) {
		this.options.marked = createIsolatedMarked();
		this.parent?.(event);
		const manager = this.storage.manager;
		const encodeText: unknown = Reflect.get(manager, "encodeTextForMarkdown");
		if (typeof encodeText !== "function") {
			throw new Error("@tiptap/markdown no longer has encodeTextForMarkdown");
		}
		Reflect.set(manager, "encodeTextForMarkdown", (text: string, ...context: unknown[]) => {
			const [node] = context;
			if (isJSONContent(node) && isHtmlTagMarkedText(node)) return encodeHtmlTagText(text);
			if (isJSONContent(node) && isAutolinkText(node)) return text;
			const encoded: unknown = Reflect.apply(encodeText, manager, [text, ...context]);
			if (typeof encoded !== "string") {
				throw new Error("@tiptap/markdown encodeTextForMarkdown returned a non-string");
			}
			// Unchanged output means code text or nothing to escape; either way it stays literal.
			if (encoded === text) return text;
			const narrowed = narrowMarkdownTextEncoding(encoded);
			return isJSONContent(node) ? relaxMarkdownEscapes(narrowed, node) : narrowed;
		});
	},
});
