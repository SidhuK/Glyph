import { useQuery } from "@tanstack/react-query";
import { useSpace, useUILayoutContext } from "@/contexts";
import { tasksExcludedFoldersQueryOptions } from "@/lib/tasksExcludedFolders";
import { isInTemplatesFolder } from "@/lib/templates";
import type { TaskQueryFilters, TaskRecord, TaskView } from "@/lib/tauri";
import { isInAnyFolder } from "@/utils/path";
import { useTasks } from "../TasksContext";
import { withHeldTasks } from "./heldTasks";
import { tasksViewQueryOptions } from "./taskQueries";

interface UseTaskRecordsOptions {
	view: TaskView;
	filters: TaskQueryFilters;
	enabled?: boolean;
}

const NO_RECORDS: readonly TaskRecord[] = [];
const NO_FOLDERS: readonly string[] = [];

export function useTaskRecords({ view, filters, enabled = true }: UseTaskRecordsOptions) {
	const { spacePath } = useSpace();
	const { templateFolder } = useUILayoutContext();
	const { today, held } = useTasks();
	const excluded = useQuery(tasksExcludedFoldersQueryOptions(spacePath));
	const query = useQuery({
		...tasksViewQueryOptions({ spacePath, view, filters, today }),
		enabled: enabled && excluded.isSuccess,
	});
	const showTemplates = filters.folder_prefixes.length > 0 || filters.note_paths.length > 0;
	const fetched = query.data ?? NO_RECORDS;
	const excludedFolders = excluded.data ?? NO_FOLDERS;
	const visible = fetched.filter(
		(record) =>
			!isInAnyFolder(record.note_path, excludedFolders) &&
			(showTemplates || !isInTemplatesFolder(record.note_path, templateFolder)),
	);
	return {
		query: excluded.isSuccess ? query : excluded,
		records: withHeldTasks(visible, held),
	};
}
