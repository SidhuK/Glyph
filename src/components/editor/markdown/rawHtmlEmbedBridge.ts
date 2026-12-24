import {
	HTML_EMBED_RAW_SENTINEL,
	type HtmlEmbedKind,
	rawHtmlToFencedBlock,
} from "../../../lib/htmlEmbed";
import {
	createMarkdownFenceTracker,
	isInsideMarkdownCodeFence,
	updateMarkdownFenceTracker,
} from "./markdownFence";

const HTML_EMBED_BLOCK_TAG_NAMES = ["div", "svg", "script", "style"] as const;
type HtmlEmbedBlockTagName = (typeof HTML_EMBED_BLOCK_TAG_NAMES)[number];

const HTML_EMBED_BLOCK_OPEN_RE = new RegExp(`^<(${HTML_EMBED_BLOCK_TAG_NAMES.join("|")})\\b`, "i");

function isHtmlEmbedBlockStart(text: string, index: number): boolean {
	const slice = text.slice(index);
	const trimmed = slice.match(/^[\t ]*/)?.[0]?.length ?? 0;
	if (trimmed > 3 || slice.startsWith("\t")) return false;
	return HTML_EMBED_BLOCK_OPEN_RE.test(slice.slice(trimmed));
}

// Finds the unquoted `>` that closes the tag starting at `tagStart`, so that
// `/>` or `>` inside a quoted attribute value (e.g. data-x="/>") isn't
// mistaken for the end of the tag.
function findOpenTagEnd(text: string, tagStart: number): number | null {
	let index = tagStart;
	let quote: '"' | "'" | null = null;
	while (index < text.length) {
		const char = text[index];
		if (quote) {
			if (char === quote) quote = null;
		} else if (char === '"' || char === "'") {
			quote = char;
		} else if (char === ">") {
			return index;
		}
		index += 1;
	}
	return null;
}

function readScriptOrStyleElement(
	text: string,
	start: number,
	tagName: "script" | "style",
): { content: string; end: number } | null {
	const openMatch = text.slice(start).match(new RegExp(`^<${tagName}\\b`, "i"));
	if (!openMatch) return null;
	const openTagEnd = findOpenTagEnd(text, start + openMatch[0].length);
	if (openTagEnd === null) return null;
	const openEnd = openTagEnd + 1;
	const closeEnd = findScriptOrStyleClose(text, openEnd, tagName);
	if (closeEnd === null) return null;
	return { content: text.slice(start, closeEnd), end: closeEnd };
}

function findScriptOrStyleClose(
	text: string,
	openEnd: number,
	tagName: "script" | "style",
): number | null {
	const closeTag = `</${tagName}`;
	let index = openEnd;
	let inSingle = false;
	let inDouble = false;
	let inTemplate = false;
	let inLineComment = false;
	let inBlockComment = false;

	while (index < text.length) {
		const char = text[index];
		const next = text[index + 1];

		if (inLineComment) {
			if (char === "\n") inLineComment = false;
			index += 1;
			continue;
		}
		if (inBlockComment) {
			if (char === "*" && next === "/") {
				inBlockComment = false;
				index += 2;
				continue;
			}
			index += 1;
			continue;
		}

		if (!inSingle && !inDouble && !inTemplate) {
			if (char === "/" && next === "/") {
				inLineComment = true;
				index += 2;
				continue;
			}
			if (char === "/" && next === "*") {
				inBlockComment = true;
				index += 2;
				continue;
			}
			if (text.slice(index, index + closeTag.length).toLowerCase() === closeTag) {
				const afterTag = text.slice(index + closeTag.length).match(/^\s*>/);
				if (afterTag) {
					return index + closeTag.length + afterTag[0].length;
				}
			}
		}

		if (!inDouble && !inTemplate && char === "'" && !inSingle) {
			inSingle = true;
			index += 1;
			continue;
		}
		if (inSingle) {
			if (char === "\\") {
				index += 2;
				continue;
			}
			if (char === "'") inSingle = false;
			index += 1;
			continue;
		}

		if (!inSingle && !inTemplate && char === '"' && !inDouble) {
			inDouble = true;
			index += 1;
			continue;
		}
		if (inDouble) {
			if (char === "\\") {
				index += 2;
				continue;
			}
			if (char === '"') inDouble = false;
			index += 1;
			continue;
		}

		if (!inSingle && !inDouble && char === "`" && !inTemplate) {
			inTemplate = true;
			index += 1;
			continue;
		}
		if (inTemplate) {
			if (char === "\\") {
				index += 2;
				continue;
			}
			if (char === "`") inTemplate = false;
			index += 1;
			continue;
		}

		index += 1;
	}

	return null;
}

function readBalancedElement(
	text: string,
	start: number,
	tagName: HtmlEmbedBlockTagName,
): { content: string; end: number } | null {
	if (tagName === "script" || tagName === "style") {
		return readScriptOrStyleElement(text, start, tagName);
	}

	const openMatch = text.slice(start).match(new RegExp(`^<${tagName}\\b`, "i"));
	if (!openMatch) return null;
	const openTagEnd = findOpenTagEnd(text, start + openMatch[0].length);
	if (openTagEnd === null) return null;
	const openEnd = openTagEnd + 1;
	if (/\/\s*>$/.test(text.slice(start, openEnd))) {
		return { content: text.slice(start, openEnd), end: openEnd };
	}
	const openTagStartRe = new RegExp(`<${tagName}\\b`, "gi");
	const closeTagRe = new RegExp(`</${tagName}\\s*>`, "gi");
	let depth = 1;
	let cursor = openEnd;

	while (depth > 0 && cursor < text.length) {
		openTagStartRe.lastIndex = cursor;
		closeTagRe.lastIndex = cursor;
		const nextOpen = openTagStartRe.exec(text);
		const nextClose = closeTagRe.exec(text);
		if (!nextClose) return null;
		if (nextOpen && nextOpen.index < nextClose.index) {
			const nestedOpenEnd = findOpenTagEnd(text, nextOpen.index + nextOpen[0].length);
			if (nestedOpenEnd === null) return null;
			const nestedOpen = text.slice(nextOpen.index, nestedOpenEnd + 1);
			cursor = nestedOpenEnd + 1;
			if (!/\/\s*>$/.test(nestedOpen)) {
				depth += 1;
			}
			continue;
		}
		depth -= 1;
		if (depth === 0) {
			const end = nextClose.index + nextClose[0].length;
			return { content: text.slice(start, end), end };
		}
		cursor = nextClose.index + nextClose[0].length;
	}

	return null;
}

