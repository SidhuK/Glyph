import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Folder01Icon } from "@hugeicons/core-free-icons";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useDateDisplayFormat } from "../../contexts";
import { formatCompactRelativeTime } from "../../lib/compactRelativeTime";
import { formatDisplayDate } from "../../lib/dateDisplayFormat";
import { normalizeInlineMarkdown } from "../../lib/markdownUtils";
import type { FolioListVisibility } from "../../lib/settings/folioVisibility";
import { basename, parentDir } from "../../utils/path";
import { AppearanceIcon } from "../AppearanceIcon";
import { NoteThumbnail } from "../NoteThumbnail";
import { HairlineTagList } from "../database/HairlineTagList";
import { formatDatabaseTagLabel } from "../database/databaseTagLabel";
import type { FolioItem } from "./useFolioNotes";

const FOLIO_VISIBLE_TAG_LIMIT = 2;
const MARKDOWN_EMBED_PATTERN = /!\[\[[^\]]*\]\]|!\[[^\]]*\]\((?:[^()\\]|\\.)*\)/g;

function previewText(preview: string, emptyLabel: string): string {
	const previewLines: string[] = [];
	for (const rawLine of preview.replace(/\r\n?/g, "\n").split("\n")) {
		const line = rawLine.replace(MARKDOWN_EMBED_PATTERN, "").trim();
		if (!line) continue;
		const withoutMarkdownPrefix = line
			.replace(/^#{1,6}\s+/, "")
			.replace(/^>\s?/, "")
			.replace(/^(?:[-*+]|\d+\.)(?:\s+|$)/, "")
			.replace(/^\[(?: |x|X)\](?:\s+|$)/, "");
		const normalized = normalizeInlineMarkdown(withoutMarkdownPrefix);
		if (normalized) previewLines.push(normalized);
	}
	return previewLines.join(" ") || emptyLabel;
}

function FolioNotePreview({ preview }: { preview: string }) {
	const { t } = useTranslation("shell");
	const text = useMemo(() => previewText(preview, t("folio.noPreview")), [preview, t]);
	return <span className="folioNotePreview">{text}</span>;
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
	shown: FolioListVisibility;
	showsMeta: boolean;
	showFolder: boolean;
	folderIcon: string | null;
	nowMs: number;
}

export function FolioNoteDetails({
	note,
	shown,
	showsMeta,
	showFolder,
	folderIcon,
	nowMs,
}: FolioNoteDetailsProps) {
	const folder = parentDir(note.note_path);
	return (
		<>
			{showsMeta || shown.preview ? (
				<div className="folioNoteBody">
					{showsMeta ? (
						<span className="folioNoteMeta">
							{shown.date ? <FolioNoteDate updated={note.updated} nowMs={nowMs} /> : null}
							{shown.tags && note.tags.length > 0 ? (
								<HairlineTagList
									tags={note.tags}
									limit={FOLIO_VISIBLE_TAG_LIMIT}
									titleForTag={formatDatabaseTagLabel}
								/>
							) : null}
							{shown.folder && showFolder && folder ? (
								<span
									className="folioNoteFolder"
									data-leading={!shown.date && !shown.tags ? "true" : undefined}
								>
									{folderIcon ? (
										<AppearanceIcon iconName={folderIcon} size="var(--icon-xs)" />
									) : (
										<HugeiconsIcon icon={Folder01Icon} size="var(--icon-xs)" aria-hidden="true" />
									)}
									<span className="folioNoteFolderName">{basename(folder)}</span>
								</span>
							) : null}
						</span>
					) : null}
					{shown.preview ? <FolioNotePreview preview={note.preview} /> : null}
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
