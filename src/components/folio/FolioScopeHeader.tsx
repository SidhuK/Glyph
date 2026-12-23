import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { ArrowDown01Icon, Edit04Icon } from "@hugeicons/core-free-icons";
import type { TFunction } from "i18next";
import { type RefObject, memo } from "react";
import { useTranslation } from "react-i18next";
import { useSpace, useUILayoutContext } from "../../contexts";
import type { FileTreeSortMode } from "../../lib/settings";
import { FileTreeSortMenu } from "../filetree/FileTreeSortMenu";
import { FolioFilterField } from "./FolioFilterField";
import { keepKeysOutOfFolioList } from "./folioListKeys";
import { folioScopeName } from "./folioScopeName";
import type { FolioListScope } from "./folioScopes";

interface FolioScopeHeaderProps {
	scope: FolioListScope;
	count: number | null;
	showsFilter: boolean;
	searchInputRef: RefObject<HTMLInputElement | null>;
	searchQuery: string;
	sortMode: FileTreeSortMode;
	onSearchQueryChange: (query: string) => void;
	onHideFilter?: () => void;
	onSortModeChange: (sortMode: FileTreeSortMode) => void;
	onNewNote: (dirPath: string) => void;
}

function sortFieldLabel(sortMode: FileTreeSortMode, t: TFunction<"shell">): string {
	if (sortMode.startsWith("name-")) return t("folio.sortBy.name");
	if (sortMode.startsWith("created-")) return t("folio.sortBy.created");
	return t("folio.sortBy.modified");
}

function scopeTitle(scope: FolioListScope, inboxFolder: string, t: TFunction<"shell">): string {
	if (scope.kind === "archive") return t("sidebar.archive");
	if (scope.kind === "folder" && scope.folderPrefix && scope.folderPrefix === inboxFolder) {
		return t("sidebar.inbox");
	}
	return folioScopeName(scope) ?? t("sidebar.allNotes");
}

export const FolioScopeHeader = memo(function FolioScopeHeader({
	scope,
	count,
	showsFilter,
	searchInputRef,
	searchQuery,
	sortMode,
	onSearchQueryChange,
	onHideFilter,
	onSortModeChange,
	onNewNote,
}: FolioScopeHeaderProps) {
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const { defaultNewNoteFolder, settingsSpacePath } = useUILayoutContext();
	const inboxFolder = settingsSpacePath === spacePath ? (defaultNewNoteFolder ?? "") : "";
	const newNoteFolder = scope.kind === "folder" ? scope.folderPrefix : inboxFolder;
	const newNoteTitle = newNoteFolder
		? t("sidebar.newNoteInFolder", { folder: newNoteFolder })
		: t("sidebar.newNoteInRoot");

	return (
		<header className="folioNotesHeader">
			<div className="folioNotesTitleRow">
				<h2 className="folioNotesTitle">
					<span className="folioNotesTitleText">{scopeTitle(scope, inboxFolder, t)}</span>
					{count === null ? null : (
						<span className="folioNotesCount">{count.toLocaleString()}</span>
					)}
				</h2>
				<FileTreeSortMenu
					sortMode={sortMode}
					onSortModeChange={onSortModeChange}
					triggerClassName="folioNotesSort"
					triggerContent={
						<>
							<span>{sortFieldLabel(sortMode, t)}</span>
							<HugeiconsIcon icon={ArrowDown01Icon} size="var(--icon-xs)" aria-hidden="true" />
						</>
					}
				/>
				<button
					type="button"
					className="folioNotesNewNote"
					onKeyDown={keepKeysOutOfFolioList}
					onClick={() => onNewNote(newNoteFolder)}
					title={newNoteTitle}
					aria-label={t("sidebar.newNote")}
				>
					<HugeiconsIcon icon={Edit04Icon} size="var(--icon-md)" aria-hidden="true" />
				</button>
			</div>
			{showsFilter ? (
				<FolioFilterField
					inputRef={searchInputRef}
					query={searchQuery}
					onQueryChange={onSearchQueryChange}
					onHide={onHideFilter}
				/>
			) : null}
		</header>
	);
});
