// @vitest-environment jsdom

import { Editor } from "@tiptap/core";
import { MarkdownManager } from "@tiptap/markdown";
import StarterKit from "@tiptap/starter-kit";
import { describe, expect, it } from "vite-plus/test";
import { calloutDecorationsForNode, parseCalloutMarker } from "../extensions/calloutDecorations";
import { GlyphMarkdown } from "../extensions/glyphMarkdown";
import { HtmlCommentBlock, HtmlCommentInline } from "../extensions/htmlComment";
import {
	markdownFidelityExtensions,
	markdownFidelityStarterKitOptions,
} from "../extensions/markdownFidelity";
import { GlyphTaskItem, GlyphTaskList } from "../extensions/taskItem";
import { WikiLink } from "../extensions/wikiLink";
import { applyTaskLineEdit, findTaskItemLine } from "../taskFields/taskItemLine";
import { planTaskFieldWrite } from "../taskFields/taskLineFields";
import { postprocessMarkdownFromEditor, preprocessMarkdownForEditor } from "./editorMarkdownBridge";

const glyphStarterKit = [
	StarterKit.configure(markdownFidelityStarterKitOptions),
	...markdownFidelityExtensions,
];

function roundTripThroughEditor(markdown: string): string {
	const manager = new MarkdownManager({
		extensions: [...glyphStarterKit, HtmlCommentBlock, HtmlCommentInline],
		markedOptions: { gfm: true, breaks: false },
	});
	return postprocessMarkdownFromEditor(
		manager.serialize(manager.parse(preprocessMarkdownForEditor(markdown))),
	);
}

function createGlyphMarkdownEditor(markdown: string): Editor {
	return new Editor({
		extensions: [
			...glyphStarterKit,
			HtmlCommentBlock,
			HtmlCommentInline,
			GlyphMarkdown.configure({ markedOptions: { gfm: true, breaks: false } }),
		],
		content: preprocessMarkdownForEditor(markdown),
		contentType: "markdown",
	});
}

function createTaskEditor(markdown: string): Editor {
	return new Editor({
		element: document.createElement("div"),
		extensions: [
			...glyphStarterKit,
			GlyphTaskList,
			GlyphTaskItem,
			WikiLink,
			GlyphMarkdown.configure({ markedOptions: { gfm: true, breaks: false } }),
		],
		content: preprocessMarkdownForEditor(markdown),
		contentType: "markdown",
	});
}

function saveTaskEditor(editor: Editor): string {
	return postprocessMarkdownFromEditor(editor.getMarkdown()).trimEnd();
}

function firstTaskItemPos(editor: Editor): number {
	let found = -1;
	editor.state.doc.descendants((node, pos) => {
		if (found === -1 && node.type.name === "taskItem") found = pos;
		return found === -1;
	});
	return found;
}

function setFirstTaskChecked(editor: Editor, checked: boolean): void {
	const pos = firstTaskItemPos(editor);
	const node = editor.state.doc.nodeAt(pos);
	editor.view.dispatch(editor.state.tr.setNodeMarkup(pos, undefined, { ...node?.attrs, checked }));
}

function saveThroughGlyphMarkdown(markdown: string): string {
	return postprocessMarkdownFromEditor(createGlyphMarkdownEditor(markdown).getMarkdown());
}

