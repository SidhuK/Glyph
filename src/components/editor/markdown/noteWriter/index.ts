import type { Editor } from "@tiptap/core";
import { type LineEnding, lineEndingOf, splitNoteSource } from "../../../../lib/noteSource";
import { type SourceDocument, parseSourceDocument } from "./sourceDocument";
import { writeBody } from "./writeBody";

interface LoadedNote {
	body: string;
	lineEnding: LineEnding;
	document: SourceDocument | null;
}

const loadedNotes = new WeakMap<Editor, LoadedNote>();

export function rememberNoteSource(editor: Editor, markdown: string): void {
	loadedNotes.set(editor, {
		body: splitNoteSource(markdown).body,
		lineEnding: lineEndingOf(markdown),
		document: null,
	});
}

export function noteMarkdown(editor: Editor, frontmatter: string | null): string {
	const loaded = loadedNotes.get(editor);
	if (!loaded) throw new Error("The note's source is unavailable.");
	loaded.document ??= parseSourceDocument(editor, loaded.body);
	return (frontmatter ?? "") + writeBody(editor, loaded.document, loaded.lineEnding);
}
