export const ACTIVITY_TIMELINE_TAB_ID = "__glyph_activity_timeline__";
export const INBOX_TAB_ID = "__glyph_inbox__";
export const ARCHIVE_TAB_ID = "__glyph_archive__";

export function isNotesHome(tabPath: string | null, folioMode: boolean): boolean {
	return tabPath === ACTIVITY_TIMELINE_TAB_ID || (folioMode && tabPath === null);
}
