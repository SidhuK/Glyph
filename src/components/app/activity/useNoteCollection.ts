import { useInfiniteQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { useTaskSummariesForPaths } from "../../../hooks/useTaskSummariesForPaths";
import { ACTIVITY_DOCS_PAGE_SIZE, allDocsPagesQueryOptions } from "../../../lib/navigationPrefetch";
import { isInTemplatesFolder } from "../../../lib/templates";

interface NoteCollectionInput {
	folder: string | null;
	templateFolder: string | null;
	archived: boolean;
	enabled: boolean;
}

export function useNoteCollection({
	folder,
	templateFolder,
	archived,
	enabled,
}: NoteCollectionInput) {
	const notesQuery = useInfiniteQuery({
		...allDocsPagesQueryOptions(folder, ACTIVITY_DOCS_PAGE_SIZE, archived),
		enabled,
	});
	const notes = useMemo(
		() =>
			(notesQuery.data?.pages.flatMap((page) => page.items) ?? []).filter(
				(note) => !isInTemplatesFolder(note.note_path, templateFolder),
			),
		[notesQuery.data, templateFolder],
	);
	const notePaths = useMemo(() => notes.map((note) => note.note_path), [notes]);
	const taskSummariesByPath = useTaskSummariesForPaths(notePaths, true);
	return { notes, notesQuery, taskSummariesByPath };
}
