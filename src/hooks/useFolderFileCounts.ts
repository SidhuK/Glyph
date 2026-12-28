import { useArchivedPaths } from "./useNoteArchive";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { ancestorDirs } from "../lib/archivedPaths";
import type { DirChildSummary } from "../lib/tauri";
import { invoke } from "../lib/tauri";
import { parentDir } from "../utils/path";

const EMPTY_FOLDER_FILE_COUNTS: Record<string, number> = {};

type FolderFileCountsArgs = {
	spacePath: string | null;
	includeNonMarkdown: boolean | null;
	parentDirs: string[];
	treeRevision: string;
};

function countsFromSummaries(
	summaries: DirChildSummary[],
	includeNonMarkdown: boolean,
): Record<string, number> {
	const next: Record<string, number> = {};
	for (const summary of summaries) {
		next[summary.dir_rel_path] = includeNonMarkdown
			? summary.total_files_recursive
			: summary.total_documents_recursive;
	}
	return next;
}

export function useFolderFileCounts({
	spacePath,
	includeNonMarkdown,
	parentDirs,
	treeRevision,
}: FolderFileCountsArgs): Record<string, number> {
	const archivedPaths = useArchivedPaths();
	const dirs = useMemo(
		() =>
			Array.from(
				new Set([...parentDirs, ...(archivedPaths.data?.folders ?? []).map(parentDir)]),
			).sort(),
		[archivedPaths.data, parentDirs],
	);
	const enabled =
		Boolean(spacePath) && includeNonMarkdown !== null && dirs.length > 0 && Boolean(treeRevision);

	const countsQuery = useQuery({
		queryKey: ["folder-file-counts", spacePath, includeNonMarkdown, dirs, treeRevision],
		enabled,
		placeholderData: (previousData, previousQuery) =>
			previousQuery?.queryKey[1] === spacePath && previousQuery.queryKey[2] === includeNonMarkdown
				? previousData
				: undefined,
		queryFn: async () => {
			const summaries = await invoke("space_dir_children_summary", {
				dirs,
			});
			return countsFromSummaries(summaries, includeNonMarkdown === true);
		},
	});

	const activeCounts = useMemo(() => {
		const counts = countsQuery.data;
		if (!counts || !archivedPaths.data) return counts ?? EMPTY_FOLDER_FILE_COUNTS;
		const { notes, folders, inFolder } = archivedPaths.data;
		if (notes.size === 0 && folders.length === 0) return counts;
		const archivedCounts = new Map<string, number>();
		const addArchived = (path: string, count: number) => {
			for (const dir of ancestorDirs(path)) {
				archivedCounts.set(dir, (archivedCounts.get(dir) ?? 0) + count);
			}
		};
		for (const path of notes) if (!inFolder(path)) addArchived(path, 1);
		for (const folder of folders) addArchived(folder, counts[folder] ?? 0);
		return Object.fromEntries(
			Object.entries(counts).map(([dir, count]) => [
				dir,
				Math.max(0, count - (archivedCounts.get(dir) ?? 0)),
			]),
		);
	}, [countsQuery.data, archivedPaths.data]);
	return enabled ? activeCounts : EMPTY_FOLDER_FILE_COUNTS;
}
