import type { Editor } from "@tiptap/core";
import type { MarkdownManager } from "@tiptap/markdown";
import type { Node as ProseMirrorNode } from "@tiptap/pm/model";
import { blockItems } from "./blockItems";

export interface TokenSpan {
	from: number;
	to: number;
}

interface TokenizedMarkdown {
	spans: TokenSpan[];
	definitions: string;
}

function markdownManagerOf(editor: Editor): MarkdownManager {
	if (!editor.markdown) throw new Error("Markdown serializer is unavailable.");
	return editor.markdown;
}

export function parseBlocks(
	editor: Editor,
	preprocessed: string,
	definitions: string,
): ProseMirrorNode[] {
	const needsDefinitions = definitions !== "" && preprocessed.includes("[");
	const markdown = needsDefinitions ? `${preprocessed}\n\n${definitions}` : preprocessed;
	const { content = [] } = markdownManagerOf(editor).parse(markdown);
	return content.map((node) => editor.schema.nodeFromJSON(node));
}

function hasText(text: string): boolean {
	return /[^ \t\n]/.test(text);
}

function findTokenStart(editor: Editor, text: string, raw: string, offset: number): number | null {
	let start = text.indexOf(raw, offset);
	while (start !== -1) {
		if (start === offset) return start;
		const skipped = blockItems(parseBlocks(editor, text.slice(offset, start), ""));
		if (text[start - 1] === "\n" && skipped.items.length === 0) return start;
		start = text.indexOf(raw, start + 1);
	}
	return null;
}

export function tokenizeBlocks(editor: Editor, text: string): TokenizedMarkdown {
	const { instance } = markdownManagerOf(editor);
	const lines = text.split("\n");
	const spans: TokenSpan[] = [];
	const definitions: string[] = [];
	let offset = 0;
	let line = 0;
	const addSpan = (end: number) => {
		const from = line;
		const raw = text.slice(offset, end);
		offset = end;
		line += raw.split("\n").length - 1;
		if (!hasText(raw)) return;
		let to = raw.endsWith("\n") ? line : line + 1;
		while (!hasText(lines[to - 1])) to -= 1;
		spans.push({ from, to });
	};
	for (const token of new instance.Lexer(instance.defaults).lex(text)) {
		const start = findTokenStart(editor, text, token.raw, offset);
		if (start === null) {
			return { spans: [{ from: 0, to: lines.length }], definitions: definitions.join("\n") };
		}
		if (start > offset) addSpan(start);
		if (token.type === "def") definitions.push(token.raw.trimEnd());
		addSpan(start + token.raw.length);
	}
	if (offset < text.length) addSpan(text.length);
	return { spans, definitions: definitions.join("\n") };
}
