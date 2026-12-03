import type { MarkdownTokenizer } from "@tiptap/core";
import { renderListItemMarkdown } from "./listItemMarkdown";
import { parseMarkdownList } from "./listMarkdown";
import { DEFAULT_BULLET, DEFAULT_DELIMITER, listItemMarker, listStyleAttribute } from "./listStyle";
import { starterKitNode } from "./starterKitExtensions";

const LIST_SPLIT_OPTIONS = { keepMarks: true, keepAttributes: false } as const;

export const MARKED_NATIVE_LIST_TOKENIZER = {
	name: "markedNativeList",
	level: "block",
	start: () => -1,
	tokenize: () => undefined,
} satisfies MarkdownTokenizer;

export const FidelityBulletList = starterKitNode("bulletList")
	.extend({
		addAttributes() {
			return { ...this.parent?.(), bullet: listStyleAttribute(DEFAULT_BULLET) };
		},
		parseMarkdown: parseMarkdownList,
	})
	.configure(LIST_SPLIT_OPTIONS);

export const FidelityOrderedList = starterKitNode("orderedList")
	.extend({
		addAttributes() {
			return { ...this.parent?.(), delimiter: listStyleAttribute(DEFAULT_DELIMITER) };
		},
		parseMarkdown: parseMarkdownList,
		markdownTokenizer: MARKED_NATIVE_LIST_TOKENIZER,
	})
	.configure(LIST_SPLIT_OPTIONS);

export const FidelityListItem = starterKitNode("listItem").extend({
	renderMarkdown: (node, h, ctx) => renderListItemMarkdown(node, h, listItemMarker(ctx)),
});
