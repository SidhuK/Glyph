export interface MarkdownFenceTracker {
	activeFence: string | null;
}

export function createMarkdownFenceTracker(): MarkdownFenceTracker {
	return { activeFence: null };
}

const LIST_MARKERS_RE = /^(?:(?:[-+*]|\d{1,9}[.)])[ \t]+)+/;
const OPENING_FENCE_RE = /^(`{3,}(?=[^`]*$)|~{3,})/;

function matchMarkdownCodeFence(line: string): string | null {
	const match = line.trim().match(/^(`{3,}|~{3,})/);
	return match ? match[1] : null;
}

function matchOpeningCodeFence(line: string): string | null {
	const match = line.trim().replace(LIST_MARKERS_RE, "").match(OPENING_FENCE_RE);
	return match ? match[1] : null;
}

function isClosingFenceFor(openFence: string, closeFence: string): boolean {
	if (openFence[0] !== closeFence[0]) return false;
	return closeFence.length >= openFence.length;
}

export function updateMarkdownFenceTracker(line: string, tracker: MarkdownFenceTracker): boolean {
	if (tracker.activeFence === null) {
		tracker.activeFence = matchOpeningCodeFence(line);
		return tracker.activeFence !== null;
	}

	const fence = matchMarkdownCodeFence(line);
	if (!fence) return false;

	// A closing fence cannot carry an info string, so "```js" inside a block is code.
	if (isClosingFenceFor(tracker.activeFence, fence) && line.trim() === fence) {
		tracker.activeFence = null;
		return true;
	}

	return false;
}

export function isInsideMarkdownCodeFence(tracker: MarkdownFenceTracker): boolean {
	return tracker.activeFence !== null;
}

export function findInlineCodeClose(line: string, openStart: number, tickCount: number): number {
	let search = openStart + tickCount;
	while (search < line.length) {
		const next = line.indexOf("`".repeat(tickCount), search);
		if (next === -1) return -1;
		const before = next > 0 ? line[next - 1] : "";
		const after = line[next + tickCount] ?? "";
		// Closing run must be exactly tickCount and not part of a longer run.
		if (before !== "`" && after !== "`") return next;
		search = next + 1;
	}
	return -1;
}

function mapInlineCode(
	line: string,
	transformText: (text: string) => string,
	transformCode: (code: string) => string,
) {
	let output = "";
	let cursor = 0;
	while (cursor < line.length) {
		const tickStart = line.indexOf("`", cursor);
		if (tickStart === -1) {
			output += transformText(line.slice(cursor));
			break;
		}
		output += transformText(line.slice(cursor, tickStart));
		const tickMatch = line.slice(tickStart).match(/^`+/);
		const ticks = tickMatch?.[0] ?? "`";
		const close = findInlineCodeClose(line, tickStart, ticks.length);
		if (close === -1) {
			output += transformCode(line.slice(tickStart));
			break;
		}
		output += transformCode(line.slice(tickStart, close + ticks.length));
		cursor = close + ticks.length;
	}
	return output;
}

function transformLineOutsideInlineCode(line: string, transform: (text: string) => string) {
	return mapInlineCode(line, transform, (code) => code);
}

/** Replaces inline code spans with spaces, keeping every other character in place. */
export function maskInlineCode(line: string): string {
	return mapInlineCode(
		line,
		(text) => text,
		(code) => " ".repeat(code.length),
	);
}

/** Transform line-oriented markdown outside fenced/indented code (keeps inline code intact). */
export function transformMarkdownOutsideFences(
	markdown: string,
	transform: (line: string) => string,
) {
	const tracker = createMarkdownFenceTracker();
	return markdown
		.split("\n")
		.map((line) => {
			// Indented code never opens or closes fenced state (incl. inside fences).
			if (/^( {4}|\t)/.test(line)) {
				return line;
			}
			if (updateMarkdownFenceTracker(line, tracker)) return line;
			if (isInsideMarkdownCodeFence(tracker)) return line;
			return transform(line);
		})
		.join("\n");
}

export function transformMarkdownOutsideCode(
	markdown: string,
	transform: (text: string) => string,
) {
	return transformMarkdownOutsideFences(markdown, (line) =>
		transformLineOutsideInlineCode(line, transform),
	);
}
