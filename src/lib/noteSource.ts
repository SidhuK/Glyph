const LINE_BREAK = String.raw`(?:\r\n|\r(?!\n)|\n)`;
const FRONTMATTER_RE = new RegExp(
	String.raw`^---${LINE_BREAK}[\s\S]*?${LINE_BREAK}---${LINE_BREAK}`,
);

export type LineEnding = "\n" | "\r\n";

interface NoteSourceParts {
	frontmatter: string | null;
	body: string;
}

export function toLf(text: string): string {
	return text.replace(/\r\n?/g, "\n");
}

export function withLineEnding(text: string, lineEnding: LineEnding): string {
	return lineEnding === "\n" ? text : text.replace(/\n/g, lineEnding);
}

export function lineEndingOf(markdown: string): LineEnding {
	const windowsBreaks = markdown.match(/\r\n/g)?.length ?? 0;
	const allBreaks = markdown.match(/\n/g)?.length ?? 0;
	return windowsBreaks * 2 > allBreaks ? "\r\n" : "\n";
}

export function splitNoteSource(markdown: string): NoteSourceParts {
	const frontmatter = FRONTMATTER_RE.exec(markdown)?.[0] ?? null;
	return { frontmatter, body: markdown.slice(frontmatter?.length ?? 0) };
}

export function replaceNoteFrontmatter(markdown: string, frontmatter: string | null): string {
	const { body } = splitNoteSource(markdown);
	const nextFrontmatter = toLf(frontmatter ?? "").trimEnd();
	if (!nextFrontmatter) return body;
	return withLineEnding(`${nextFrontmatter}\n`, lineEndingOf(markdown)) + body;
}
