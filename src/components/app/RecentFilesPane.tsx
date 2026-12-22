import { useArchivedPaths } from "../../hooks/useNoteArchive";
import { HistoryIcon, PinIcon } from "@hugeicons/core-free-icons";
import { memo } from "react";
import { useTranslation } from "react-i18next";
import { useRecentFiles } from "../../hooks/useRecentFiles";
import { displayFolderFromPath, displayNameFromPath, isMarkdownPath } from "../../utils/path";
import { getFileTypeInfo } from "../filetree/fileTypeUtils";
import { SidebarEmptyState } from "./SidebarEmptyState";

interface RecentFilesPaneProps {
	spacePath: string | null;
	activeFilePath: string | null;
	onOpenFile: (path: string) => void;
}

interface SidebarFileListProps {
	paths: readonly string[];
	activeFilePath: string | null;
	onOpenFile: (path: string) => void;
}

const RECENT_FILE_LIMIT = 10;

function SidebarFileList({ paths, activeFilePath, onOpenFile }: SidebarFileListProps) {
	return (
		<div className="fileTreeScroll">
			<ul className="fileTreeList">
				{paths.map((path) => {
					const isNote = isMarkdownPath(path);
					const { Icon, color } = getFileTypeInfo(path, isNote);
					const folder = displayFolderFromPath(path);
					return (
						<li
							key={path}
							className={path === activeFilePath ? "fileTreeItem active" : "fileTreeItem"}
						>
							<div className="fileTreeRowShell">
								<button
									type="button"
									className={folder ? "fileTreeRow fileTreePreviewRow" : "fileTreeRow"}
									onClick={() => onOpenFile(path)}
									title={path}
								>
									<Icon
										size="var(--icon-lg)"
										className="fileTreeIcon"
										style={isNote ? undefined : { color }}
										aria-hidden="true"
									/>
									<span className="fileTreeFileText">
										<span className="fileTreeName">{displayNameFromPath(path)}</span>
										{folder ? <span className="fileTreeFilePreview">{folder}</span> : null}
									</span>
								</button>
							</div>
						</li>
					);
				})}
			</ul>
		</div>
	);
}

export const PinnedFilesPane = memo(function PinnedFilesPane({
	pinnedFiles,
	activeFilePath,
	onOpenFile,
}: {
	pinnedFiles: readonly string[];
	activeFilePath: string | null;
	onOpenFile: (path: string) => void;
}) {
	const { t } = useTranslation("shell");

	const archivedPaths = useArchivedPaths();
	const visiblePaths = pinnedFiles.filter((path) => !archivedPaths.data?.has(path));

	if (visiblePaths.length === 0) {
		return (
			<SidebarEmptyState
				icon={PinIcon}
				title={t("sidebar.noPinnedFiles")}
				hint={t("sidebar.pinnedFilesHint", { action: t("fileTree.pinFile") })}
			/>
		);
	}

	return (
		<SidebarFileList paths={visiblePaths} activeFilePath={activeFilePath} onOpenFile={onOpenFile} />
	);
});

export const RecentFilesPane = memo(function RecentFilesPane({
	spacePath,
	activeFilePath,
	onOpenFile,
}: RecentFilesPaneProps) {
	const { t } = useTranslation("shell");
	const { recentFiles } = useRecentFiles(spacePath, RECENT_FILE_LIMIT);

	if (!spacePath || recentFiles.length === 0) {
		return <SidebarEmptyState icon={HistoryIcon} title={t("sidebar.noRecentFiles")} />;
	}

	return (
		<SidebarFileList
			paths={recentFiles.map((file) => file.path)}
			activeFilePath={activeFilePath}
			onOpenFile={onOpenFile}
		/>
	);
});
