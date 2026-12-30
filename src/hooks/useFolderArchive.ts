import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useSpace, useUILayoutContext } from "../contexts";
import { extractErrorMessage } from "../lib/errorUtils";
import { invoke } from "../lib/tauri";
import { toast } from "../lib/toast";
import { basename } from "../utils/path";
import { ARCHIVED_PATHS_QUERY_ROOT } from "./useNoteArchive";

interface FolderArchiveVariables {
	path: string;
	archived: boolean;
	expectedSpace: string;
}

export function useFolderArchive() {
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const { archiveEnabled, settingsSpacePath } = useUILayoutContext();
	const client = useQueryClient();
	const mutation = useMutation({
		mutationFn: ({ path, archived, expectedSpace }: FolderArchiveVariables) =>
			invoke("folder_set_archived", { path, archived, expected_space: expectedSpace }),
		onSuccess: async (_, variables): Promise<void> => {
			await client.invalidateQueries({ queryKey: ARCHIVED_PATHS_QUERY_ROOT });
			toast.success(
				t(
					variables.archived ? "noteCollections.folderArchived" : "noteCollections.folderRestored",
					{
						folder: basename(variables.path),
					},
				),
				{
					action: {
						label: t("noteCollections.undo"),
						onClick: () => mutation.mutate({ ...variables, archived: !variables.archived }),
					},
				},
			);
		},
		onError: (error) =>
			toast.error(t("noteCollections.folderActionFailed"), {
				description: extractErrorMessage(error),
			}),
	});
	return {
		enabled: archiveEnabled && settingsSpacePath === spacePath,
		isPending: mutation.isPending,
		setArchived: (path: string, archived: boolean) => {
			if (!spacePath) return;
			mutation.mutate({ path, archived, expectedSpace: spacePath });
		},
	};
}
