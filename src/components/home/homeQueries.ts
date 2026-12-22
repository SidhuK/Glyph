import { noteActivityQueryOptions } from "../../lib/navigationPrefetch";
import { queryClient } from "../../lib/queryClient";
import { DEFAULT_FOLIO_SCOPE } from "../folio/folioScopes";
import { folioNotesQueryOptions } from "../folio/useFolioNotes";

export const HOME_SORT = "modified-desc" as const;
export const NO_PINS: string[] = [];

export function wholeSpaceActivityOptions(templateFolder: string | null) {
	return noteActivityQueryOptions({ tag: null, person: null, query: "", templateFolder });
}

export function prefetchNotesHome(templateFolder: string | null) {
	void queryClient.prefetchQuery(wholeSpaceActivityOptions(templateFolder));
	void queryClient.prefetchInfiniteQuery(
		folioNotesQueryOptions(DEFAULT_FOLIO_SCOPE, HOME_SORT, "", NO_PINS),
	);
}
