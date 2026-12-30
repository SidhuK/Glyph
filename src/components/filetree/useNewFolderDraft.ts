import { useCallback, useEffect, useRef, useState } from "react";
import { useFileTreeContext } from "../../contexts";
import { scheduleScrollFileTreePathIntoView } from "../../lib/fileTreeScroll";
import type { FsEntry } from "../../lib/tauri";
import type { InlineRenameTrigger } from "../InlineRenameInput";

export interface NewFolderDraft {
	parentPath: string;
	siblings: FsEntry[];
	onCommit: (name: string, trigger: InlineRenameTrigger) => Promise<boolean>;
	onCancel: () => void;
}

interface UseNewFolderDraftOptions {
	expandedDirs: Set<string>;
	focusedDirPath: string | null;
	onToggleDir: (dirPath: string) => void;
	onCreateFolder: (parentPath: string, name: string) => Promise<string | null>;
}

export function useNewFolderDraft({
	expandedDirs,
	focusedDirPath,
	onToggleDir,
	onCreateFolder,
}: UseNewFolderDraftOptions) {
	const { rootEntries, childrenByDir, setActiveDirPath } = useFileTreeContext();
	const [parentPath, setParentPath] = useState<string | null>(null);
	const [createdPath, setCreatedPath] = useState<string | null>(null);
	const cancelScrollRef = useRef<(() => void) | null>(null);

	useEffect(() => {
		return () => {
			cancelScrollRef.current?.();
		};
	}, []);

	const startNewFolder = useCallback(
		(dirPath: string) => {
			cancelScrollRef.current?.();
			if (dirPath && dirPath !== focusedDirPath && !expandedDirs.has(dirPath)) {
				onToggleDir(dirPath);
			}
			setCreatedPath(null);
			setParentPath(dirPath);
		},
		[expandedDirs, focusedDirPath, onToggleDir],
	);

	const newFolderDraft: NewFolderDraft | null =
		parentPath === null
			? null
			: {
					parentPath,
					siblings: parentPath ? (childrenByDir[parentPath] ?? []) : rootEntries,
					onCommit: async (name, trigger) => {
						let superseded = false;
						cancelScrollRef.current = () => {
							superseded = true;
						};
						setParentPath(null);
						const created = await onCreateFolder(parentPath, name);
						if (created && trigger === "enter" && !superseded) {
							setActiveDirPath(created);
							setCreatedPath(created);
							cancelScrollRef.current = scheduleScrollFileTreePathIntoView(created, {
								focus: true,
							});
						}
						return true;
					},
					onCancel: () => setParentPath(null),
				};

	return { newFolderDraft, createdPath, startNewFolder };
}
