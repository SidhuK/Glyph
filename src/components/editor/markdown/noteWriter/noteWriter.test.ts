// @vitest-environment jsdom

import { Editor } from "@tiptap/core";
import { afterEach, describe, expect, it } from "vite-plus/test";
import { replaceNoteFrontmatter, splitNoteSource } from "../../../../lib/noteSource";
import { splitYamlFrontmatter } from "../../../../lib/notePreview";
import { createEditorExtensions } from "../../extensions";
import { createGlyphMathExtensions } from "../../extensions/math/markdownMath";
import { preprocessMarkdownForEditor } from "../editorMarkdownBridge";
import { noteMarkdown, rememberNoteSource } from "./index";

const FENCE = "```";
const openEditors: Editor[] = [];

function openNote(markdown: string): Editor {
	const editor = new Editor({
		element: document.createElement("div"),
		extensions: createEditorExtensions({
			additionalExtensions: createGlyphMathExtensions({ onEditRequest: () => undefined }),
		}),
		content: preprocessMarkdownForEditor(splitYamlFrontmatter(markdown).body),
		contentType: "markdown",
	});
	rememberNoteSource(editor, markdown);
	openEditors.push(editor);
	return editor;
}

function replaceText(editor: Editor, search: string, replacement: string): void {
	let from = -1;
	editor.state.doc.descendants((node, pos) => {
		const index = node.text?.indexOf(search) ?? -1;
		if (from === -1 && index !== -1) from = pos + index;
	});
	if (from === -1) throw new Error(`"${search}" is not in the note`);
	editor.view.dispatch(editor.state.tr.insertText(replacement, from, from + search.length));
}

function blockRange(editor: Editor, index: number): { from: number; to: number } {
	let from = 0;
	for (let before = 0; before < index; before += 1) from += editor.state.doc.child(before).nodeSize;
	return { from, to: from + editor.state.doc.child(index).nodeSize };
}

function save(editor: Editor, markdown: string): string {
	return noteMarkdown(editor, splitNoteSource(markdown).frontmatter);
}

afterEach(() => {
	for (const editor of openEditors.splice(0)) editor.destroy();
});

const UNTOUCHED_SAMPLES: [string, string][] = [
	["final newline", "Edit me.\n"],
	["no final newline", "Edit me."],
	["Windows line endings", "Edit me.\r\n\r\n- a\r\n- b\r\n\r\nEnd.\r\n"],
	["blank lines after frontmatter", "---\ntitle: x\n---\n\n\nEdit me.\n"],
	["hidden comment", "Edit me.\n\n[//]: # (private comment)\n\nEnd.\n"],
	["unused definition", "Edit me.\n\n[id]: https://example.com\n\nEnd.\n"],
	["repeated definition", "Edit me.\n\n[id]: https://a.com\n[id]: https://b.com\n\nSee [x][id].\n"],
	["reference link", "Edit me.\n\nSee [x][id].\n\n[id]: https://example.com\n"],
	["definition in a quote", "Edit me.\n\n> [id]: https://example.com\n\nSee [x][id].\n"],
	["definition in a list", "Edit me.\n\n- a\n\n  [id]: https://example.com\n\nSee [x][id].\n"],
	["two comments", "[//]: # (one)\n\nEdit me.\n\n[//]: # (two)\n"],
	["unclosed fence", "[id]: https://example.com\n\nEdit me.\n\n~~~~txt\n[x]\n"],
	["footnote paragraphs", "Edit me.\n\nA[^1]\n\n[^1]: one\n\n    second\n"],
	["non-breaking space", "Edit me.\n\n10\u00a0km\n"],
	["non-breaking space entity", "Edit me.\n\n10&nbsp;km\n"],
	["entity in code", `Edit me.\n\n${FENCE}html\na&nbsp;b\n${FENCE}\n`],
	["single tildes", "Edit me.\n\n~5-~10 min\n"],
	["underline tag", "Edit me.\n\nDo it <u>now</u>\n"],
	["angle bracket link", "Edit me.\n\n[b](<a b.md>)\n"],
	["angle bracket image", "Edit me.\n\n![alt](<my img.png>)\n"],
	["compact table", "Edit me.\n\n|a|b|\n|-|-|\n|longer|c|\n"],
	["loose list", "Edit me.\n\n- a\n\n- b\n"],
	["four-space nesting", "Edit me.\n\n- a\n    - b\n"],
	["mixed task list", "Edit me.\n\n- a\n- [ ] b\n- c\n\nEnd.\n"],
	["raw HTML", "Edit me.\n\n<div>\n\n<p>a</p>\n\n</div>\n\n<div>b</div>\n\nEnd.\n"],
	["blank lines after a comment", "Edit me.\n\n<!-- note -->\n\n\n\n\nEnd.\n"],
	["extra blank lines", "Edit me.\n\nA.\n\n\n\n\n\nB.\n\n\n"],
	["tight heading", "# Title\nEdit me.\n## Next\nEnd.\n"],
];

