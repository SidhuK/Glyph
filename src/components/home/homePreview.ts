import { previewLines } from "../app/allDocsPreviewLines";

export type HomeLine =
	| { key: string; kind: "task"; text: string; checked: boolean }
	| { key: string; kind: "heading" | "quote" | "list" | "code" | "body"; text: string };

const TASK_LINE = /^\s*[-*+]\s+\[([ xX])\]\s+/;
const PAPER_MARKS = /^[#>\-*\s]+|\[[ xX]\]\s/gm;
const LEAD = 24;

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

export function previewFrom(preview: string, query: string): string {
	if (!query) return preview;
	const wanted = query.toLowerCase();
	const lines = preview.split("\n");
	const at = lines.findIndex((line) => line.toLowerCase().includes(wanted));
	if (at < 0) return preview;
	const [line, ...rest] = lines.slice(at);
	const before = line.toLowerCase().indexOf(wanted);
	const start = before > LEAD ? line.lastIndexOf(" ", before - LEAD / 2) + 1 : 0;
	return [start ? `…${line.slice(start)}` : line, ...rest].join("\n");
}
