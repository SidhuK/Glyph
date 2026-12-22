import { useMemo } from "react";
import { useUILayoutContext } from "../../contexts";
import { DEFAULT_FOLIO_SCOPE } from "../folio/folioScopes";
import { useFolioNotes } from "../folio/useFolioNotes";
import { viewOf } from "./homeModel";
import { HOME_SORT, NO_PINS } from "./homeQueries";
import { useHomeActivity } from "./useHomeActivity";
import { useHomeCards } from "./useHomeCards";
import type { DaySpan } from "./year/daySpan";

export function useHomeNotes(
	span: DaySpan | null,
	glance: string | null,
	previousPlace: string | null,
) {
	const { folioScope, templateFolder } = useUILayoutContext();
	const view = useMemo(() => viewOf(folioScope), [folioScope]);
	const newest = useFolioNotes(DEFAULT_FOLIO_SCOPE, HOME_SORT, "", NO_PINS, templateFolder);
	const { recent, files } = useMemo(
		() => ({
			recent: newest.notes.filter((note) => note.is_markdown),
			files: newest.notes.filter((note) => !note.is_markdown),
		}),
		[newest.notes],
	);
	const activity = useHomeActivity({ view, span, glance, previousPlace, files });
	const cards = useHomeCards({
		view,
		spanPaths: activity.spanPaths,
		recent,
		recentHasMore: newest.hasNextPage,
		files: activity.foundFiles,
	});
	return {
		view,
		activity,
		cards,
		isLoading: activity.isLoading || newest.isLoading,
		error: activity.error ?? newest.error ?? cards.error,
	};
}

export type HomeNotes = ReturnType<typeof useHomeNotes>;
