import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useEditorContext } from "../contexts";
import { extractErrorMessage } from "../lib/errorUtils";
import { OLD_STATUS_REPLACEMENTS } from "../lib/statusProperties";
import { type NoteBatchResult, type StatusReplaceUndo, invoke } from "../lib/tauri";
import { toast } from "../lib/toast";

const UNDO_TOAST_DURATION_MS = 20_000;

export function oldStatusUsageQueryOptions(spacePath: string | null) {
	return queryOptions({
		queryKey: ["navigation", "old-status-usage", spacePath],
		queryFn: () =>
			invoke("databases_status_usage", { status_ids: [...OLD_STATUS_REPLACEMENTS.keys()] }),
		enabled: Boolean(spacePath),
		staleTime: 0,
	});
}

interface ReplaceVariables {
	replacements: Record<string, string>;
	paths: string[];
	expectedSpace: string;
}

interface RestoreVariables {
	undo: StatusReplaceUndo;
	expectedSpace: string;
}

function failureLines(failures: NoteBatchResult["failures"]): string[] {
	return failures.map(({ path, error }) => `${path}: ${error}`);
}

export function useReplaceOldStatuses() {
	const { t } = useTranslation("shell");
	const { prepareEditorsForExternalMutation } = useEditorContext();
	const client = useQueryClient();

	const prepareNotes = async (paths: string[]) => {
		if (!(await prepareEditorsForExternalMutation(paths))) {
			throw new Error(t("noteCollections.unsaved"));
		}
	};
	const refresh = () => client.invalidateQueries({ queryKey: ["navigation"] });
	const showError = (error: unknown) =>
		toast.error(t("noteCollections.actionFailed"), { description: extractErrorMessage(error) });

	const restore = useMutation({
		mutationFn: async ({ undo, expectedSpace }: RestoreVariables) => {
			await prepareNotes(undo.notes.map((note) => note.path));
			return invoke("databases_restore_statuses", { undo, expected_space: expectedSpace });
		},
		onSuccess: async (result) => {
			await refresh();
			const problems = failureLines(result.failures);
			if (result.kept_collections.length > 0) {
				problems.push(
					t("collections.oldStatuses.collectionsKept", {
						names: result.kept_collections.join(", "),
					}),
				);
			}
			if (problems.length > 0) {
				toast.error(t("noteCollections.partialFailure"), { description: problems.join("\n") });
				return;
			}
			toast.success(t("collections.oldStatuses.restored", { count: result.restored_count }));
		},
		onError: showError,
	});

	return useMutation({
		mutationFn: async ({ replacements, paths, expectedSpace }: ReplaceVariables) => {
			await prepareNotes(paths);
			return invoke("databases_replace_statuses", {
				replacements,
				paths,
				expected_space: expectedSpace,
			});
		},
		onSuccess: async (result, { expectedSpace }) => {
			await refresh();
			const options = {
				duration: UNDO_TOAST_DURATION_MS,
				action: {
					label: t("noteCollections.undo"),
					onClick: () => restore.mutate({ undo: result.undo, expectedSpace }),
				},
			};
			if (result.failures.length > 0) {
				toast.error(t("noteCollections.partialFailure"), {
					...options,
					description: failureLines(result.failures).join("\n"),
				});
				return;
			}
			toast.success(
				t("collections.oldStatuses.changed", { count: result.undo.notes.length }),
				options,
			);
		},
		onError: showError,
	});
}
