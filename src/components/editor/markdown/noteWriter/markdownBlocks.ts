import type { Editor } from "@tiptap/core";
import type { MarkdownManager } from "@tiptap/markdown";
import type { Node as ProseMirrorNode } from "@tiptap/pm/model";
import type { Token } from "marked";
import { blockItems } from "./blockItems";

export interface TokenSpan {
	from: number;
	to: number;
}

export interface Definition {
	line: number;
	label: string;
	source: string;
}

export interface MarkdownPosition {
	line: number;
	definitions: readonly Definition[];
}

interface TokenizedMarkdown {
	spans: TokenSpan[];
	definitions: Definition[];
}

export const STANDALONE: MarkdownPosition = { line: 0, definitions: [] };

function markdownManagerOf(editor: Editor): MarkdownManager {
	if (!editor.markdown) throw new Error("Markdown serializer is unavailable.");
	return editor.markdown;
}

export function usedDefinitions(
	definitions: readonly Definition[],
	markdown: string,
): readonly Definition[] {
	const text = markdown.toLowerCase().replace(/\s+/g, " ");
	return definitions.filter(({ label }) => text.includes(label));
}

export function parseBlocks(
	editor: Editor,
	preprocessed: string,
	{ line, definitions }: MarkdownPosition,
): ProseMirrorNode[] {
	const used = usedDefinitions(definitions, preprocessed);
	const before = used.filter((definition) => definition.line < line);
	const after = used.filter((definition) => definition.line >= line);
	const sources = (group: readonly Definition[]) => group.map(({ source }) => source).join("\n");
	const markdown = [sources(before), preprocessed, sources(after)].filter(Boolean).join("\n\n");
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
		const skipped = blockItems(parseBlocks(editor, text.slice(offset, start), STANDALONE));
		if (text[start - 1] === "\n" && skipped.items.length === 0) return start;
		start = text.indexOf(raw, start + 1);
	}
	return null;
}

export function tokenizeBlocks(editor: Editor, text: string): TokenizedMarkdown {
	const { instance } = markdownManagerOf(editor);
	const lines = text.split("\n");
	const spans: TokenSpan[] = [];
	const definitions: Definition[] = [];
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
	const addDefinition = (token: Token) => {
		if (token.type !== "def") return;
		definitions.push({ line, label: `[${token.tag}]`, source: token.raw.trimEnd() });
	};
	for (const token of new instance.Lexer(instance.defaults).lex(text)) {
		const start = findTokenStart(editor, text, token.raw, offset);
		if (start === null) {
			return { spans: [{ from: 0, to: lines.length }], definitions };
		}
		if (start > offset) addSpan(start);
		void instance.walkTokens([token], addDefinition);
		addSpan(start + token.raw.length);
	}
	if (offset < text.length) addSpan(text.length);
	return { spans, definitions };
}
