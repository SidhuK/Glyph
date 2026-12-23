import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { useFileTreeContext, useUILayoutContext } from "../../contexts";
import { useFolioVisibility } from "../../hooks/useFolioVisibility";
import { noteActivityQueryOptions } from "../../lib/navigationPrefetch";
import type { NoteActivityItem } from "../../lib/tauri";
import { type ActivityNote, buildActivityDays } from "../app/activity/activityDays";
import type { FolioItem } from "../folio/useFolioNotes";
import {
	type DatedPath,
	type HomeFolder,
	type HomeView,
	buildFolders,
	countByFolder,
	hiddenTemplates,
	isInside,
	newestFirst,
	withDates,
} from "./homeModel";
import { wholeSpaceActivityOptions } from "./homeQueries";
import { type DaySpan, pathsInSpan } from "./year/daySpan";

const NO_ACTIVITY: NoteActivityItem[] = [];
const NO_FILES: FolioItem[] = [];
const NO_FOLDERS: HomeFolder[] = [];

interface HomeActivityRequest {
	view: HomeView;
	span: DaySpan | null;
	glance: string | null;
	previousPlace: string | null;
	files: FolioItem[];
}

export function useHomeActivity({ view, span, glance, previousPlace, files }: HomeActivityRequest) {
	const { itemAppearance } = useFileTreeContext();
	const { dailyNotesFolder, templateFolder } = useUILayoutContext();
	const { folders: showsFolders } = useFolioVisibility().page;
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

	const allItems = useMemo(() => newestFirst<DatedPath>(allNotes, files), [allNotes, files]);
	const previousFolders = useMemo(
		() => (showsFolders ? buildFolders(allItems, itemAppearance, previousPlace) : NO_FOLDERS),
		[allItems, itemAppearance, previousPlace, showsFolders],
	);
	const foundFiles = tag !== null || person !== null ? NO_FILES : files;
	const foundItems = useMemo(
		() => newestFirst<ActivityNote>(foundNotes, withDates(foundFiles)),
		[foundFiles, foundNotes],
	);
	const folders = useMemo(
		() =>
			showsFolders
				? buildFolders(place === null ? allItems : foundItems, itemAppearance, place)
				: NO_FOLDERS,
		[allItems, foundItems, itemAppearance, place, showsFolders],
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
	const folderCounts = useMemo(() => countByFolder(matching, place), [matching, place]);
	const inPlace = useMemo(
		() => matching.filter((note) => isInside(note.note_path, place)),
		[matching, place],
	);

	const focus = folders.find((folder) => folder.path === glance)?.path ?? place;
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
		previousFolders,
		count: inPlace.length,
		foundFiles,
		spanPaths,
		focus,
		trayDays,
		isLoading: everything.isPending || found.isPending,
		error: everything.error ?? found.error,
	};
}
