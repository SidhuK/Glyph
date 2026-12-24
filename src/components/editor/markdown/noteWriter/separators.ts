import { type LineEnding, toLf, withLineEnding } from "../../../../lib/noteSource";
import { continuesMarkdownList } from "../../extensions/markdownFidelity/blockSeparators";
import type { BlockItem } from "./blockItems";
import type { SourceGap } from "./sourceDocument";

const STARTS_WITH_BLANK_LINE_RE = /^\n[ \t]*\n/;
const LINE_BREAK_END_RE = /[\r\n]$/;
const ENDS_WITH_BLANK_LINE_RE = /\n[ \t]*\n[ \t]*$/;

export interface Joint {
	left: readonly BlockItem[] | null;
	right: readonly BlockItem[] | null;
	blanks: number;
	gaps: readonly SourceGap[];
}

function separatorText({ left, right, blanks, gaps }: Joint): string {
	const hidden = gaps.flatMap((gap) => gap.hidden).map(toLf);
	const hiddenText = hidden.join("\n\n");
	const beforeBlock = "\n".repeat(2 * (blanks + 1));
	if (left && right) {
		if (hiddenText) return `\n\n${hiddenText}${beforeBlock}`;
		const previous = left[left.length - 1].node.toJSON();
		const continuesList = continuesMarkdownList(previous, right[0].node.toJSON());
		return blanks === 0 && continuesList ? "\n" : beforeBlock;
	}
	if (right) {
		const lead = toLf(gaps[0].text).startsWith("\n") ? "\n" : "";
		return lead + (hiddenText ? hiddenText + beforeBlock : "\n".repeat(2 * blanks));
	}
	const tail = LINE_BREAK_END_RE.test(gaps[gaps.length - 1]?.text ?? "") ? "\n" : "";
	if (!left) return hiddenText ? hiddenText + tail : "";
	return (hiddenText ? `\n\n${hiddenText}` : "") + "\n".repeat(2 * blanks) + tail;
}

export function newSeparator(joint: Joint, lineEnding: LineEnding): string {
	return withLineEnding(separatorText(joint), lineEnding);
}

export function keepsBlocksApart({ left, right }: Joint, separator: string): boolean {
	const text = toLf(separator);
	const isBlankEdge = !text.trim() && (!left || !right);
	if (isBlankEdge) return true;
	return (
		(!left || STARTS_WITH_BLANK_LINE_RE.test(text)) &&
		(!right || ENDS_WITH_BLANK_LINE_RE.test(text))
	);
}

function gapCandidates({ left, right, gaps }: Joint): readonly SourceGap[] {
	if (left && right) return gaps;
	if (right) return gaps.slice(0, 1);
	return left ? gaps.slice(-1) : [];
}

export function reusableGap(joint: Joint): SourceGap | null {
	const gap = gapCandidates(joint).find((candidate) => candidate.blanks === joint.blanks);
	if (!gap) return null;
	const losesHiddenText = joint.gaps.some((other) => other !== gap && other.hidden.length > 0);
	return losesHiddenText ? null : gap;
}
