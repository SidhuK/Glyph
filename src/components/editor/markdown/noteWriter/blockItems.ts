import { Fragment, type Node as ProseMirrorNode } from "@tiptap/pm/model";

export interface BlockItem {
	node: ProseMirrorNode;
	key: string;
	blanksBefore: number;
}

interface BlockItems {
	items: BlockItem[];
	trailingBlanks: number;
}

const keyCache = new WeakMap<ProseMirrorNode, string>();

function comparableAttrs(node: ProseMirrorNode): Record<string, unknown> {
	const originSrc: unknown = node.attrs.originSrc;
	if (node.type.name !== "image" || typeof originSrc !== "string" || !originSrc) return node.attrs;
	return { ...node.attrs, src: originSrc };
}

function comparableNode(node: ProseMirrorNode): ProseMirrorNode {
	if (node.isText) return node;
	const children = node.children.map(comparableNode);
	return node.type.create(comparableAttrs(node), Fragment.fromArray(children), node.marks);
}

function blockKey(node: ProseMirrorNode): string {
	const cached = keyCache.get(node);
	if (cached !== undefined) return cached;
	const key = JSON.stringify(comparableNode(node).toJSON());
	keyCache.set(node, key);
	return key;
}

function isBlankParagraph(node: ProseMirrorNode): boolean {
	return node.type.name === "paragraph" && node.childCount === 0;
}

export function blockItems(nodes: readonly ProseMirrorNode[]): BlockItems {
	const items: BlockItem[] = [];
	let blanks = 0;
	for (const node of nodes) {
		if (isBlankParagraph(node)) {
			blanks += 1;
			continue;
		}
		items.push({ node, key: blockKey(node), blanksBefore: blanks });
		blanks = 0;
	}
	return { items, trailingBlanks: blanks };
}
