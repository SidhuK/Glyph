import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Folder01Icon } from "@hugeicons/core-free-icons";
import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { useFileTreeContext } from "../../../contexts";
import { useFolderArchive } from "../../../hooks/useFolderArchive";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { showNativeContextMenu } from "../../../lib/nativeContextMenu";
import { invoke } from "../../../lib/tauri";
import { toast } from "../../../lib/toast";
import { basename } from "../../../utils/path";
import { AppearanceIcon } from "../../AppearanceIcon";
import { useArchivedFolderCounts } from "./useArchivedFolderFiles";

interface ArchivedFolderCardsProps {
	folders: readonly string[];
	onOpenFolder: (folder: string) => void;
}

export function ArchivedFolderCards({ folders, onOpenFolder }: ArchivedFolderCardsProps) {
	const { t } = useTranslation("shell");
	const { itemAppearance } = useFileTreeContext();
	const folderArchive = useFolderArchive();
	const counts = useArchivedFolderCounts(folders);

	const showError = (error: unknown) =>
		toast.error(t("noteCollections.folderActionFailed"), {
			description: extractErrorMessage(error),
		});
	const handleContextMenu = (event: MouseEvent, folder: string) => {
		void showNativeContextMenu(event, [
			{ label: t("fileTree.open"), action: () => onOpenFolder(folder) },
			{
				label: t("fileTree.showInFinder"),
				action: () => void invoke("space_reveal_path", { path: folder }).catch(showError),
			},
			{ type: "separator" },
			{
				label: t("noteCollections.unarchiveFolder"),
				enabled: !folderArchive.isPending,
				action: () => folderArchive.setArchived(folder, false),
			},
		]).catch(showError);
	};

	return (
		<section className="archiveFolders">
			<h2 className="archiveSectionTitle">{t("noteCollections.foldersSection")}</h2>
			<div className="allDocsGrid">
				{folders.map((folder) => {
					const icon = itemAppearance[folder]?.icon;
					const count = counts.data?.get(folder);
					return (
						<button
							key={folder}
							type="button"
							className="allDocsCard archiveFolderCard"
							title={folder}
							onClick={() => onOpenFolder(folder)}
							onContextMenu={(event) => handleContextMenu(event, folder)}
						>
							<span className="allDocsCardSurface">
								{icon ? (
									<AppearanceIcon
										iconName={icon}
										size="var(--icon-lg)"
										className="archiveFolderIcon"
									/>
								) : (
									<HugeiconsIcon
										icon={Folder01Icon}
										size="var(--icon-lg)"
										className="archiveFolderIcon"
									/>
								)}
								<span className="allDocsCardTitle">{basename(folder)}</span>
								<span className="archiveFolderCount">
									{count === undefined ? null : t("noteCollections.fileCount", { count })}
								</span>
							</span>
						</button>
					);
				})}
			</div>
		</section>
	);
}
