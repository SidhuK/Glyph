import { describe, expect, it } from "vite-plus/test";
import { joinYamlFrontmatter, notePreviewContent, splitYamlFrontmatter } from "./notePreview";

describe("notePreview", () => {
	it("keeps the leading heading in preview content", () => {
		const text = `---
title: My Note
---
# Heading Title
Body`;
		expect(notePreviewContent(text)).toBe("# Heading Title\nBody");
	});

	it("normalizes CRLF and strips frontmatter from content", () => {
		const text = "---\r\ntitle: Win\r\n---\r\nLine 1\r\nLine 2";
		expect(notePreviewContent(text)).toBe("Line 1\nLine 2");
	});

	it("truncates preview content to first 20 lines", () => {
		const lines = Array.from({ length: 25 }, (_, i) => `line-${i + 1}`).join("\n");
		const previewLines = notePreviewContent(lines).split("\n");
		expect(previewLines).toHaveLength(21);
		expect(previewLines[0]).toBe("line-1");
		expect(previewLines[19]).toBe("line-20");
		expect(previewLines[20]).toBe("…");
	});

	it("splits and joins YAML frontmatter consistently", () => {
		const markdown = `---
title: X
---

Body`;
		const split = splitYamlFrontmatter(markdown);
		expect(split.frontmatter).toContain("title: X");
		expect(split.body).toBe("\nBody");
		expect(joinYamlFrontmatter(split.frontmatter, split.body)).toContain("title: X");
	});
});
