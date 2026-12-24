import { splitNoteSource, toLf } from "./noteSource";

const NOTE_PREVIEW_LINE_LIMIT = 20;

export function notePreviewContent(text: string): string {
	const { frontmatter, body } = splitYamlFrontmatter(text);
	const content = frontmatter ? body.trim() : body;
	const lines = content.split("\n", NOTE_PREVIEW_LINE_LIMIT + 1);
	if (lines.length <= NOTE_PREVIEW_LINE_LIMIT) return content;
	return `${lines.slice(0, NOTE_PREVIEW_LINE_LIMIT).join("\n")}\n…`;
}

export function splitYamlFrontmatter(markdown: string): {
	frontmatter: string | null;
	body: string;
} {
	const { frontmatter, body } = splitNoteSource(markdown ?? "");
	return { frontmatter: frontmatter === null ? null : toLf(frontmatter), body: toLf(body) };
}

const HEADING_LINE = /^#{1,6}\s+/;

function plainMarkdownLine(line: string): string {
	return line
		.replace(HEADING_LINE, "")
		.replace(/^>\s?/, "")
		.replace(/^(?:[-*+]|\d{1,9}[.)])\s+\[[ xX]\]\s+/, "")
		.replace(/^[-*+]\s+/, "")
		.replace(/^\d+\.\s+/, "")
		.replace(/!\[([^\]]*)\]\([^)]+\)/g, "$1")
		.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
		.replace(/[*_`~]/g, "")
		.replace(/\s+/g, " ")
		.trim();
}

interface MarkdownPreviewSnippetOptions {
	readonly lineLimit?: number;
}

export function markdownPreviewSnippet(
	markdown: string,
	{ lineLimit = 1 }: MarkdownPreviewSnippetOptions = {},
): string {
	const { body } = splitYamlFrontmatter(markdown);
	const lines: string[] = [];
	let inFence = false;

	for (const rawLine of body.replace(/\r\n?/g, "\n").split("\n")) {
		const trimmed = rawLine.trim();
		if (trimmed.startsWith("```") || trimmed.startsWith("~~~")) {
			inFence = !inFence;
			continue;
		}
		if (inFence || !trimmed) continue;
		const line = plainMarkdownLine(trimmed);
		if (!line) continue;
		lines.push(line);
		if (lines.length >= lineLimit) break;
	}

	return lines.join(" ");
}
