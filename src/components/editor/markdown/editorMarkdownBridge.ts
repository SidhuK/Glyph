import {
	postprocessEscapedDollars,
	preprocessEscapedDollars,
} from "../extensions/math/mathOptions";
import {
	EDITOR_TEXT_COLOR_BRIDGE_CLOSE_TOKEN,
	getEditorTextColorBridgeOpenToken,
	getEditorTextColorMarkdownOpenTag,
	isEditorTextColor,
} from "../textColors";
import {
	canWriteEqualsHighlight,
	EDITOR_TEXT_HIGHLIGHT_BRIDGE_CLOSE_TOKEN,
	EQUALS_HIGHLIGHT_COLOR,
	getEditorTextHighlightBridgeOpenToken,
	getEditorTextHighlightMarkdownOpenTag,
	isEditorTextHighlight,
} from "../textHighlights";
import { protectFootnotes, restoreEscapedFootnotes } from "./footnote";
import { postprocessHtmlEmbeds } from "./htmlEmbedMarkdown";
import { postprocessInlineTocMarkers, preprocessInlineTocMarkers } from "./inlineTocMarkdown";
import { repairShallowOrderedListChildren } from "./listIndentRepair";
import { transformMarkdownOutsideCode, transformMarkdownOutsideFences } from "./markdownFence";
import { type EmbedSegment, rawHtmlEmbedSegments } from "./rawHtmlEmbedBridge";
import { restoreEscapedTaskSyntax } from "./taskMarkdown";
import { findWikiLinkSpans, parseWikiLink, wikiLinkAttrsToMarkdown } from "./wikiLinkCodec";

const WHITESPACE_LINE_SENTINEL = "\u2060";
const WHITESPACE_SPACE_SENTINEL = "\u2061";
const WHITESPACE_TAB_SENTINEL = "\u2062";
const LEGACY_EXTRA_BLANK_LINE_SENTINEL = "\u200b";

function canonicalizeWikiLinksText(input: string): string {
	if (!input.includes("[[")) return input;
	const spans = findWikiLinkSpans(input);
	if (!spans.length) return input;

	let out = "";
	let cursor = 0;
	for (const span of spans) {
		out += input.slice(cursor, span.start);
		const parsed = parseWikiLink(span.raw);
		out += parsed ? wikiLinkAttrsToMarkdown(parsed) : span.raw;
		cursor = span.end;
	}
	out += input.slice(cursor);
	return out;
}

function canonicalizeWikiLinks(input: string): string {
	return transformMarkdownOutsideCode(input, canonicalizeWikiLinksText);
}

