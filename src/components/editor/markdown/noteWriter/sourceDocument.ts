import type { Editor } from "@tiptap/core";
import { toLf } from "../../../../lib/noteSource";
import { preprocessMarkdownWithSourceLines } from "../editorMarkdownBridge";
import { type BlockItem, blockItems } from "./blockItems";
import {
	type Definition,
	type MarkdownPosition,
	STANDALONE,
	type TokenSpan,
	parseBlocks,
	tokenizeBlocks,
} from "./markdownBlocks";

const SOURCE_LINE_RE = /[^\r\n]*(?:\r\n|\r|\n)|[^\r\n]+$/g;
const LINE_BREAK_END_RE = /(?:\r\n|\r|\n)$/;
const PARAGRAPH_STAND_IN = "x";

interface SourceBlock {
	text: string;
	items: readonly BlockItem[];
	position: MarkdownPosition;
	definitions: readonly Definition[];
}

export interface SourceGap {
	text: string;
	blanks: number;
	hidden: readonly string[];
}

export interface SourceDocument {
	blocks: readonly SourceBlock[];
	gaps: readonly SourceGap[];
	end: MarkdownPosition;
}

type SourceLines = readonly (number | null)[];

function mergeUnmappedSpans(spans: readonly TokenSpan[], sourceLines: SourceLines): TokenSpan[] {
	const merged: TokenSpan[] = [];
	for (const span of spans) {
		let { from, to } = span;
		for (let previous = merged.pop(); previous; previous = merged.pop()) {
			const isSeparate =
				from >= previous.to && sourceLines[from] !== null && sourceLines[previous.to] !== null;
			if (isSeparate) {
				merged.push(previous);
				break;
			}
			from = previous.from;
			to = Math.max(to, previous.to);
		}
		merged.push({ from, to });
	}
	return merged;
}

function mappedLine(sourceLines: SourceLines, line: number, step: 1 | -1): number {
	for (let index = line; index >= 0 && index < sourceLines.length; index += step) {
		const mapped = sourceLines[index];
		if (mapped !== null) return mapped;
	}
	throw new Error("Preprocessed Markdown lost its source lines.");
}

function sourceLineOffsets(body: string): number[] {
	const offsets = [0];
	for (const line of body.match(SOURCE_LINE_RE) ?? []) {
		offsets.push(offsets[offsets.length - 1] + line.length);
	}
	return offsets;
}

function countBlanks(
	editor: Editor,
	previousBlock: string,
	gap: string,
	position: MarkdownPosition,
	isLast: boolean,
): number {
	if (gap === "" || gap === "\n" || (gap === "\n\n" && previousBlock && !isLast)) return 0;
	const probe = `${previousBlock}${gap}${isLast ? "" : PARAGRAPH_STAND_IN}`;
	const definitions = position.definitions.filter(({ line }) => line < position.line);
	const { items, trailingBlanks } = blockItems(
		parseBlocks(editor, probe, { ...position, definitions }),
	);
	return isLast ? trailingBlanks : (items[items.length - 1]?.blanksBefore ?? 0);
}

export function parseSourceDocument(editor: Editor, body: string): SourceDocument {
	const { text, sourceLines } = preprocessMarkdownWithSourceLines(toLf(body));
	const { spans, definitions } = tokenizeBlocks(editor, text);
	const lines = text.split("\n");
	const offsets = sourceLineOffsets(body);
	const offsetOfLine = (line: number) => offsets[Math.min(line, offsets.length - 1)];

	const blocks: SourceBlock[] = [];
	const gaps: SourceGap[] = [];
	let hidden: string[] = [];
	let gapStart = 0;
	let previousBlock = "";
	let previousPosition = STANDALONE;
	const closeGap = (gapEnd: number, isLast: boolean) => {
		const gap = body.slice(gapStart, gapEnd);
		const blanks = countBlanks(editor, previousBlock, toLf(gap), previousPosition, isLast);
		gaps.push({ text: gap, blanks, hidden });
		hidden = [];
	};

	for (const span of mergeUnmappedSpans(spans, sourceLines)) {
		const start = offsetOfLine(mappedLine(sourceLines, span.from, -1));
		const end = offsetOfLine(mappedLine(sourceLines, span.to, 1));
		const source = body.slice(start, end).replace(LINE_BREAK_END_RE, "");
		const preprocessed = lines.slice(span.from, span.to).join("\n");
		const position = { line: span.from, definitions };
		const { items } = blockItems(parseBlocks(editor, preprocessed, position));
		if (items.length === 0) {
			const isHidden = parseBlocks(editor, preprocessed, STANDALONE).length === 0;
			if (isHidden) hidden.push(source);
			continue;
		}
		closeGap(start, false);
		const ownDefinitions = definitions.filter(({ line }) => line >= span.from && line < span.to);
		blocks.push({ text: source, items, position, definitions: ownDefinitions });
		gapStart = start + source.length;
		previousBlock = preprocessed;
		previousPosition = position;
	}
	closeGap(body.length, true);
	return { blocks, gaps, end: { line: lines.length, definitions } };
}
