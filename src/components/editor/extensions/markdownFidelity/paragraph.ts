import { prepareInlineContent } from "./inlineContent";
import { escapeParagraphLineStarts, paragraphPosition } from "./lineStartEscapes";
import { starterKitNode } from "./starterKitExtensions";

export const FidelityParagraph = starterKitNode("paragraph").extend({
	renderMarkdown(node, h, ctx) {
		const content = node.content ?? [];
		const markdown =
			content.length > 0
				? h.renderChildren(prepareInlineContent(content))
				: (this.parent?.(node, h, ctx) ?? "");
		return escapeParagraphLineStarts(markdown, paragraphPosition(ctx));
	},
});
