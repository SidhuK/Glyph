import { useDateDisplayFormat } from "../../contexts";
import { formatDisplayDate } from "../../lib/dateDisplayFormat";
import { displayNameFromPath } from "../../utils/path";
import { NotePreviewContent } from "./NotePreviewContent";
import type { NotePreviewData } from "./notePreviewShared";

function folderLabel(relPath: string): string {
	return relPath.split("/").slice(0, -1).join(" / ");
}

export function LinkedNotePreviewCard({ data }: { data: NotePreviewData }) {
	const dateDisplayFormat = useDateDisplayFormat();
	if (data.status === "error") {
		return (
			<div className="linkedNotePreviewBody">
				<NotePreviewContent {...data} />
			</div>
		);
	}

	return (
		<>
			<header className="linkedNotePreviewHeader">
				<div className="linkedNotePreviewMeta">
					<span className="linkedNotePreviewFolder">{folderLabel(data.relPath)}</span>
					{data.mtimeMs > 0 ? (
						<time dateTime={new Date(data.mtimeMs).toISOString()}>
							{formatDisplayDate(data.mtimeMs, dateDisplayFormat)}
						</time>
					) : null}
				</div>
				<div className="linkedNotePreviewTitle">{displayNameFromPath(data.relPath)}</div>
			</header>
			<div className="linkedNotePreviewBody">
				<NotePreviewContent {...data} />
			</div>
		</>
	);
}
