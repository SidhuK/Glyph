import type { FolioListVisibility } from "../../lib/settings/folioVisibility";
import { parentDir } from "../../utils/path";
import type { FolioItem } from "./useFolioNotes";

const FULL_ROW_ESTIMATE = 84;
const TWO_LINE_ROW_ESTIMATE = 62;
const LINE_ROW_ESTIMATE = 42;

export function folioRowShape(note: FolioItem, shown: FolioListVisibility, showFolder: boolean) {
	if (!note.is_markdown) return { kind: "line", showsMeta: false, estimate: LINE_ROW_ESTIMATE };
	const showsMeta =
		shown.date ||
		(shown.tags && note.tags.length > 0) ||
		(shown.folder && showFolder && parentDir(note.note_path) !== "");
	if (shown.preview) {
		return {
			kind: "text",
			showsMeta,
			estimate: showsMeta ? FULL_ROW_ESTIMATE : TWO_LINE_ROW_ESTIMATE,
		};
	}
	return showsMeta
		? { kind: "meta", showsMeta, estimate: TWO_LINE_ROW_ESTIMATE }
		: { kind: "line", showsMeta, estimate: LINE_ROW_ESTIMATE };
}
