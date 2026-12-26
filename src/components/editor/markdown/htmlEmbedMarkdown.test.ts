import { describe, expect, it } from "vite-plus/test";
import { postprocessHtmlEmbeds, preprocessHtmlEmbeds } from "./htmlEmbedMarkdown";
import { postprocessMarkdownFromEditor, preprocessMarkdownForEditor } from "./editorMarkdownBridge";

describe("htmlEmbedMarkdown", () => {
	it("converts raw div blocks to fenced html and back", () => {
		const md = "<div>Live</div>";
		const preprocessed = preprocessHtmlEmbeds(md);
		expect(preprocessed).toContain("```html");
		expect(preprocessed).toContain("<!--glyph-raw-html-embed-->");
		expect(postprocessHtmlEmbeds(preprocessed)).toBe(md);
	});

	it.each([
		["text", "```text\n<div>Not an embed</div>\n```"],
		["html", "```html\n<div>Hello</div>\n```"],
		["svg", '```svg\n<svg viewBox="0 0 10 10" />\n```'],
	])("leaves raw html inside an existing %s fence untouched", (_language, md) => {
		expect(preprocessHtmlEmbeds(md)).toBe(md);
		expect(postprocessHtmlEmbeds(md)).toBe(md);
	});

	it("classifies svg-only raw runs as svg fences", () => {
		const md = '<svg viewBox="0 0 10 10" xmlns="http://www.w3.org/2000/svg"></svg>';
		const preprocessed = preprocessHtmlEmbeds(md);
		expect(preprocessed).toContain("```svg");
		expect(postprocessHtmlEmbeds(preprocessed)).toBe(md);
	});

	it("parses script blocks that contain a closing tag inside a string", () => {
		const md = '<script>const markup = "</script>";</script>';
		expect(preprocessHtmlEmbeds(md)).toContain("```html");
		expect(postprocessHtmlEmbeds(preprocessHtmlEmbeds(md))).toBe(md);
	});

	it.each([
		["a blank line and a paragraph after a div", "Intro\n\n<div>hi</div>\n\nAfter."],
		["a paragraph after two divs", "<div>a</div>\n<div>b</div>\n\nAfter."],
		["a heading after an svg", "<svg><rect/></svg>\n\n## Heading"],
		["a paragraph on the line after a div", "<div>hi</div>\nAfter."],
		["text after a closing tag on the same line", "<div>hi</div> tail\n\nAfter."],
	])("keeps %s", (_name, md) => {
		const preprocessed = preprocessHtmlEmbeds(md);
		expect(preprocessed).toMatch(/\n```\n/);
		expect(postprocessHtmlEmbeds(preprocessed)).toBe(md);
	});

	it("does not hang on a self-closing svg tag", () => {
		const md = '<svg width="1" height="1"/>';
		const preprocessed = preprocessHtmlEmbeds(md);
		expect(preprocessed).toContain("```svg");
		expect(preprocessed).toContain("<!--glyph-raw-html-embed-->");
		expect(postprocessHtmlEmbeds(preprocessed)).toBe(md);
	});
});

describe("editorMarkdownBridge html embeds", () => {
	it("round-trips raw html embeds through the editor bridge", () => {
		const md = "<div>Bridge raw</div>";
		expect(postprocessMarkdownFromEditor(preprocessMarkdownForEditor(md))).toBe(md);
	});
});
