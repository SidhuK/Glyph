import { type Dispatch, type SetStateAction, useCallback } from "react";
import { boardCreateValue } from "../../lib/database/board";
import { extractErrorMessage } from "../../lib/errorUtils";
import { invalidateDatabasePrefetch } from "../../lib/navigationPrefetch";
import type {
	DatabaseCellValue,
	DatabaseColumn,
	DatabaseCreateRowInitialValue,
	DatabaseRow,
	WorkspaceDatabaseDocument,
} from "../../lib/tauri";
import { invoke } from "../../lib/tauri";
import { displayNameFromPath } from "../../utils/path";
import type { PaneErrorHandlers } from "./types";

function fileNameFromTitle(notePath: string, nextTitle: string): string {
	const currentName = notePath.split("/").pop()?.trim() || "Untitled.md";
	const fallbackDotIndex = currentName.lastIndexOf(".");
	if (fallbackDotIndex <= 0 || fallbackDotIndex === currentName.length - 1) {
		return nextTitle;
	}
	return `${nextTitle}${currentName.slice(fallbackDotIndex)}`;
}

interface UseDatabaseRowActionsOptions extends PaneErrorHandlers {
	document: WorkspaceDatabaseDocument | null;
	selectedViewId: string | null;
	onRenameNotePath: (notePath: string, nextName: string) => Promise<string | null>;
	setRows: Dispatch<SetStateAction<DatabaseRow[]>>;
	setSelectedRowPath: Dispatch<SetStateAction<string | null>>;
}

export function useDatabaseRowActions({
	document,
	selectedViewId,
	onRenameNotePath,
	setRows,
	setSelectedRowPath,
	setError,
	clearError,
}: UseDatabaseRowActionsOptions) {
	const handleUpdateCell = useCallback(
		async (notePath: string, column: DatabaseColumn, value: DatabaseCellValue) => {
			try {
				const updatedRow = await invoke("databases_update_cell", {
					note_path: notePath,
					column,
					value,
				});
				clearError();
				setRows((current) => {
					const existingIndex = current.findIndex((row) => row.note_path === notePath);
					if (existingIndex === -1) {
						return [...current, updatedRow];
					}
					const next = [...current];
					next[existingIndex] = updatedRow;
					return next;
				});
				if (document && selectedViewId) {
					invalidateDatabasePrefetch(document.database.id);
				}
			} catch (cause) {
				setError(extractErrorMessage(cause));
				throw cause;
			}
		},
		[clearError, document, selectedViewId, setError, setRows],
	);

	const handleRenameRowTitle = useCallback(
		async (notePath: string, nextTitle: string): Promise<boolean> => {
			const title = nextTitle.trim();
			if (!title) return false;
			try {
				const renamedPath = await onRenameNotePath(notePath, fileNameFromTitle(notePath, title));
				if (!renamedPath) return false;
				clearError();
				setRows((current) =>
					current.map((row) =>
						row.note_path === notePath
							? { ...row, note_path: renamedPath, title: displayNameFromPath(renamedPath) }
							: row,
					),
				);
				setSelectedRowPath((current) => (current === notePath ? renamedPath : current));
				if (document) invalidateDatabasePrefetch(document.database.id);
				return true;
			} catch (cause) {
				setError(extractErrorMessage(cause));
				return false;
			}
		},
		[clearError, document, onRenameNotePath, setError, setRows, setSelectedRowPath],
	);

	const handleCreateRow = useCallback(
		async (initialValue?: { column: DatabaseColumn; laneId: string } | null) => {
			if (!document) return;
			const createdValue =
				initialValue != null ? boardCreateValue(initialValue.column, initialValue.laneId) : null;
			const initialValues: DatabaseCreateRowInitialValue[] =
				initialValue != null && createdValue != null
					? [{ column: initialValue.column, value: createdValue }]
					: [];
			try {
				const created = await invoke("databases_create_row", {
					database_id: document.database.id,
					initial_values: initialValues,
				});
				clearError();
				invalidateDatabasePrefetch(document.database.id);
				setSelectedRowPath(created.note_path);
				setRows((current) =>
					current.some((row) => row.note_path === created.note_path)
						? current.map((row) => (row.note_path === created.note_path ? created.row : row))
						: [created.row, ...current],
				);
			} catch (cause) {
				setError(extractErrorMessage(cause));
			}
		},
		[clearError, document, setError, setRows, setSelectedRowPath],
	);

	return {
		handleUpdateCell,
		handleRenameRowTitle,
		handleCreateRow,
	};
}
