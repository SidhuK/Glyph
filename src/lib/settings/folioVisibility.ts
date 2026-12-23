import { isRecord } from "./model";

export const FOLIO_LIST_KEYS = [
	"preview",
	"date",
	"tags",
	"folder",
	"status",
	"taskProgress",
	"image",
	"noteCount",
	"filterField",
] as const;
export const FOLIO_PAGE_KEYS = ["folders", "year"] as const;
export const FOLIO_CARD_KEYS = ["preview", "date", "folder", "status", "taskProgress"] as const;

export type FolioListVisibility = Readonly<Record<(typeof FOLIO_LIST_KEYS)[number], boolean>>;
type FolioPageVisibility = Readonly<Record<(typeof FOLIO_PAGE_KEYS)[number], boolean>>;
type FolioCardVisibility = Readonly<Record<(typeof FOLIO_CARD_KEYS)[number], boolean>>;

export interface FolioVisibility {
	readonly list: FolioListVisibility;
	readonly page: FolioPageVisibility;
	readonly card: FolioCardVisibility;
}

function shownUnlessOff(section: unknown): (key: string) => boolean {
	const record = isRecord(section) ? section : {};
	return (key) => record[key] !== false;
}

export function normalizeFolioVisibility(value: unknown): FolioVisibility {
	const record = isRecord(value) ? value : {};
	const list = shownUnlessOff(record.list);
	const page = shownUnlessOff(record.page);
	const card = shownUnlessOff(record.card);
	return {
		list: {
			preview: list("preview"),
			date: list("date"),
			tags: list("tags"),
			folder: list("folder"),
			status: list("status"),
			taskProgress: list("taskProgress"),
			image: list("image"),
			noteCount: list("noteCount"),
			filterField: list("filterField"),
		},
		page: { folders: page("folders"), year: page("year") },
		card: {
			preview: card("preview"),
			date: card("date"),
			folder: card("folder"),
			status: card("status"),
			taskProgress: card("taskProgress"),
		},
	};
}

export const DEFAULT_FOLIO_VISIBILITY: FolioVisibility = normalizeFolioVisibility(null);
