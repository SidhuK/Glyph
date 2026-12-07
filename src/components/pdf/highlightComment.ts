export interface HighlightEditor {
	id: string;
	editorType: "highlight";
	comment: unknown;
}

export function isHighlightEditor(value: unknown): value is HighlightEditor {
	return (
		typeof value === "object" &&
		value !== null &&
		"editorType" in value &&
		value.editorType === "highlight" &&
		"id" in value &&
		typeof value.id === "string" &&
		"comment" in value
	);
}

export function commentText(editor: HighlightEditor): string {
	const { comment } = editor;
	if (typeof comment !== "object" || comment === null) return "";
	if ("deleted" in comment && comment.deleted === true) return "";
	return "text" in comment && typeof comment.text === "string" ? comment.text : "";
}
