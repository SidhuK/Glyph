import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useSpace } from "../../../contexts";
import { ARCHIVED_PATHS_QUERY_ROOT } from "../../../hooks/useNoteArchive";
import { invoke } from "../../../lib/tauri";
import { parentDir } from "../../../utils/path";

const ARCHIVED_FOLDER_ENTRY_LIMIT = 50_000;

export function useArchivedFolderCounts(folders: readonly string[]) {
	const { spacePath } = useSpace();
	return useQuery({
		queryKey: [...ARCHIVED_PATHS_QUERY_ROOT, spacePath, "counts", folders],
		queryFn: async () => {
			const summaries = await invoke("space_dir_children_summary", {
				dirs: [...new Set(folders.map(parentDir))],
			});
			return new Map(
				summaries.map((summary) => [summary.dir_rel_path, summary.total_files_recursive]),
			);
		},
		enabled: Boolean(spacePath) && folders.length > 0,
		placeholderData: keepPreviousData,
	});
}

export function useArchivedFolderFiles(folder: string) {
	const { spacePath } = useSpace();
	return useQuery({
		queryKey: [...ARCHIVED_PATHS_QUERY_ROOT, spacePath, "files", folder],
		queryFn: async () => {
			const entries = await invoke("space_list_dir", {
				dir: folder,
				recursive: true,
				limit: ARCHIVED_FOLDER_ENTRY_LIMIT,
			});
			return {
				files: entries.filter((entry) => entry.kind === "file"),
				truncated: entries.length >= ARCHIVED_FOLDER_ENTRY_LIMIT,
			};
		},
		enabled: Boolean(spacePath),
	});
}
