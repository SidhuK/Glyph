import { useState } from "react";
import { useFolderArchive } from "../../hooks/useFolderArchive";
import { useArchivedPaths } from "../../hooks/useNoteArchive";
import { ActivityTimelinePane } from "./ActivityTimelinePane";
import { ArchivedFolderCards } from "./archive/ArchivedFolderCards";
import { ArchivedFolderView } from "./archive/ArchivedFolderView";

interface ArchivePaneProps {
	onOpenFile: (relPath: string) => Promise<void>;
}

export function ArchivePane({ onOpenFile }: ArchivePaneProps) {
	const { enabled } = useFolderArchive();
	const folders = useArchivedPaths().data?.folders ?? [];
	const [openFolder, setOpenFolder] = useState<string | null>(null);

	if (enabled && openFolder && folders.includes(openFolder)) {
		return (
			<ArchivedFolderView
				folder={openFolder}
				onBack={() => setOpenFolder(null)}
				onOpenFile={onOpenFile}
			/>
		);
	}
	return (
		<ActivityTimelinePane
			kind="archive"
			archivedFolders={
				folders.length > 0 ? (
					<ArchivedFolderCards folders={folders} onOpenFolder={setOpenFolder} />
				) : null
			}
			onOpenFile={onOpenFile}
		/>
	);
}
