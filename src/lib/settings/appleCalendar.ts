import { normalizeRelPath } from "../../utils/path";
import { isRecord } from "./model";

export interface AppleCalendarSettings {
	enabled: boolean;
	hiddenCalendarIds: string[];
	showAllDayEvents: boolean;
	notesFolder: string;
	notesTemplate: string | null;
}

export const DEFAULT_MEETING_NOTES_FOLDER = "Meetings";

export const DEFAULT_APPLE_CALENDAR_SETTINGS: AppleCalendarSettings = {
	enabled: false,
	hiddenCalendarIds: [],
	showAllDayEvents: true,
	notesFolder: DEFAULT_MEETING_NOTES_FOLDER,
	notesTemplate: null,
};

export function normalizeAppleCalendarSettings(value: unknown): AppleCalendarSettings {
	const defaults = DEFAULT_APPLE_CALENDAR_SETTINGS;
	if (!isRecord(value)) return defaults;
	const { enabled, hiddenCalendarIds, showAllDayEvents, notesFolder, notesTemplate } = value;
	return {
		enabled: enabled === true,
		hiddenCalendarIds: Array.isArray(hiddenCalendarIds)
			? hiddenCalendarIds.filter((id) => typeof id === "string")
			: defaults.hiddenCalendarIds,
		showAllDayEvents: showAllDayEvents !== false,
		notesFolder:
			typeof notesFolder === "string" ? normalizeRelPath(notesFolder) : defaults.notesFolder,
		notesTemplate:
			typeof notesTemplate === "string" ? normalizeRelPath(notesTemplate) || null : null,
	};
}
