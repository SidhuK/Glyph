import type { AnyExtension } from "@tiptap/core";
import type { StarterKitOptions } from "@tiptap/starter-kit";
import { FidelityHardBreak, FidelityHeading, FidelityHorizontalRule } from "./blockMarkup";
import { FidelityBlockquote, FidelityDocument } from "./blockSeparators";
import { InlineHtmlTag, KeyboardInput, Subscript, Superscript } from "./inlineHtml";
import { FidelityBold, FidelityItalic } from "./inlineMarks";
import { FidelityBulletList, FidelityListItem, FidelityOrderedList } from "./lists";
import { FidelityParagraph } from "./paragraph";

export const markdownFidelityStarterKitOptions: Partial<StarterKitOptions> = {
	document: false,
	paragraph: false,
	heading: false,
	blockquote: false,
	horizontalRule: false,
	hardBreak: false,
	bulletList: false,
	orderedList: false,
	listItem: false,
	bold: false,
	italic: false,
};

export const markdownFidelityExtensions: AnyExtension[] = [
	FidelityBold,
	FidelityItalic,
	FidelityDocument,
	FidelityParagraph,
	FidelityHeading,
	FidelityBlockquote,
	FidelityHorizontalRule,
	FidelityHardBreak,
	FidelityBulletList,
	FidelityOrderedList,
	FidelityListItem,
	KeyboardInput,
	Subscript,
	Superscript,
	InlineHtmlTag,
];
