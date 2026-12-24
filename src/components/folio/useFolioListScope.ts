import { useCallback, useMemo, useState } from "react";
import { useSpace, useUILayoutContext } from "../../contexts";
import { ACTIVITY_TIMELINE_TAB_ID, ARCHIVE_TAB_ID, INBOX_TAB_ID } from "../../lib/activityTimeline";
import type { FolioListScope } from "./folioScopes";

type FolioCollection = "inbox" | "archive";

const ARCHIVE_SCOPE: FolioListScope = { kind: "archive" };

function collectionAt(
	tabPath: string | null,
	previous: FolioCollection | null,
): FolioCollection | null {
	if (tabPath === INBOX_TAB_ID) return "inbox";
	if (tabPath === ARCHIVE_TAB_ID) return "archive";
	return tabPath === null || tabPath === ACTIVITY_TIMELINE_TAB_ID ? null : previous;
}

export function useFolioListScope(activeTabPath: string | null) {
	const { spacePath } = useSpace();
	const { folioScope, defaultNewNoteFolder, archiveEnabled, settingsSpacePath } =
		useUILayoutContext();
	const [browsing, setBrowsing] = useState(() => ({
		activeTabPath,
		folioScope,
		collection: collectionAt(activeTabPath, null),
	}));
	const scopeChanged = browsing.folioScope !== folioScope;
	if (browsing.activeTabPath !== activeTabPath) {
		const previous = scopeChanged ? null : browsing.collection;
		setBrowsing({ activeTabPath, folioScope, collection: collectionAt(activeTabPath, previous) });
	} else if (scopeChanged) {
		setBrowsing({ activeTabPath, folioScope, collection: null });
	}
	const browseCollection = useCallback(
		(next: FolioCollection) => setBrowsing((current) => ({ ...current, collection: next })),
		[],
	);
	const { collection } = browsing;
	const settingsReady = settingsSpacePath === spacePath;
	const listScope = useMemo((): FolioListScope => {
		if (settingsReady && collection === "inbox" && defaultNewNoteFolder) {
			return { kind: "folder", folderPrefix: defaultNewNoteFolder };
		}
		if (settingsReady && collection === "archive" && archiveEnabled) return ARCHIVE_SCOPE;
		return folioScope;
	}, [archiveEnabled, collection, defaultNewNoteFolder, folioScope, settingsReady]);
	return { listScope, collection, browseCollection };
}
