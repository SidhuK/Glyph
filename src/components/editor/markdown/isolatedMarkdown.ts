import type { AnyExtension } from "@tiptap/core";
import { MarkdownManager } from "@tiptap/markdown";
import { Marked, type marked } from "marked";

function isMarkedApi(value: unknown): value is typeof marked {
	return value instanceof Marked;
}

export function createIsolatedMarked(): typeof marked {
	const instance: unknown = new Marked();
	if (!isMarkedApi(instance)) throw new Error("marked returned an unexpected instance");
	return instance;
}

export function createMarkdownManager(extensions: AnyExtension[]): MarkdownManager {
	return new MarkdownManager({
		extensions,
		marked: createIsolatedMarked(),
		markedOptions: { gfm: true, breaks: false },
	});
}
