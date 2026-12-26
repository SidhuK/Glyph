import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useDateDisplayFormat } from "../../contexts";
import { formatCompactRelativeTime } from "../../lib/compactRelativeTime";
import { formatDisplayDate } from "../../lib/dateDisplayFormat";
import type { FolioListVisibility } from "../../lib/settings/folioVisibility";
import { basename, parentDir } from "../../utils/path";
import { NoteThumbnail } from "../NoteThumbnail";
import { previewLines } from "../app/allDocsPreviewLines";
import { HairlineTagList } from "../database/HairlineTagList";
import { formatDatabaseTagLabel } from "../database/databaseTagLabel";
import type { FolioItem } from "./useFolioNotes";

const FOLIO_VISIBLE_TAG_LIMIT = 2;
const MARKDOWN_EMBED_PATTERN = /!\[\[[^\]]*\]\]|!\[[^\]]*\]\((?:[^()\\]|\\.)*\)/g;
const EMPTY_LIST_ITEM_PATTERN = /^[ \t]*(?:[-*+]|\d+[.)])(?:[ \t]+\[[ xX]\])?[ \t]*$/gm;

function previewText(preview: string, title: string): string {
	const lines = previewLines(
		preview.replace(MARKDOWN_EMBED_PATTERN, "").replace(EMPTY_LIST_ITEM_PATTERN, ""),
	);
	const [first] = lines;
	const repeatsTitle =
		first?.kind === "heading" && first.text.toLowerCase() === title.toLowerCase();
	return (repeatsTitle ? lines.slice(1) : lines).map(({ text }) => text).join(" ");
}

function FolioNotePreview({ preview, title }: { preview: string; title: string }) {
	const { t } = useTranslation("shell");
	const text = useMemo(() => previewText(preview, title), [preview, title]);
	return <span className="folioNotePreview">{text || t("folio.noPreview")}</span>;
}

function FolioNoteDate({ updated, nowMs }: { updated: string | null; nowMs: number }) {
	const { i18n, t } = useTranslation("shell");
	const dateDisplayFormat = useDateDisplayFormat();
	if (!updated) return <span className="folioNoteDates">{t("folio.noDate")}</span>;
	const absoluteDate = formatDisplayDate(updated, dateDisplayFormat);
	return (
		<span className="folioNoteDates" title={absoluteDate}>
			{formatCompactRelativeTime({
				timestampMs: Date.parse(updated),
				locale:
					i18n?.resolvedLanguage ??
					i18n?.language ??
					Intl.DateTimeFormat().resolvedOptions().locale,
				nowMs,
				justNowLabel: t("folio.justNow"),
				absoluteDate,
			})}
		</span>
	);
}

interface FolioNoteDetailsProps {
	note: FolioItem;
	title: string;
	shown: FolioListVisibility;
	showsMeta: boolean;
	showFolder: boolean;
	nowMs: number;
}

export function FolioNoteDetails({
	note,
	title,
	shown,
	showsMeta,
	showFolder,
	nowMs,
}: FolioNoteDetailsProps) {
	const folder = shown.folder && showFolder ? basename(parentDir(note.note_path)) : "";
	return (
		<>
			{showsMeta || shown.preview ? (
				<div className="folioNoteBody">
					{showsMeta ? (
						<span className="folioNoteMeta">
							{folder || shown.date ? (
								<span className="folioNoteOrigin">
									{folder ? <span className="folioNoteFolder">{folder}</span> : null}
									{shown.date ? <FolioNoteDate updated={note.updated} nowMs={nowMs} /> : null}
								</span>
							) : null}
							{shown.tags && note.tags.length > 0 ? (
								<HairlineTagList
									tags={note.tags}
									limit={FOLIO_VISIBLE_TAG_LIMIT}
									titleForTag={formatDatabaseTagLabel}
								/>
							) : null}
						</span>
					) : null}
					{shown.preview ? <FolioNotePreview preview={note.preview} title={title} /> : null}
				</div>
			) : null}
			{shown.image ? (
				<NoteThumbnail
					notePath={note.note_path}
					preview={note.preview}
					className="folioNoteThumbnail"
				/>
			) : null}
		</>
	);
}
