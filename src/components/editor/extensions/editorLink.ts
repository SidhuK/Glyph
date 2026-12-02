import Link from "@tiptap/extension-link";
import { readAutolinkStyle } from "./markdownFidelity/autolink";

export const EditorLink = Link.extend({
	inclusive: false,
	addAttributes() {
		return {
			...this.parent?.(),
			angle: { default: false, rendered: false, parseHTML: () => false },
		};
	},
	parseMarkdown: (token, h) =>
		h.applyMark("link", h.parseInline(token.tokens ?? []), {
			href: token.href,
			title: token.title || null,
			angle: token.raw?.startsWith("<") === true,
		}),
	renderMarkdown(node, h, ctx) {
		const style = readAutolinkStyle(node.attrs);
		if (style === "bare") return h.renderChildren(node);
		if (style === "angle") return `<${h.renderChildren(node)}>`;
		return this.parent?.(node, h, ctx) ?? h.renderChildren(node);
	},
	addKeyboardShortcuts() {
		return {
			"Mod-k": () => true,
		};
	},
}).configure({
	openOnClick: false,
	autolink: true,
	defaultProtocol: "https",
});
