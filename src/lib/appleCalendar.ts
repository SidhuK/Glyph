import { queryOptions, skipToken } from "@tanstack/react-query";
import { rewritePrefix } from "../hooks/fileTreeHelpers";
import { queryClient } from "./queryClient";
import { loadSettings, updateSpaceSetting } from "./settings";
import type { AppleCalendarSettings } from "./settings/appleCalendar";
import { SPACE_SETTINGS } from "./settings/definitions";
import { invoke } from "./tauri";

const DENIED_ACCESS_RECHECK_MS = 3_000;

queryClient.setQueryDefaults(["apple-calendar"], { networkMode: "always" });

export const CALENDAR_PRIVACY_SETTINGS_URL =
	"x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars";

export function appleCalendarSettingsQueryOptions(spacePath: string | null) {
	return queryOptions({
		queryKey: ["settings", "apple-calendar", spacePath] as const,
		queryFn: spacePath ? async () => (await loadSettings({ spacePath })).appleCalendar : skipToken,
		networkMode: "always",
	});
}

export async function updateAppleCalendarSettings(
	spacePath: string,
	update: (current: AppleCalendarSettings) => AppleCalendarSettings,
): Promise<void> {
	const settings = await updateSpaceSetting(SPACE_SETTINGS.appleCalendar, spacePath, update);
	const { queryKey } = appleCalendarSettingsQueryOptions(spacePath);
	await queryClient.cancelQueries({ queryKey });
	queryClient.setQueryData(queryKey, settings);
}

export function appleCalendarAccessQueryOptions() {
	return queryOptions({
		queryKey: ["apple-calendar", "access"] as const,
		queryFn: () => invoke("apple_calendar_access"),
		staleTime: 0,
		refetchInterval: (query) => (query.state.data === "denied" ? DENIED_ACCESS_RECHECK_MS : false),
	});
}

export async function requestAppleCalendarAccess(): Promise<void> {
	const access = await invoke("apple_calendar_request_access");
	queryClient.setQueryData(appleCalendarAccessQueryOptions().queryKey, access);
}

export async function setAppleCalendarEnabled(spacePath: string, enabled: boolean): Promise<void> {
	await updateAppleCalendarSettings(spacePath, (current) => ({ ...current, enabled }));
	if (enabled) await requestAppleCalendarAccess();
}

export async function renameMeetingNotePaths(
	spacePath: string,
	fromPath: string,
	toPath: string,
): Promise<void> {
	await updateAppleCalendarSettings(spacePath, (current) => {
		const notesFolder = rewritePrefix(current.notesFolder, fromPath, toPath);
		const notesTemplate =
			current.notesTemplate && rewritePrefix(current.notesTemplate, fromPath, toPath);
		return notesFolder === current.notesFolder && notesTemplate === current.notesTemplate
			? current
			: { ...current, notesFolder, notesTemplate };
	});
}
