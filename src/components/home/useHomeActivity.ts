import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { useFileTreeContext, useUILayoutContext } from "../../contexts";
import { noteActivityQueryOptions } from "../../lib/navigationPrefetch";
import type { NoteActivityItem } from "../../lib/tauri";
import { type ActivityNote, buildActivityDays } from "../app/activity/activityDays";
import type { FolioItem } from "../folio/useFolioNotes";
import {
	type DatedPath,
	type HomeView,
	buildFolders,
	countByTopFolder,
	hiddenTemplates,
	isInside,
	newestFirst,
	withDates,
} from "./homeModel";
import { wholeSpaceActivityOptions } from "./homeQueries";
import { type DaySpan, pathsInSpan } from "./year/daySpan";

const NO_ACTIVITY: NoteActivityItem[] = [];
const NO_FILES: FolioItem[] = [];

interface HomeActivityRequest {
	view: HomeView;
	span: DaySpan | null;
	glance: string | null;
	files: FolioItem[];
}

export function useHomeActivity({ view, span, glance, files }: HomeActivityRequest) {
	const { itemAppearance } = useFileTreeContext();
	const { dailyNotesFolder, templateFolder } = useUILayoutContext();
	const { place, tag, person } = view;
	const everything = useQuery(wholeSpaceActivityOptions(templateFolder));
	const found = useQuery({
		...noteActivityQueryOptions({
			tag,
			person,
			templateFolder: hiddenTemplates(place, templateFolder),
		}),
		placeholderData: keepPreviousData,
	});
	const allNotes = everything.data ?? NO_ACTIVITY;
	const foundNotes = found.data ?? NO_ACTIVITY;

	const folders = useMemo(
		() => buildFolders(newestFirst<DatedPath>(allNotes, files), itemAppearance),
		[allNotes, files, itemAppearance],
	);
	const foundFiles = tag !== null || person !== null ? NO_FILES : files;
	const foundItems = useMemo(
		() => newestFirst<ActivityNote>(foundNotes, withDates(foundFiles)),
		[foundFiles, foundNotes],
	);
	const days = useMemo(
		() => buildActivityDays(foundItems, dailyNotesFolder),
		[dailyNotesFolder, foundItems],
	);
	const spanPaths = useMemo(() => (span ? pathsInSpan(days, span) : null), [days, span]);
	const matching = useMemo(() => {
		if (!spanPaths) return foundItems;
		const inSpan = new Set(spanPaths);
		return foundItems.filter((note) => inSpan.has(note.note_path));
	}, [foundItems, spanPaths]);
	const folderCounts = useMemo(() => countByTopFolder(matching), [matching]);
	const inPlace = useMemo(
		() => matching.filter((note) => isInside(note.note_path, place)),
		[matching, place],
	);
	const innerFolders = useMemo(
		() => (place === null ? [] : buildFolders(inPlace, itemAppearance, place)),
		[inPlace, itemAppearance, place],
	);

	const focus = place ?? folders.find((folder) => folder.path === glance)?.path ?? null;
	const trayDays = useMemo(
		() =>
			focus === null
				? days
				: buildActivityDays(
						foundItems.filter((note) => isInside(note.note_path, focus)),
						dailyNotesFolder,
					),
		[dailyNotesFolder, days, focus, foundItems],
	);

	return {
		folders,
		folderCounts,
		innerFolders,
		count: inPlace.length,
		foundFiles,
		spanPaths,
		focus,
		trayDays,
		isLoading: everything.isPending || found.isPending,
		error: everything.error ?? found.error,
	};
}
