// @vitest-environment jsdom

import { Editor } from "@tiptap/core";
import { describe, expect, it } from "vite-plus/test";
import { createEditorExtensions } from "./index";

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

	it("keeps empty cells when saving", () => {
		const table = TABLE.replace("| 2   |", "|     |");
		expect(saveTwice(table)).toEqual({ once: table, twice: table });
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
});
