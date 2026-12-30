import { describe, expect, it } from "vite-plus/test";
import {
	findWikiLinkSpans,
	parseWikiLink,
	splitWikiLinkQuery,
	wikiLinkAttrsToMarkdown,
	wikiLinkDisplayName,
} from "./wikiLinkCodec";

describe("wikiLinkCodec", () => {
	it("parses heading and block anchors", () => {
		expect(parseWikiLink("[[Note#Section]]")).toMatchObject({
			target: "Note",
			anchorKind: "heading",
			anchor: "Section",
		});
		expect(parseWikiLink("[[Note#^abc123]]")).toMatchObject({
			target: "Note",
			anchorKind: "block",
			anchor: "abc123",
		});
		expect(parseWikiLink("[[link#heading-3]]")).toMatchObject({
			target: "link",
			anchorKind: "heading",
			anchor: "heading-3",
		});
	});

	it("splits an in-progress wikilink query at the heading hash", () => {
		expect(splitWikiLinkQuery("Daily Note")).toEqual({
			kind: "file",
			target: "Daily Note",
		});
		expect(splitWikiLinkQuery("Daily Note#")).toEqual({
			kind: "heading",
			target: "Daily Note",
			headingQuery: "",
		});
		expect(splitWikiLinkQuery("link#heading-3")).toEqual({
			kind: "heading",
			target: "link",
			headingQuery: "heading-3",
		});
	});

	it("includes heading anchors in the display name", () => {
		expect(
			wikiLinkDisplayName({
				target: "link.md",
				alias: null,
				anchorKind: "heading",
				anchor: "heading-3",
			}),
		).toBe("link#heading-3");
	});

	it("rejects malformed wikilinks", () => {
		expect(parseWikiLink("[[No end")).toBeNull();
		expect(parseWikiLink("[[]]")).toBeNull();
		expect(parseWikiLink("[[#Heading]]")).toBeNull();
	});

	it("falls back to raw when attrs are incomplete", () => {
		expect(
			wikiLinkAttrsToMarkdown({
				raw: "[[Broken#]]",
				target: "Broken",
				anchorKind: "heading",
				anchor: null,
			}),
		).toBe("[[Broken#]]");
	});

	it("finds all wikilink spans in text", () => {
		const spans = findWikiLinkSpans("A [[One]] and [[Two|2]]");
		expect(spans).toHaveLength(2);
		expect(spans[0]?.raw).toBe("[[One]]");
		expect(spans[1]?.raw).toBe("[[Two|2]]");
	});
});
