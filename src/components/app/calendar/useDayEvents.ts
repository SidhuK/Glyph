import { skipToken, useMutation, useQuery } from "@tanstack/react-query";
import { addDays, startOfDay } from "date-fns";
import { useTranslation } from "react-i18next";
import { useSpace } from "../../../contexts";
import {
	appleCalendarAccessQueryOptions,
	appleCalendarSettingsQueryOptions,
} from "../../../lib/appleCalendar";
import { calendarQueryKeys } from "../../../lib/calendarActivity";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { openOrCreateMeetingNote } from "../../../lib/meetingNotes";
import { DEFAULT_APPLE_CALENDAR_SETTINGS } from "../../../lib/settings/appleCalendar";
import { type AppleCalendarEvent, invoke } from "../../../lib/tauri";
import { toast } from "../../../lib/toast";
import { requireSpacePath } from "../../settings/spaceFolderSelection";

const EVENTS_REFRESH_MS = 60_000;

export function useDayEvents(day: Date, onOpenNote: (path: string) => void) {
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const settingsQuery = useQuery(appleCalendarSettingsQueryOptions(spacePath));
	const settings = settingsQuery.data ?? DEFAULT_APPLE_CALENDAR_SETTINGS;
	const { enabled } = settings;
	const accessQuery = useQuery({ ...appleCalendarAccessQueryOptions(), enabled });
	const access = enabled ? accessQuery.data : undefined;
	const canRead = access === "granted";
	const request = {
		start_ms: startOfDay(day).getTime(),
		end_ms: startOfDay(addDays(day, 1)).getTime(),
		hidden_calendar_ids: settings.hiddenCalendarIds,
		include_all_day: settings.showAllDayEvents,
	};
	const eventsQuery = useQuery({
		queryKey: ["apple-calendar", "events", request] as const,
		queryFn: () => invoke("apple_calendar_events", { request }),
		enabled: canRead,
		refetchInterval: EVENTS_REFRESH_MS,
	});
	const events = canRead ? (eventsQuery.data ?? []) : [];
	const eventKeys = events.map((event) => event.key);
	const notesQuery = useQuery({
		queryKey: [...calendarQueryKeys.all, "event-notes", spacePath, eventKeys] as const,
		queryFn:
			eventKeys.length > 0
				? () => invoke("apple_calendar_event_notes", { event_keys: eventKeys })
				: skipToken,
		networkMode: "always",
	});
	const error = settingsQuery.error ?? accessQuery.error ?? eventsQuery.error ?? notesQuery.error;

	const openNote = useMutation({
		scope: { id: "meeting-note" },
		networkMode: "always",
		mutationFn: async (event: AppleCalendarEvent) =>
			openOrCreateMeetingNote({ event, spacePath: requireSpacePath(spacePath), settings }),
		onSuccess: onOpenNote,
		onError: (cause) =>
			toast.error(t("calendar.events.openFailed"), { description: extractErrorMessage(cause) }),
	});

	return {
		enabled,
		access,
		events,
		notePaths: notesQuery.data ?? {},
		isPending: enabled && (accessQuery.isPending || (canRead && eventsQuery.isPending)),
		errorMessage: error && extractErrorMessage(error),
		openNote: openNote.mutate,
	};
}
