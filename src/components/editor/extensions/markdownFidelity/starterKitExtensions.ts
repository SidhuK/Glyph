import { flattenExtensions, Mark, Node } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";

const starterKitExtensions = flattenExtensions([StarterKit]);

function starterKitExtension(name: string) {
	const extension = starterKitExtensions.find((candidate) => candidate.name === name);
	if (!extension) throw new Error(`StarterKit no longer provides ${name}`);
	return extension;
}

export function starterKitNode(name: string): Node {
	const extension = starterKitExtension(name);
	if (!(extension instanceof Node)) throw new Error(`StarterKit ${name} is not a node`);
	return extension;
}

export function starterKitMark(name: string): Mark {
	const extension = starterKitExtension(name);
	if (!(extension instanceof Mark)) throw new Error(`StarterKit ${name} is not a mark`);
	return extension;
}
