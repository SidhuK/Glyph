// @vitest-environment jsdom

import { Editor } from "@tiptap/core";
import { MarkdownManager } from "@tiptap/markdown";
import { describe, expect, it } from "vite-plus/test";
import { createEditorExtensions } from "./index";

function createMarkdownManager() {
	return new MarkdownManager({
		extensions: createEditorExtensions({
			enableSlashCommand: false,
			enableWikiLinks: false,
			enableMarkdownLinkAutocomplete: false,
		}),
		markedOptions: {
			gfm: true,
			breaks: false,
		},
	});
}

function createEditor(markdown: string) {
	const element = document.createElement("div");
	document.body.appendChild(element);
	const editor = new Editor({
		extensions: createEditorExtensions({
			enableSlashCommand: false,
			enableWikiLinks: false,
			enableMarkdownLinkAutocomplete: false,
		}),
		content: markdown,
		contentType: "markdown",
		element,
	});

	return {
		editor,
		destroy() {
			editor.destroy();
			element.remove();
		},
	};
}

function findFirstTableCellPos(editor: Editor) {
	let match = -1;
	editor.state.doc.descendants((node, pos) => {
		if (match !== -1) return false;
		if (node.type.name !== "tableCell" && node.type.name !== "tableHeader") {
			return true;
		}
		match = pos;
		return false;
	});
	return match;
}

function tableShape(markdown: string) {
	const manager = createMarkdownManager();
	const json = manager.parse(markdown);
	const table = json.content?.find((node) => node.type === "table");
	const rows = table?.content ?? [];
	const columns = rows[0]?.content?.length ?? 0;
	return {
		rowCount: rows.length,
		columnCount: columns,
	};
}

describe("Table markdown integration", () => {
	const TABLE = ["| A   | B   |", "| --- | --- |", "| 1   | 2   |"].join("\n");

	function saveTwice(markdown: string) {
		const first = createEditor(markdown);
		const once = first.editor.getMarkdown();
		first.destroy();
		const second = createEditor(once);
		const twice = second.editor.getMarkdown();
		second.destroy();
		return { once, twice };
	}

	it("keeps adjacent top-level tables stable across saves", () => {
		for (const gap of ["\n\n", "\n\n\n", "\n\n\n\n", "\n\n\n\n\n\n"]) {
			const { once, twice } = saveTwice(`intro${gap}${TABLE}${gap}${TABLE}${gap}outro`);
			expect(twice).toBe(once);
		}
		expect(saveTwice(`intro\n\n${TABLE}\n\n${TABLE}\n\noutro`).once).toBe(
			`intro\n\n${TABLE}\n\n${TABLE}\n\noutro`,
		);
	});

	it("keeps adjacent tables inside a list item separate", () => {
		const nested = TABLE.replace(/\n/g, "\n  ");
		const { once } = saveTwice(`- item\n\n  ${nested}\n\n  ${nested}`);
		const harness = createEditor(once);
		try {
			let tableCount = 0;
			harness.editor.state.doc.descendants((node) => {
				if (node.type.name === "table") tableCount += 1;
			});
			expect(tableCount).toBe(2);
		} finally {
			harness.destroy();
		}
	});

	it("moves to the next cell on Tab ahead of the editor's Tab fallback", () => {
		const harness = createEditor(TABLE);
		try {
			harness.editor.commands.setTextSelection(findFirstTableCellPos(harness.editor) + 2);
			const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, key: "Tab" });
			harness.editor.view.dom.dispatchEvent(event);

			expect(event.defaultPrevented).toBe(true);
			expect(harness.editor.state.selection.$from.parent.textContent).toBe("B");
		} finally {
			harness.destroy();
		}
	});

	it("round-trips markdown after inserting a row", () => {
		const input = [
			"| Name | Role |",
			"| --- | --- |",
			"| Ada | Engineer |",
			"| Lin | Designer |",
		].join("\n");
		const harness = createEditor(input);

		try {
			const cellPos = findFirstTableCellPos(harness.editor);
			expect(cellPos).toBeGreaterThan(-1);

			harness.editor.commands.setTextSelection(cellPos + 2);
			harness.editor.commands.addRowAfter();

			expect(tableShape(harness.editor.getMarkdown())).toEqual({
				rowCount: 4,
				columnCount: 2,
			});
		} finally {
			harness.destroy();
		}
	});

	it("round-trips markdown after inserting a column", () => {
		const input = [
			"| Name | Role |",
			"| --- | --- |",
			"| Ada | Engineer |",
			"| Lin | Designer |",
		].join("\n");
		const harness = createEditor(input);

		try {
			const cellPos = findFirstTableCellPos(harness.editor);
			expect(cellPos).toBeGreaterThan(-1);

			harness.editor.commands.setTextSelection(cellPos + 2);
			harness.editor.commands.addColumnAfter();

			expect(tableShape(harness.editor.getMarkdown())).toEqual({
				rowCount: 3,
				columnCount: 3,
			});
		} finally {
			harness.destroy();
		}
	});
});