const MARKDOWN_ESCAPE_RE = /\\([\\`*_[\]~])/g;
const WIKI_LINK_SOURCE_RE = /^\[\[[^\]\n]+\]\]$/;

function restoreMalformedWikiLink(escaped: string, inner: string): string {
	const wikiLink = `[[${inner.replace(MARKDOWN_ESCAPE_RE, "$1")}]]`;
	const parsesAsWikiLink = WIKI_LINK_SOURCE_RE.test(wikiLink) && parseWikiLink(wikiLink) !== null;
	return parsesAsWikiLink ? escaped : `[[${inner}]]`;
}

function restoreEscapedBracketSyntax(input: string): string {
	return transformMarkdownOutsideCode(input, (text) =>
		text
			.replace(/^(\s*>\s*)\\\[!([\w-]+)\\\]([+-]?)(?=\s|$)/, "$1[!$2]$3")
			.replace(/\\\[\\\[([^\n]*?)\\\]\\\]/g, restoreMalformedWikiLink),
	);
}

const MARKDOWN_IMAGE_WITHOUT_TITLE_RE = /!\[([^\]\n]*)\]\(([^)\n"]*\s[^)\n"]*)\)/g;

function encodeMarkdownImageDestinations(input: string): string {
	// Fence-aware only: alt text may contain inline code, so the full `![...](...)`
	// token must stay intact for the image regex.
	return transformMarkdownOutsideFences(input, (line) =>
		line.replace(MARKDOWN_IMAGE_WITHOUT_TITLE_RE, (match, alt: string, rawHref: string) => {
			const href = typeof rawHref === "string" ? rawHref.trim() : "";
			if (!href) return match;
			try {
				return `![${alt}](${encodeURI(decodeURI(href))})`;
			} catch {
				return `![${alt}](${encodeURI(href)})`;
			}
		}),
	);
}

const GLYPH_COLOR_HTML_RE =
	/<span\b(?=[^>]*\bdata-glyph-color=(?:"([^"]+)"|'([^']+)'))(?=[^>]*\bstyle=(?:"[^"]*"|'[^']*'))[^>]*>([\s\S]*?)<\/span>/gi;

const GLYPH_COLOR_BRIDGE_RE = /\{\{glyph-color:([a-z]+)\}\}([\s\S]*?)\{\{\/glyph-color\}\}/gi;
const GLYPH_HIGHLIGHT_HTML_RE =
	/<mark\b(?=[^>]*\bdata-glyph-highlight=(?:"([^"]+)"|'([^']+)'))(?=[^>]*\bstyle=(?:"[^"]*"|'[^']*'))[^>]*>([\s\S]*?)<\/mark>/gi;
const GLYPH_HIGHLIGHT_BRIDGE_RE =
	/\{\{glyph-highlight:([a-z]+)\}\}([\s\S]*?)\{\{\/glyph-highlight\}\}/gi;

function preprocessColoredText(input: string): string {
	return input.replace(
		GLYPH_COLOR_HTML_RE,
		(_match, dqColor: string | undefined, sqColor: string | undefined, text: string) => {
			const color = (dqColor ?? sqColor ?? "").trim().toLowerCase();
			if (!isEditorTextColor(color)) return text;
			return `${getEditorTextColorBridgeOpenToken(color)}${text}${EDITOR_TEXT_COLOR_BRIDGE_CLOSE_TOKEN}`;
		},
	);
}

function preprocessHighlightedText(input: string): string {
	return input.replace(
		GLYPH_HIGHLIGHT_HTML_RE,
		(_match, dqColor: string | undefined, sqColor: string | undefined, text: string) => {
			const color = (dqColor ?? sqColor ?? "").trim().toLowerCase();
			if (!isEditorTextHighlight(color)) return text;
			return `${getEditorTextHighlightBridgeOpenToken(color)}${text}${EDITOR_TEXT_HIGHLIGHT_BRIDGE_CLOSE_TOKEN}`;
		},
	);
}

function postprocessColoredText(input: string): string {
	return input.replace(GLYPH_COLOR_BRIDGE_RE, (_match, rawColor: string, text: string) => {
		if (!isEditorTextColor(rawColor)) return text;
		return `${getEditorTextColorMarkdownOpenTag(rawColor)}${text}</span>`;
	});
}

function postprocessHighlightedText(input: string): string {
	return input.replace(GLYPH_HIGHLIGHT_BRIDGE_RE, (_match, rawColor: string, text: string) => {
		if (!isEditorTextHighlight(rawColor)) return text;
		// Text containing `=` or line breaks would not parse back as `==…==`, so it keeps the HTML form.
		if (rawColor === EQUALS_HIGHLIGHT_COLOR && canWriteEqualsHighlight(text)) return `==${text}==`;
		return `${getEditorTextHighlightMarkdownOpenTag(rawColor)}${text}</mark>`;
	});
}

function decodeWhitespaceLine(line: string): string | null {
	if (!line.startsWith(WHITESPACE_LINE_SENTINEL)) return null;
	const payload = line.slice(WHITESPACE_LINE_SENTINEL.length);
	if (!payload) return null;

	let decoded = "";
	for (const char of payload) {
		if (char === WHITESPACE_SPACE_SENTINEL) {
			decoded += " ";
			continue;
		}
		if (char === WHITESPACE_TAB_SENTINEL) {
			decoded += "\t";
			continue;
		}
		return null;
	}
	return decoded;
}

function postprocessWhitespaceLines(input: string): string {
	return input
		.split("\n")
		.map((line) => {
			if (line === LEGACY_EXTRA_BLANK_LINE_SENTINEL) return "";
			const decodedWhitespaceLine = decodeWhitespaceLine(line);
			if (decodedWhitespaceLine !== null) return decodedWhitespaceLine;
			return line;
		})
		.join("\n");
}

function sourceLinesOf(segments: readonly EmbedSegment[]): (number | null)[] {
	const lines: (number | null)[] = [];
	let sourceLine = 0;
	for (const { source, output } of segments) {
		const isUnchanged = source === output;
		output.split("\n").forEach((_line, index) => {
			lines.push(isUnchanged || index === 0 ? sourceLine + index : null);
		});
		sourceLine += source.split("\n").length;
	}
	return [...lines, sourceLine];
}

export function preprocessMarkdownWithSourceLines(markdown: string) {
	const segments = rawHtmlEmbedSegments(preprocessInlineTocMarkers(markdown));
	const embedded = segments.map((segment) => segment.output).join("\n");
	const text = preprocessEscapedDollars(
		preprocessColoredText(
			preprocessHighlightedText(
				encodeMarkdownImageDestinations(
					canonicalizeWikiLinks(protectFootnotes(repairShallowOrderedListChildren(embedded))),
				),
			),
		),
	);
	const sourceLines = sourceLinesOf(segments);
	const lineCount = text.split("\n").length;
	if (lineCount === sourceLines.length - 1) return { text, sourceLines };
	const unmapped = Array.from({ length: lineCount - 1 }, () => null);
	return { text, sourceLines: [0, ...unmapped, markdown.split("\n").length] };
}

export function preprocessMarkdownForEditor(markdown: string): string {
	return preprocessMarkdownWithSourceLines(markdown).text;
}

export function normalizeBody(markdown: string): string {
	return markdown.replace(/\u00a0/g, " ").replace(/&nbsp;/g, " ");
}

export function postprocessMarkdownFromEditor(markdown: string): string {
	return postprocessEscapedDollars(
		postprocessInlineTocMarkers(
			postprocessWhitespaceLines(
				postprocessHighlightedText(
					postprocessColoredText(
						postprocessHtmlEmbeds(
							canonicalizeWikiLinks(
								restoreEscapedTaskSyntax(
									restoreEscapedBracketSyntax(restoreEscapedFootnotes(markdown)),
								),
							),
						),
					),
				),
			),
		),
	);
}
