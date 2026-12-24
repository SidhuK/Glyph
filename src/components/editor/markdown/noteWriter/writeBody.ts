import type { Editor } from "@tiptap/core";
import { type LineEnding, toLf, withLineEnding } from "../../../../lib/noteSource";
import { preprocessMarkdownForEditor } from "../editorMarkdownBridge";
import { type BlockItem, blockItems } from "./blockItems";
import { type MarkdownPosition, parseBlocks, usedDefinitions } from "./markdownBlocks";
import { type Piece, serializeItems, splitIntoPieces } from "./pieces";
import { type Joint, keepsBlocksApart, newSeparator, reusableGap } from "./separators";
import type { SourceDocument, SourceGap } from "./sourceDocument";

interface WriteContext {
	editor: Editor;
	source: SourceDocument;
	lineEnding: LineEnding;
}

interface JoinedPieces {
	left: Piece;
	separator: string;
	right: Piece;
}

function gapsBefore(
	{ gaps }: SourceDocument,
	from: number,
	left: Piece | undefined,
	right: Piece | undefined,
): readonly SourceGap[] {
	if (!right) return gaps.slice(from);
	if (right.block !== null) return gaps.slice(from, right.block + 1);
	return left ? [] : gaps.slice(0, 1);
}

function withoutEditorParagraph(blanks: number, items: readonly BlockItem[] | undefined): number {
	const lastItem = items?.[items.length - 1];
	const followsParagraph = lastItem?.node.type.name === "paragraph";
	return blanks === 1 && !followsParagraph ? 0 : blanks;
}

function withoutTrailingEditorParagraph(source: SourceDocument): SourceDocument {
	const lastGap = source.gaps[source.blocks.length];
	const lastItems = source.blocks[source.blocks.length - 1]?.items;
	const blanks = withoutEditorParagraph(lastGap.blanks, lastItems);
	return { ...source, gaps: [...source.gaps.slice(0, -1), { ...lastGap, blanks }] };
}

function parsedItems(
	editor: Editor,
	text: string,
	position: MarkdownPosition,
): readonly BlockItem[] {
	return blockItems(parseBlocks(editor, preprocessMarkdownForEditor(toLf(text)), position)).items;
}

function staysSeparate(
	{ editor, source }: WriteContext,
	{ left, separator, right }: JoinedPieces,
	blanks: number,
): boolean {
	const block = left.block ?? right.block;
	const position = block === null ? source.end : source.blocks[block].position;
	const reopenedItems = (piece: Piece) =>
		piece.isOriginal ? piece.items : parsedItems(editor, piece.text, position);
	const actual = parsedItems(editor, left.text + separator + right.text, position);
	const leftItems = reopenedItems(left);
	const expected = [...leftItems, ...reopenedItems(right)];
	if (actual.length !== expected.length) return false;
	return actual.every((item, index) => {
		if (item.key !== expected[index].key) return false;
		return index !== leftItems.length || item.blanksBefore === blanks;
	});
}

function serializedPiece({ editor, lineEnding }: WriteContext, piece: Piece): Piece {
	if (!piece.isOriginal) return piece;
	const text = serializeItems(editor, piece.items, lineEnding);
	return { ...piece, text, isOriginal: false };
}

function joinPieces(
	context: WriteContext,
	joint: Joint,
	left: Piece,
	right: Piece,
	isSourceGap: boolean,
): JoinedPieces {
	const gap = reusableGap(joint);
	if (gap && isSourceGap && left.isOriginal && right.isOriginal) {
		return { left, separator: gap.text, right };
	}
	const separator = newSeparator(joint, context.lineEnding);
	const canReuseGap = gap !== null && (isSourceGap || keepsBlocksApart(joint, gap.text));
	const candidates = canReuseGap ? [gap.text, separator] : [separator];
	if (joint.blanks > 0) candidates.push(separator + context.lineEnding);
	for (const candidate of candidates) {
		const joined = { left, separator: candidate, right };
		const needsCheck =
			left.isOriginal ||
			right.isOriginal ||
			joint.blanks > 0 ||
			!keepsBlocksApart(joint, candidate);
		if (!needsCheck || staysSeparate(context, joined, joint.blanks)) return joined;
	}
	return {
		left: serializedPiece(context, left),
		separator,
		right: serializedPiece(context, right),
	};
}

function edgeSeparator({ lineEnding }: WriteContext, joint: Joint, isUntouched: boolean): string {
	const gap = reusableGap(joint);
	if (gap && (isUntouched || keepsBlocksApart(joint, gap.text))) return gap.text;
	return newSeparator(joint, lineEnding);
}

function appendLostDefinitions(
	{ source, lineEnding }: WriteContext,
	written: readonly Piece[],
	output: string,
): string {
	const originals = written.filter((piece) => piece.isOriginal);
	const keptBlocks = new Set(originals.map((piece) => piece.block));
	const lost = source.blocks.flatMap((block, index) =>
		keptBlocks.has(index) ? [] : block.definitions,
	);
	const needed = usedDefinitions(lost, originals.map((piece) => piece.text).join("\n"));
	if (needed.length === 0) return output;
	const body = output.trimEnd();
	const definitions = `\n\n${needed.map((definition) => definition.source).join("\n")}`;
	return body + withLineEnding(definitions, lineEnding) + output.slice(body.length);
}

export function writeBody(
	editor: Editor,
	loadedSource: SourceDocument,
	lineEnding: LineEnding,
): string {
	const { pieces, trailingBlanks } = splitIntoPieces(editor, loadedSource, lineEnding);
	const blockCount = loadedSource.blocks.length;
	if (pieces.length === 0 && blockCount === 0) return loadedSource.gaps[0].text;

	const source = withoutTrailingEditorParagraph(loadedSource);
	const context: WriteContext = { editor, source, lineEnding };
	const written: Piece[] = [];
	let output = "";
	let nextGap = 0;
	let left: Piece | undefined;
	for (const right of [...pieces, undefined]) {
		const gaps = gapsBefore(source, nextGap, left, right);
		const joint: Joint = {
			left: left?.items ?? null,
			right: right?.items ?? null,
			blanks: right ? right.blanksBefore : withoutEditorParagraph(trailingBlanks, left?.items),
			gaps,
		};
		const isSourceGap =
			gaps.length === 1 &&
			(left ? left.block === nextGap - 1 : nextGap === 0) &&
			(right ? right.block === nextGap : nextGap === blockCount);
		nextGap += gaps.length;
		if (left && right) {
			const joined = joinPieces(context, joint, left, right, isSourceGap);
			written.push(joined.left);
			output += joined.left.text + joined.separator;
			left = joined.right;
			continue;
		}
		const isUntouched = isSourceGap && (left ?? right)?.isOriginal === true;
		if (left) written.push(left);
		output += (left?.text ?? "") + edgeSeparator(context, joint, isUntouched);
		left = right;
	}
	return appendLostDefinitions(context, written, output);
}
