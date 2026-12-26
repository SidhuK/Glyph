import { useTranslation } from "react-i18next";
import { statusColorKey, statusToneStyle } from "../../lib/statusProperties";
import type { EditorTextColor } from "../editor/textColors";
import { StatusIcon } from "../status/StatusIcon";
import { statusDisplayLabel } from "../status/propertyOptionLabels";

interface FolioNoteStatusIconProps {
	status: string | null | undefined;
	colors: Record<string, EditorTextColor>;
}

export function FolioNoteStatusIcon({ status, colors }: FolioNoteStatusIconProps) {
	const { t } = useTranslation("shell");
	const label = statusDisplayLabel(status, t);
	if (!label) return null;
	const isPlainTodo = statusColorKey(status) === "todo" && !colors.todo;
	return (
		<span
			className="folioNoteStatus"
			data-quiet={isPlainTodo ? "true" : undefined}
			role="img"
			aria-label={label}
			title={label}
			style={statusToneStyle(status, colors)}
		>
			<StatusIcon value={status} className="folioNoteStatusIcon" />
		</span>
	);
}
