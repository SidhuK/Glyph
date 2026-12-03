import type { JSONContent } from "@tiptap/core";

export type InlineMark = NonNullable<JSONContent["marks"]>[number];

interface OpenSegment {
	key: string;
	end: number;
	mark: InlineMark;
}

export interface SegmentedText {
	node: JSONContent;
	reopened: ReadonlySet<InlineMark>;
	segmentEnd: ReadonlyMap<InlineMark, number>;
}

export function markKey(mark: InlineMark): string {
	return `${mark.type}:${JSON.stringify(mark.attrs ?? {})}`;
}

function carriesMark(node: JSONContent | undefined, key: string): boolean {
	return node?.type === "text" && (node.marks ?? []).some((mark) => markKey(mark) === key);
}

function runEnd(content: readonly JSONContent[], index: number, key: string): number {
	let end = index;
	while (carriesMark(content[end + 1], key)) end += 1;
	return end;
}

function openingOrder(
	content: readonly JSONContent[],
	index: number,
	marks: readonly InlineMark[],
	stackEnd: number,
) {
	const candidates = marks.map((mark) => {
		const key = markKey(mark);
		return { key, mark, end: Math.min(runEnd(content, index, key), stackEnd) };
	});
	return [
		...candidates.filter((candidate) => candidate.end > index),
		...candidates.filter((candidate) => candidate.end === index),
	];
}

function innermostEnd(stack: readonly OpenSegment[]): number {
	return stack[stack.length - 1]?.end ?? Infinity;
}

export function segmentMarks(content: readonly JSONContent[]): SegmentedText[] {
	let stack: OpenSegment[] = [];
	let previousKeys = new Set<string>();
	let nextSegment = 0;
	return content.map((node, index) => {
		if (node.type !== "text") {
			stack = [];
			previousKeys = new Set();
			return { node, reopened: new Set(), segmentEnd: new Map() };
		}
		stack = stack.filter((segment) => segment.end >= index);
		const marks = node.marks ?? [];
		const openKeys = new Set(stack.map((segment) => segment.key));
		const opening = marks.filter((mark) => !openKeys.has(markKey(mark)));
		const reopened = new Set<InlineMark>();
		for (const candidate of openingOrder(content, index, opening, innermostEnd(stack))) {
			const end = Math.min(candidate.end, innermostEnd(stack));
			nextSegment += 1;
			const mark = { ...candidate.mark, attrs: { ...candidate.mark.attrs, segment: nextSegment } };
			if (previousKeys.has(candidate.key)) reopened.add(mark);
			stack.push({ key: candidate.key, end, mark });
		}
		previousKeys = new Set(marks.map(markKey));
		const segmentEnd = new Map(stack.map((segment) => [segment.mark, segment.end]));
		return {
			node: { ...node, marks: stack.map((segment) => segment.mark) },
			reopened,
			segmentEnd,
		};
	});
}
