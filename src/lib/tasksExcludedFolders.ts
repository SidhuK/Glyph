import { queryOptions, skipToken } from "@tanstack/react-query";
import { queryClient } from "./queryClient";
import { loadSettings, updateSpaceSetting } from "./settings";
import { SPACE_SETTINGS } from "./settings/definitions";

export function tasksExcludedFoldersQueryOptions(spacePath: string | null) {
	return queryOptions({
		queryKey: ["settings", "tasks-excluded-folders", spacePath] as const,
		queryFn: spacePath
			? async () => (await loadSettings({ spacePath })).tasks.excludedFolders
			: skipToken,
	});
}

export async function updateTasksExcludedFolders(
	spacePath: string,
	update: (current: string[]) => string[],
): Promise<void> {
	const folders = await updateSpaceSetting(SPACE_SETTINGS.tasksExcludedFolders, spacePath, update);
	const { queryKey } = tasksExcludedFoldersQueryOptions(spacePath);
	await queryClient.cancelQueries({ queryKey });
	queryClient.setQueryData(queryKey, folders);
}

export async function renameTasksExcludedFolder(
	spacePath: string,
	fromPath: string,
	toPath: string,
): Promise<void> {
	const isAffected = (folder: string) => folder === fromPath || folder.startsWith(`${fromPath}/`);
	const { tasks } = await loadSettings({ spacePath });
	if (!tasks.excludedFolders.some(isAffected)) return;
	await updateTasksExcludedFolders(spacePath, (current) =>
		current.map((folder) =>
			isAffected(folder) ? `${toPath}${folder.slice(fromPath.length)}` : folder,
		),
	);
}
