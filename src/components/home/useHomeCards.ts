import { useMemo } from "react";
import { useUILayoutContext } from "../../contexts";
import { isInTemplatesFolder } from "../../lib/templates";
import { type FolioItem, useFolioNotes } from "../folio/useFolioNotes";
import {
	type HomeView,
	hiddenTemplates,
	isInside,
	matchesSearch,
	matchesView,
	newestFirst,
	noteTime,
} from "./homeModel";
import { HOME_SORT, NO_PINS } from "./homeQueries";

interface HomeCardsRequest {
	view: HomeView;
	search: string;
	spanPaths: string[] | null;
	recent: FolioItem[];
	recentHasMore: boolean;
	files: FolioItem[];
}

export function useHomeCards({
	view,
	search,
	spanPaths,
	recent,
	recentHasMore,
	files,
}: HomeCardsRequest) {
	const { folioScope, templateFolder } = useUILayoutContext();
	const { notes, hasNextPage, isFetchingNextPage, isLoading, fetchNextPage, error } =
		useFolioNotes(folioScope, HOME_SORT, search, NO_PINS, templateFolder, {
			paths: spanPaths,
			includeFiles: false,
		});
	const cards = useMemo(() => {
		const hidden = hiddenTemplates(view.place, templateFolder);
		const inSpan = spanPaths && new Set(spanPaths);
		const alreadyLoaded = () =>
			recent.filter(
				(note) =>
					matchesView(note, view) &&
					matchesSearch(note, search) &&
					(!inSpan || inSpan.has(note.note_path)),
			);
		const shown = (isLoading ? alreadyLoaded() : notes).filter(
			(note) => !isInTemplatesFolder(note.note_path, hidden),
		);
		const loaded = isLoading ? recent : notes;
		const hasOlder = isLoading ? recentHasMore : hasNextPage;
		const settledAfter = hasOlder && loaded.length ? noteTime(loaded[loaded.length - 1]) : 0;
		const shownFiles = files.filter(
			(file) =>
				isInside(file.note_path, view.place) &&
				(!inSpan || inSpan.has(file.note_path)) &&
				noteTime(file) >= settledAfter,
		);
		return newestFirst(shown, shownFiles);
	}, [
		files,
		hasNextPage,
		isLoading,
		notes,
		recent,
		recentHasMore,
		search,
		spanPaths,
		templateFolder,
		view,
	]);
	const previews = useMemo(
		() => new Map([...recent, ...notes].map((note) => [note.note_path, note.preview] as const)),
		[notes, recent],
	);
	return {
		cards,
		previews,
		isLoading,
		error,
		hasMore: hasNextPage && !error,
		isLoadingMore: isFetchingNextPage,
		loadMore: fetchNextPage,
	};
}

export type HomeCardList = ReturnType<typeof useHomeCards>;
