import { i18n } from "../i18n";
import { toast } from "./toast";

const LISTED_PATH_LIMIT = 3;

export function warnAboutUnreadableNotes(paths: readonly string[]): void {
	if (paths.length === 0) return;
	const listed = paths.slice(0, LISTED_PATH_LIMIT);
	const overflow = paths.length > LISTED_PATH_LIMIT ? ["…"] : [];
	toast.warning(i18n.t("shell:unreadableNotes.title", { count: paths.length }), {
		id: "unreadable-notes",
		description: i18n.t("shell:unreadableNotes.detail", {
			paths: [...listed, ...overflow].join(", "),
		}),
	});
}
