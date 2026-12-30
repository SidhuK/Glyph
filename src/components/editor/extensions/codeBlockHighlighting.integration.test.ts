import { MarkdownManager } from "@tiptap/markdown";
import { describe, expect, it } from "vite-plus/test";
import { createEditorExtensions } from "./index";

describe("Code block highlighting markdown integration", () => {
	it("keeps plain fenced blocks language-free when no language is specified", () => {
		const manager = new MarkdownManager({
			extensions: createEditorExtensions({
				enableSlashCommand: false,
				enableWikiLinks: false,
			}),
			markedOptions: {
				gfm: true,
				breaks: false,
			},
		});

		const input = ["```", "plain text block", "```"].join("\n");

		const json = manager.parse(input);
		expect(json.content?.[0]?.type).toBe("codeBlock");
		expect(json.content?.[0]?.attrs?.language ?? null).toBeNull();

		const output = manager.serialize(json);
		expect(output).toContain("```\nplain text block\n```");
		expect(output).not.toContain("```plaintext");
	});
});
