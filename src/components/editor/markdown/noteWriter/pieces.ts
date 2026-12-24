import type { Editor } from "@tiptap/core";
import { type LineEnding, withLineEnding } from "../../../../lib/noteSource";
import { continuesMarkdownList } from "../../extensions/markdownFidelity/blockSeparators";
import { blocksToMarkdown } from "../selectionMarkdown";
import { type BlockItem, blockItems } from "./blockItems";
import { matchRuns } from "./matchBlocks";
import type { SourceDocument } from "./sourceDocument";

export interface Piece {
	text: string;
	items: readonly BlockItem[];
	blanksBefore: number;
	block: number | null;
	isOriginal: boolean;
}

interface NotePieces {
	pieces: Piece[];
	trailingBlanks: number;
}

export function serializeItems(
	editor: Editor,
	items: readonly BlockItem[],
	lineEnding: LineEnding,
): string {
	const blocks = items.map((item) => item.node.toJSON());
	const markdown = blocksToMarkdown(editor, blocks);
	return markdown.trim() ? withLineEnding(markdown, lineEnding) : "";
}

function changedRunEnd(
	items: readonly BlockItem[],
	start: number,
	matches: ReadonlyMap<number, number>,
): number {
	let end = start + 1;
	while (end < items.length && !matches.has(end) && items[end].blanksBefore === 0) {
		if (!continuesMarkdownList(items[end - 1].node.toJSON(), items[end].node.toJSON())) break;
		end += 1;
	}
	return end;
}

function assignChangedBlocks(pieces: readonly Piece[], blockCount: number): Piece[] {
	const limits: number[] = [];
	let limit = blockCount;
	for (let index = pieces.length - 1; index >= 0; index -= 1) {
		limit = pieces[index].block ?? limit;
		limits[index] = limit;
	}
	let nextBlock = 0;
	return pieces.map((piece, index) => {
		const block = piece.block ?? (nextBlock < limits[index] ? nextBlock : null);
		if (block !== null) nextBlock = block + 1;
		return { ...piece, block };
	});
}

export function splitIntoPieces(
	editor: Editor,
	{ blocks }: SourceDocument,
	lineEnding: LineEnding,
): NotePieces {
	const { items, trailingBlanks } = blockItems(editor.state.doc.children);
	const matches = matchRuns(
		blocks.map((block) => block.items),
		items,
	);
	const pieces: Piece[] = [];
	let blanks = 0;
	let at = 0;
	while (at < items.length) {
		const block = matches.get(at) ?? null;
		const end =
			block === null ? changedRunEnd(items, at, matches) : at + blocks[block].items.length;
		const pieceItems = items.slice(at, end);
		const text =
			block === null ? serializeItems(editor, pieceItems, lineEnding) : blocks[block].text;
		blanks += items[at].blanksBefore;
		at = end;
		if (!text) {
			blanks += 1;
			continue;
		}
		pieces.push({
			text,
			items: pieceItems,
			blanksBefore: blanks,
			block,
			isOriginal: block !== null,
		});
		blanks = 0;
	}
	return {
		pieces: assignChangedBlocks(pieces, blocks.length),
		trailingBlanks: blanks + trailingBlanks,
	};
}