function readHtmlEmbedBlockElement(
	text: string,
	start: number,
): { content: string; end: number; tagName: HtmlEmbedBlockTagName } | null {
	const leading = text.slice(start).match(/^[\t ]*/)?.[0]?.length ?? 0;
	if (leading > 3 || text.slice(start).startsWith("\t")) return null;
	const tagStart = start + leading;
	const tagMatch = text.slice(tagStart).match(HTML_EMBED_BLOCK_OPEN_RE);
	if (!tagMatch) return null;
	const tagName = tagMatch[1].toLowerCase() as HtmlEmbedBlockTagName;
	const parsed = readBalancedElement(text, tagStart, tagName);
	if (!parsed) return null;
	return { ...parsed, tagName };
}

function skipOptionalBlankLines(text: string, index: number): number {
	let cursor = index;
	while (cursor < text.length) {
		const lineEnd = text.indexOf("\n", cursor);
		const line = text.slice(cursor, lineEnd === -1 ? undefined : lineEnd);
		if (line.trim() !== "") break;
		cursor = lineEnd === -1 ? text.length : lineEnd + 1;
	}
	return cursor;
}

function findRawHtmlEmbedRuns(input: string) {
	const runs: Array<{
		start: number;
		end: number;
		kind: HtmlEmbedKind;
		content: string;
	}> = [];
	let cursor = 0;

	while (cursor < input.length) {
		if (!isHtmlEmbedBlockStart(input, cursor)) {
			const nextLine = input.indexOf("\n", cursor);
			cursor = nextLine === -1 ? input.length : nextLine + 1;
			continue;
		}

		const runStart = cursor;
		let runEnd = cursor;
		const parts: string[] = [];
		let firstTag: HtmlEmbedBlockTagName | null = null;

		while (cursor < input.length) {
			cursor = skipOptionalBlankLines(input, cursor);
			if (!isHtmlEmbedBlockStart(input, cursor)) break;

			const block = readHtmlEmbedBlockElement(input, cursor);
			if (!block) {
				if (!parts.length) {
					const nextLine = input.indexOf("\n", cursor);
					cursor = nextLine === -1 ? input.length : nextLine + 1;
				}
				break;
			}
			if (!firstTag) firstTag = block.tagName;
			parts.push(block.content);
			runEnd = block.end;
			cursor = skipOptionalBlankLines(input, block.end);
		}

		if (!parts.length || firstTag === null) continue;
		// An HTML block runs to the end of its line, so text after the last tag stays in it.
		const lineEnd = input.indexOf("\n", runEnd);
		const tailEnd = lineEnd === -1 ? input.length : lineEnd;
		parts[parts.length - 1] += input.slice(runEnd, tailEnd);
		cursor = Math.max(cursor, tailEnd);
		const kind =
			firstTag === "svg" && parts.every((part) => /^<svg\b/i.test(part.trim())) ? "svg" : "html";
		runs.push({
			start: runStart,
			// Blank lines after the last block stay outside the run.
			end: tailEnd,
			kind,
			content: parts.join("\n"),
		});
	}

	return runs;
}

export interface EmbedSegment {
	source: string;
	output: string;
}

function unchangedSegment(text: string): EmbedSegment {
	return { source: text, output: text };
}

function rawHtmlEmbedChunkSegments(input: string): EmbedSegment[] {
	const segments: EmbedSegment[] = [];
	let cursor = 0;
	for (const run of findRawHtmlEmbedRuns(input)) {
		if (run.start > cursor) segments.push(unchangedSegment(input.slice(cursor, run.start - 1)));
		segments.push({
			source: input.slice(run.start, run.end),
			output: rawHtmlToFencedBlock(run.kind, run.content),
		});
		cursor = run.end + 1;
	}
	if (cursor <= input.length) segments.push(unchangedSegment(input.slice(cursor)));
	return segments;
}

export function rawHtmlEmbedSegments(markdown: string): EmbedSegment[] {
	if (!/<(div|svg|script|style)\b/i.test(markdown) && !markdown.includes(HTML_EMBED_RAW_SENTINEL)) {
		return [unchangedSegment(markdown)];
	}

	const segments: EmbedSegment[] = [];
	let chunk: string[] = [];
	const fenceTracker = createMarkdownFenceTracker();
	const flushChunk = () => {
		if (chunk.length) segments.push(...rawHtmlEmbedChunkSegments(chunk.join("\n")));
		chunk = [];
	};

	for (const line of markdown.split("\n")) {
		const isFenceLine = updateMarkdownFenceTracker(line, fenceTracker);
		if (isFenceLine || isInsideMarkdownCodeFence(fenceTracker)) {
			flushChunk();
			segments.push(unchangedSegment(line));
			continue;
		}
		chunk.push(line);
	}
	flushChunk();
	return segments;
}
