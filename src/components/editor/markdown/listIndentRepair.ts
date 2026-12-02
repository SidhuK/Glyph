const TAB_WIDTH = 4;
const INDENTED_CODE_WIDTH = 4;
const MAX_MARKER_SPACING = 4;
const ORDERED_LINE_RE = /^[ \t]*\d{1,9}[.)]/m;
const LEADING_WHITESPACE_RE = /^[ \t]*/;
const LIST_MARKER_RE = /^(?:[-+*]|(\d{1,9})([.)]))(?=[ \t]|$)/;
const OPENING_FENCE_RE = /^(`{3,}|~{3,})/;
const CLOSING_FENCE_RE = /^[ \t]*(`{3,}|~{3,})[ \t]*$/;
const LIST_CLOSING_BLOCK_RE =
	/^(?:#{1,6}(?:[ \t]|$)|>|(?:\*[ \t]*){3,}$|(?:_[ \t]*){3,}$|(?:-[ \t]*){3,}$)/;

interface ListMarker {
	text: string;
	number: number | null;
	delimiter: string;
}

interface OpenItem {
	marker: number;
	content: number;
	shift: number;
	ordered: ListMarker | null;
}

interface OpenFence {
	char: string;
	length: number;
	shift: number;
}

interface ScanState {
	items: OpenItem[];
	fence: OpenFence | null;
	previousBlank: boolean;
}

function advanceColumn(column: number, char: string): number {
	return char === "\t" ? column + TAB_WIDTH - (column % TAB_WIDTH) : column + 1;
}

function columnAfter(text: string, start: number): number {
	return text.split("").reduce(advanceColumn, start);
}

function readMarker(text: string): ListMarker | null {
	const match = LIST_MARKER_RE.exec(text);
	if (!match) return null;
	const number = match[1] === undefined ? null : Number(match[1]);
	return { text: match[0], number, delimiter: match[2] ?? "" };
}

function contentColumn(markerEnd: number, afterMarker: string): number {
	const spacing = LEADING_WHITESPACE_RE.exec(afterMarker)?.[0] ?? "";
	const spacingEnd = columnAfter(spacing, markerEnd);
	const blankItem = spacing.length === afterMarker.length;
	return blankItem || spacingEnd - markerEnd > MAX_MARKER_SPACING ? markerEnd + 1 : spacingEnd;
}

function continuesOrderedRun(parent: OpenItem, marker: ListMarker): boolean {
	const { ordered } = parent;
	if (!ordered || ordered.number === null || marker.number === null) return false;
	return marker.delimiter === ordered.delimiter && marker.number === ordered.number + 1;
}

function holdsItem(
	parent: OpenItem,
	column: number,
	marker: ListMarker,
	afterSibling: boolean,
): boolean {
	if (column >= parent.content) return true;
	if (!parent.ordered || column <= parent.marker) return false;
	return afterSibling || !continuesOrderedRun(parent, marker);
}

function reindent(line: string, indent: string, column: number, shift: number): string {
	return shift > 0 ? " ".repeat(column + shift) + line.slice(indent.length) : line;
}

function openFence(text: string, shift: number): OpenFence | null {
	const fence = OPENING_FENCE_RE.exec(text)?.[1];
	return fence ? { char: fence.charAt(0), length: fence.length, shift } : null;
}

function closesFence(line: string, fence: OpenFence): boolean {
	const closing = CLOSING_FENCE_RE.exec(line)?.[1];
	return !!closing && closing.charAt(0) === fence.char && closing.length >= fence.length;
}

function scanItemLine(state: ScanState, column: number, rest: string, marker: ListMarker): number {
	let afterSibling = false;
	while (state.items.length > 0) {
		const top = state.items[state.items.length - 1];
		if (top && holdsItem(top, column, marker, afterSibling)) break;
		afterSibling ||= top?.marker === column;
		state.items.pop();
	}
	const parent = state.items[state.items.length - 1];
	const shift = parent ? parent.shift + Math.max(0, parent.content - column) : 0;
	const markerEnd = column + marker.text.length;
	const afterMarker = rest.slice(marker.text.length);
	const content = contentColumn(markerEnd, afterMarker);
	const ordered = marker.number === null ? null : marker;
	state.items.push({ marker: column, content, shift, ordered });
	state.fence = openFence(afterMarker.trimStart(), shift);
	return shift;
}

function ownerDepthAt(items: readonly OpenItem[], column: number): number {
	let depth = items.length - 1;
	while (depth >= 0 && column < (items[depth]?.content ?? 0)) depth -= 1;
	return depth;
}

function scanTextLine(state: ScanState, column: number, rest: string): number {
	const ownerDepth = ownerDepthAt(state.items, column);
	const owner = state.items[ownerDepth];
	const fence = openFence(rest, owner?.shift ?? 0);
	if (state.previousBlank || fence || LIST_CLOSING_BLOCK_RE.test(rest)) {
		state.items.length = ownerDepth + 1;
	}
	state.fence = fence;
	return owner?.shift ?? 0;
}

function scanLine(state: ScanState, line: string): string {
	const indent = LEADING_WHITESPACE_RE.exec(line)?.[0] ?? "";
	const column = columnAfter(indent, 0);
	if (state.fence) {
		const { shift } = state.fence;
		if (closesFence(line, state.fence)) state.fence = null;
		return reindent(line, indent, column, shift);
	}
	const rest = line.slice(indent.length);
	if (!rest) {
		state.previousBlank = true;
		return line;
	}
	const parent = state.items[state.items.length - 1];
	const marker = readMarker(rest);
	const codeIndent = (parent?.content ?? 0) + INDENTED_CODE_WIDTH;
	const shift =
		marker && column < codeIndent
			? scanItemLine(state, column, rest, marker)
			: scanTextLine(state, column, rest);
	state.previousBlank = false;
	return reindent(line, indent, column, shift);
}

export function repairShallowOrderedListChildren(markdown: string): string {
	if (!ORDERED_LINE_RE.test(markdown)) return markdown;
	const state: ScanState = { items: [], fence: null, previousBlank: false };
	return markdown
		.split("\n")
		.map((line) => scanLine(state, line))
		.join("\n");
}