describe("noteWriter", () => {
	it.each(UNTOUCHED_SAMPLES)("saves and undoes only the edited words: %s", (_name, markdown) => {
		const editor = openNote(markdown);
		replaceText(editor, "Edit me.", "Edited.");
		expect(save(editor, markdown)).toBe(markdown.replace("Edit me.", "Edited."));
		editor.commands.undo();
		expect(save(editor, markdown)).toBe(markdown);
	});

	it("keeps blocks between two separate edits", () => {
		const markdown = "First.\n\n|a|b|\n|-|-|\n|c|d|\n\n10&nbsp;km\n\nLast.\n";
		const editor = openNote(markdown);
		replaceText(editor, "First.", "One.");
		replaceText(editor, "Last.", "Two.");
		expect(save(editor, markdown)).toBe("One.\n\n|a|b|\n|-|-|\n|c|d|\n\n10&nbsp;km\n\nTwo.\n");
	});

	it("keeps a hidden comment when the block before or after it is deleted", () => {
		const markdown = "One.\n\n[//]: # (note)\n\nTwo.\n\nThree.\n";
		const beforeDeleted = openNote(markdown);
		beforeDeleted.commands.deleteRange(blockRange(beforeDeleted, 0));
		expect(save(beforeDeleted, markdown)).toBe("[//]: # (note)\n\nTwo.\n\nThree.\n");
		const afterDeleted = openNote(markdown);
		afterDeleted.commands.deleteRange(blockRange(afterDeleted, 1));
		expect(save(afterDeleted, markdown)).toBe("One.\n\n[//]: # (note)\n\nThree.\n");
	});

	it("keeps a definition that untouched text uses when its list is edited", () => {
		const markdown = "- item\n\n  [id]: https://example.com\n\nSee [x][id].\n";
		const editor = openNote(markdown);
		replaceText(editor, "item", "edited");
		expect(save(editor, markdown)).toBe("- edited\n\nSee [x][id].\n\n[id]: https://example.com\n");
		editor.commands.undo();
		expect(save(editor, markdown)).toBe(markdown);
	});

	it("reopens an added empty paragraph as the same content", () => {
		const markdown = "One.\n\nTwo.\n";
		const editor = openNote(markdown);
		editor.commands.insertContentAt(blockRange(editor, 0).to, { type: "paragraph" });
		const saved = save(editor, markdown);
		expect(openNote(saved).getJSON()).toEqual(editor.getJSON());
	});

	it("separates a heading turned into text from the line above it", () => {
		const markdown = "Intro.\n# Title\n\nEnd.\n";
		const editor = openNote(markdown);
		editor.commands.setTextSelection(blockRange(editor, 1).from + 1);
		editor.commands.setParagraph();
		expect(save(editor, markdown)).toBe("Intro.\n\nTitle\n\nEnd.\n");
	});

	it("does not treat a loaded image as an edit", () => {
		const markdown = "Edit me.\n\n![alt](<my img.png>)\n";
		const editor = openNote(markdown);
		const { from } = blockRange(editor, 1);
		const attrs = {
			...editor.state.doc.child(1).attrs,
			src: "glyphasset://localhost/my%20img.png",
		};
		editor.view.dispatch(editor.state.tr.setNodeMarkup(from, undefined, attrs));
		expect(save(editor, markdown)).toBe(markdown);
	});

	it("replaces frontmatter without touching the body", () => {
		const markdown = "---\r\ntitle: a\r\n---\r\n\r\n\r\n10&nbsp;km\r\n";
		expect(replaceNoteFrontmatter(markdown, "---\ntitle: b\n---\n")).toBe(
			"---\r\ntitle: b\r\n---\r\n\r\n\r\n10&nbsp;km\r\n",
		);
	});
});
