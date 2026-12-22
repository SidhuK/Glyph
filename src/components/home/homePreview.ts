import { previewLines } from "../app/allDocsPreviewLines";

export type HomeLine =
	| { key: string; kind: "task"; text: string; checked: boolean }
	| { key: string; kind: "heading" | "quote" | "list" | "code" | "body"; text: string };

const TASK_LINE = /^\s*[-*+]\s+\[([ xX])\]\s+/;
const PAPER_MARKS = /^[#>\-*\s]+|\[[ xX]\]\s/gm;

export function homePreviewLines(preview: string, limit: number): HomeLine[] {
	const lines: HomeLine[] = [];
	for (const [index, raw] of preview.split("\n").entries()) {
		if (lines.length >= limit) break;
		const task = raw.match(TASK_LINE);
		for (const parsed of previewLines(raw)) {
			const key = `${index}:${parsed.key}`;
			lines.push(
				task
					? { key, kind: "task", text: parsed.text, checked: task[1] !== " " }
					: { key, kind: parsed.kind, text: parsed.text },
			);
		}
	}
	return lines;
}

export function paperText(preview: string): string {
	return preview.replace(PAPER_MARKS, "");
}
