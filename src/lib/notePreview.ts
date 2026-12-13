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
	const raw = markdown ?? "";
	const text = raw.includes("\r") ? raw.replace(/\r\n?/g, "\n") : raw;
	if (!text.startsWith("---\n")) return { frontmatter: null, body: text };
	const endIdx = text.indexOf("\n---\n", 4);
	if (endIdx === -1) return { frontmatter: null, body: text };
	const frontmatter = text.slice(0, endIdx + 5);
	const body = text.slice(endIdx + 5);
	return { frontmatter, body };
}

export function joinYamlFrontmatter(frontmatter: string | null, body: string): string {
	const fm = frontmatter?.trimEnd() ?? "";
	const b = body ?? "";
	if (!fm) return b;
	const normalizedBody = b.length ? b.replace(/^\n+/, "\n") : "";
	return `${fm}\n${normalizedBody}`;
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
	let pos = 0;

	while (pos <= body.length) {
		const nl = body.indexOf("\n", pos);
		const rawLine = nl === -1 ? body.slice(pos) : body.slice(pos, nl);
		const trimmed = rawLine.trim();
		if (trimmed.startsWith("```") || trimmed.startsWith("~~~")) {
			inFence = !inFence;
		} else if (!inFence && trimmed) {
			const line = plainMarkdownLine(trimmed);
			if (line) {
				lines.push(line);
				if (lines.length >= lineLimit) break;
			}
		}
		if (nl === -1) break;
		pos = nl + 1;
	}

	return lines.join(" ");
}
