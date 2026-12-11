import { useArchivedPathsForSpace } from "./useNoteArchive";
import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";
import { queryClient } from "../lib/queryClient";
import {
	type RecentFile,
	addRecentFile as addRecentFileToStore,
	getRecentFiles as getRecentFilesFromStore,
} from "../lib/settings";

interface UseRecentFilesReturn {
	recentFiles: RecentFile[];
	refreshRecentFiles: () => Promise<void>;
}

export function addRecentFile(path: string, spacePath: string): Promise<void> {
	return queryClient
		.getMutationCache()
		.build(queryClient, {
			networkMode: "always",
			mutationFn: (file: { path: string; spacePath: string }) =>
				addRecentFileToStore(file.path, file.spacePath),
			onSuccess: () => queryClient.invalidateQueries({ queryKey: ["settings", "recent-files"] }),
		})
		.execute({ path, spacePath });
}

export function useRecentFiles(currentSpacePath: string | null, limit = 7): UseRecentFilesReturn {
	const archivedPaths = useArchivedPathsForSpace(currentSpacePath);
	const queryKey = ["settings", "recent-files", currentSpacePath ?? "__all__", limit] as const;
	const recentFilesQuery = useQuery({
		queryKey,
		queryFn: async () => {
			const all = await getRecentFilesFromStore();
			return currentSpacePath
				? all.filter((f) => f.spacePath === currentSpacePath)
				: all.slice(0, limit);
		},
	});
	const refreshRecentFiles = useCallback(async () => {
		await recentFilesQuery.refetch();
	}, [recentFilesQuery]);

	return {
		recentFiles: (recentFilesQuery.data ?? [])
			.filter((file) => !currentSpacePath || !archivedPaths.data?.has(file.path))
			.slice(0, limit),
		refreshRecentFiles,
	};
}