describe("editorMarkdownBridge", () => {
	it("preserves literal escaped footnotes", () => {
		expect(roundTripThroughEditor(String.raw`Literal \[^note\] text`)).toBe(
			String.raw`Literal \[^note\] text`,
		);
	});

	it("preserves footnote IDs containing a backslash", () => {
		expect(roundTripThroughEditor(String.raw`See [^a\b].`)).toBe(String.raw`See [^a\b].`);
	});

	it("preserves footnote references and definitions", () => {
		const markdown = "See [^note].\n\n[^note]: Footnote text";
		const preprocessed = preprocessMarkdownForEditor(markdown);
		expect(preprocessed).toContain(String.raw`\[^note\]`);
		expect(roundTripThroughEditor(markdown)).toContain("See [^note].");
		expect(roundTripThroughEditor(markdown)).toContain("[^note]: Footnote text");
	});

	it("preserves comments followed by text", () => {
		expect(roundTripThroughEditor("<!--page break--> text")).toBe("<!--page break--> text");
		expect(roundTripThroughEditor("<!--\npage break\n--> text")).toBe("<!--\npage break\n--> text");
	});

	it("preserves standalone and inline comments", () => {
		expect(roundTripThroughEditor("<!--page break-->\n\nBefore <!--note--> after")).toContain(
			"<!--page break-->",
		);
		expect(roundTripThroughEditor("Before <!--note--> after")).toBe("Before <!--note--> after");
	});

	it("preserves footnotes after a fence-looking line inside a comment", () => {
		const markdown = "<!-- note\n```\n-->\n\nSee [^note].";
		expect(roundTripThroughEditor(markdown)).toContain("See [^note].");
	});

	it("does not treat an inline code comment marker as a comment", () => {
		const markdown = "`<!--` See [^note].";
		expect(roundTripThroughEditor(markdown)).toContain("See [^note].");
	});
	it("keeps non-wikilink markdown unchanged", () => {
		const md = "# Title\n\nRegular [link](https://example.com)";
		expect(preprocessMarkdownForEditor(md)).toBe(md);
		expect(postprocessMarkdownFromEditor(md)).toBe(md);
	});

	it("canonicalizes valid wikilinks", () => {
		const md = "Jump to [[ Note#^abc | Alias ]] now";
		expect(preprocessMarkdownForEditor(md)).toBe("Jump to [[Note#^abc|Alias]] now");
	});

	it("bridges supported colored spans to internal editor tokens and back", () => {
		const md =
			'Use <span data-glyph-color="blue" style="color: var(--glyph-inline-color-blue)">**focus**</span> here';
		const preprocessed = preprocessMarkdownForEditor(md);
		expect(preprocessed).toBe("Use {{glyph-color:blue}}**focus**{{/glyph-color}} here");
		expect(postprocessMarkdownFromEditor(preprocessed)).toBe(md);
	});

	it("bridges supported highlighted marks to internal editor tokens and back", () => {
		const md =
			'Use <mark data-glyph-highlight="blue" style="background-color: var(--glyph-inline-highlight-blue, rgba(59, 155, 220, 0.22))">**focus**</mark> here';
		const preprocessed = preprocessMarkdownForEditor(md);
		expect(preprocessed).toBe("Use {{glyph-highlight:blue}}**focus**{{/glyph-highlight}} here");
		expect(postprocessMarkdownFromEditor(preprocessed)).toBe(md);
		expect(
			postprocessMarkdownFromEditor(
				"Use {{glyph-highlight:yellow}}**focus**{{/glyph-highlight}} here",
			),
		).toBe("Use ==**focus**== here");
	});

	it("preserves malformed wikilink-like text", () => {
		const md = "Bad [[#Heading]] input";
		expect(postprocessMarkdownFromEditor(md)).toBe(md);
	});

	it("restores escaped callout markers with numeric kinds and folds", () => {
		const serialized = [String.raw`> \[!NOTE2\]-`, String.raw`> \[!TIP\]+`].join("\n");

		expect(postprocessMarkdownFromEditor(serialized)).toBe("> [!NOTE2]-\n> [!TIP]+");
	});

	it("reads a callout title from the first line only and hides just that line", () => {
		const cases = [
			{
				markdown: "> [!note] Why this matters\n> Reading comfort wins.",
				marker: { kind: "note", title: "Why this matters" },
				hidden: "[!note] Why this matters\n",
			},
			{
				markdown: "> [!tip]\n> Callouts without a title fall back to their type name.",
				marker: { kind: "tip", title: "Tip" },
				hidden: "[!tip]\n",
			},
			{
				markdown: "> [!warning] Watch dark mode\n>\n> Use an off-white.",
				marker: { kind: "warning", title: "Watch dark mode" },
				hidden: "[!warning] Watch dark mode",
			},
		];
		for (const { markdown, marker, hidden } of cases) {
			const { doc } = createGlyphMarkdownEditor(markdown).state;
			const quote = doc.child(0);
			expect(parseCalloutMarker(quote.child(0).textContent)).toEqual(marker);
			const markerLine = calloutDecorationsForNode(quote, 0)[1];
			expect(markerLine).toBeDefined();
			const from = markerLine?.from ?? 0;
			const to = markerLine?.to ?? 0;
			expect(doc.textBetween(from, to, "", "")).toBe(hidden);
		}
	});

	it("leaves extra blank lines as normal markdown input", () => {
		const md = "alpha\n\n\nbeta";
		const preprocessed = preprocessMarkdownForEditor(md);
		expect(preprocessed).toBe(md);
		expect(postprocessMarkdownFromEditor(preprocessed)).toBe(md);
	});

	it("preserves mixed whitespace-only lines through editor bridge round-trip", () => {
		const md = "alpha\n  \t \n\t\t\nbeta";
		const preprocessed = preprocessMarkdownForEditor(md);
		expect(postprocessMarkdownFromEditor(preprocessed)).toBe(md);
	});

	it("decodes legacy whitespace sentinels emitted by older editor sessions", () => {
		expect(postprocessMarkdownFromEditor("alpha\n\n\u200b\nbeta")).toBe("alpha\n\n\nbeta");
		expect(postprocessMarkdownFromEditor("alpha\n\u2060\u2061\nbeta")).toBe("alpha\n \nbeta");
	});

	it("preserves escaped dollar signs through editor bridge round-trip", () => {
		const md = String.raw`Price is \$5 and math is $x^2$.`;
		expect(postprocessMarkdownFromEditor(preprocessMarkdownForEditor(md))).toBe(md);
	});

	it("preserves literal placeholder sentinels through editor bridge round-trip", () => {
		const md = "Marker \uE000 and escape \uE001 here";
		expect(postprocessMarkdownFromEditor(preprocessMarkdownForEditor(md))).toBe(md);
	});

	it("saves typed plain-text <, > and & literally unless they would change meaning", () => {
		const editor = createGlyphMarkdownEditor("placeholder");
		const text = "  >a -> b & c <d> AT&T &copy; 1 < 2 <3@example.com>";
		editor.commands.setContent({
			type: "doc",
			content: [{ type: "paragraph", content: [{ type: "text", text }] }],
		});
		expect(postprocessMarkdownFromEditor(editor.getMarkdown())).toBe(
			"  &gt;a -> b & c &lt;d> AT&T &copy; 1 < 2 &lt;3@example.com>",
		);
	});

	it.each([
		["a -&gt; b &amp; c &lt;d&gt;", "a -> b & c &lt;d>"],
		["1 < 2 && 3 > 2 <= 4 <3", "1 < 2 && 3 > 2 <= 4 <3"],
		["typed &amp;amp; and &amp;lt;", "typed &amp;amp; and &amp;lt;"],
		["x &lt;b&gt;bold&lt;/b&gt; &lt;!-- c --&gt;", "x &lt;b>bold&lt;/b> &lt;!-- c -->"],
		["&gt; not a quote", "&gt; not a quote"],
		["a\n&gt; not a quote", "a\n&gt; not a quote"],
		["**a** -> b", "**a** -> b"],
		["`a < b && <c>`", "`a < b && <c>`"],
		["```\n<div>&amp;</div>\n```", "```\n<div>&amp;</div>\n```"],
	])("round-trips plain-text entities in %j", (markdown, saved) => {
		expect(saveThroughGlyphMarkdown(markdown)).toBe(saved);
		expect(saveThroughGlyphMarkdown(saved)).toBe(saved);
	});

	it.each([" ", "x", "X", "/", "-", ">", "!"])("round-trips the task status %j", (status) => {
		const markdown = `- [${status}] Send deck [due:: 2026-12-04]\n  - [${status}] Nested child`;
		expect(saveTaskEditor(createTaskEditor(markdown))).toBe(markdown);
	});

	it("keeps task fields, tags, emoji aliases and moved markers as literal text", () => {
		const markdown = [
			"- [ ] File taxes #finance [priority:: highest] [due:: 2027-04-15]",
			"- [x] Renew passport [due:: 2026-11-20] [completion:: 2026-11-19]",
			"- [-] Old idea [cancelled:: 2026-11-27]",
			"- [ ] Ask [[Bob]] [owner:: [[Bob]]] [my_key:: some value]",
			"- [ ] Emoji 📅 2026-12-04 ⏫",
			"- [ ] Carried [due:: 2026-12-04] ***Moved to*** [[2026-11-28]]",
			"- [ ] Code `[due:: 2026-12-04]` stays code",
		].join("\n");
		expect(saveTaskEditor(createTaskEditor(markdown))).toBe(markdown);
	});

	it("keeps numbered tasks and ordered lists intact", () => {
		const markdown = "1. [ ] Numbered task [due:: 2026-12-04]\n2. [x] Done\n3. Plain item";
		expect(saveTaskEditor(createTaskEditor(markdown))).toBe(markdown);
	});

	it("loads numbered checklists as task items that keep their numbers", () => {
		const editor = createTaskEditor("3) [ ] a\n4) [/] b");
		const taskList = editor.state.doc.firstChild;
		expect(taskList?.type.name).toBe("taskList");
		expect(taskList?.attrs).toMatchObject({ ordered: true, start: 3, delimiter: ")" });
		expect(saveTaskEditor(editor)).toBe("3) [ ] a\n4) [/] b");
	});

	it.each([
		["1. a\n    - b\n    - c\n2. d", "1. a\n   - b\n   - c\n2. d"],
		["1. a\n\t- [ ] b\n\t- [x] c\n2. d", "1. a\n   - [ ] b\n   - [x] c\n2. d"],
		["- [ ] a\n\t- [ ] b\n\t- [x] c", "- [ ] a\n  - [ ] b\n  - [x] c"],
		["10. a\n    - b\n11. c", "10. a\n    - b\n11. c"],
		["1. a\n  - b\n  - c\n2. d", "1. a\n   - b\n   - c\n2. d"],
		["10. a\n   - [ ] b\n     1. c\n11. d", "10. a\n    - [ ] b\n      1. c\n11. d"],
		["```\n1. a\n  - b\n```", "```\n1. a\n  - b\n```"],
		[
			"- item  \n  2\\. more\n- [ ] task\n  10\\) more",
			"- item  \n  2\\. more\n- [ ] task\n  10\\) more",
		],
		["I was born in\n1990. It was fine.", "I was born in\n1990. It was fine."],
		["- a\n- [ ] b\n- c", "- a\n- [ ] b\n- c"],
		["* a\n* b\n\n+ c\n+ d", "* a\n* b\n\n+ c\n+ d"],
		["1) a\n2) b", "1) a\n2) b"],
		["1\\. a\n\n\\# b\n\na\n\\- b\n1\\. c\n\\===", "1\\. a\n\n\\# b\n\na\n\\- b\n1\\. c\n\\==="],
		["snake_case a * b [x] \\[y\\](z)", "snake_case a * b [x] \\[y\\](z)"],
		[
			"_it_ and __bold__ and <b>b</b> <kbd>K</kbd> H<sub>2</sub>O",
			"_it_ and __bold__ and <b>b</b> <kbd>K</kbd> H<sub>2</sub>O",
		],
		[
			"Title\n=====\n\n***\n\na\\\nb\n\n## Closed ##",
			"Title\n=====\n\n***\n\na\\\nb\n\n## Closed ##",
		],
		['x <abbr title="y">z</abbr> &copy; List<T>', 'x <abbr title="y">z</abbr> &copy; List<T>'],
	])("keeps the source style of %j", (markdown, saved) => {
		expect(saveTaskEditor(createTaskEditor(markdown))).toBe(saved);
		expect(saveTaskEditor(createTaskEditor(saved))).toBe(saved);
	});

	it("toggles any open status to done and done back to todo", () => {
		const editor = createTaskEditor("- [/] In progress");
		setFirstTaskChecked(editor, true);
		expect(saveTaskEditor(editor)).toBe("- [x] In progress");
		setFirstTaskChecked(editor, false);
		expect(saveTaskEditor(editor)).toBe("- [ ] In progress");
	});

	it("appends a task field after trimming trailing spaces", () => {
		const editor = createTaskEditor("- [ ] Ship it");
		const pos = firstTaskItemPos(editor) + 2;
		const line = findTaskItemLine(editor, pos);
		if (!line) throw new Error("task line not found");
		editor.view.dispatch(editor.state.tr.insertText("  ", line.lineStart + line.text.length));
		const spaced = findTaskItemLine(editor, pos);
		if (!spaced) throw new Error("task line not found");
		applyTaskLineEdit(
			editor,
			spaced,
			planTaskFieldWrite({ ...spaced, key: "due", value: "2026-12-04" }),
			pos,
		);
		expect(saveTaskEditor(editor)).toBe("- [ ] Ship it  [due:: 2026-12-04]");
	});

	it("writes task fields in priority, due order before a moved marker", () => {
		const editor = createTaskEditor("- [ ] Ship it ***Moved to*** [[2026-11-28]]");
		const writeField = (key: "due" | "priority", value: string) => {
			const pos = firstTaskItemPos(editor) + 2;
			const line = findTaskItemLine(editor, pos);
			if (!line) throw new Error("task line not found");
			applyTaskLineEdit(editor, line, planTaskFieldWrite({ ...line, key, value }), pos);
		};
		writeField("due", "2026-12-04");
		writeField("priority", "high");
		writeField("due", "2026-12-05");
		expect(saveTaskEditor(editor)).toBe(
			"- [ ] Ship it  [priority:: high]  [due:: 2026-12-05] ***Moved to*** [[2026-11-28]]",
		);
	});
});
