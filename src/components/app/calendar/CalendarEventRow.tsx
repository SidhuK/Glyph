import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { NoteIcon, PlusSignIcon } from "@hugeicons/core-free-icons";
import { endOfDay, startOfDay } from "date-fns";
import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { useUILayoutContext } from "../../../contexts";
import { eventTitle } from "../../../lib/meetingNotes";
import { showNativeContextMenu } from "../../../lib/nativeContextMenu";
import type { AppleCalendarEvent } from "../../../lib/tauri";

interface CalendarEventRowProps {
	event: AppleCalendarEvent;
	notePath: string | undefined;
	day: Date;
	onOpenNote: (event: AppleCalendarEvent) => void;
}

const TIME_FORMAT = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });

function timeLabelOnDay(event: AppleCalendarEvent, day: Date, allDayLabel: string): string {
	const startsEarlier = event.start_ms < startOfDay(day).getTime();
	const endsLater = event.end_ms > endOfDay(day).getTime();
	if (event.is_all_day || (startsEarlier && endsLater)) return allDayLabel;
	return startsEarlier
		? `– ${TIME_FORMAT.format(event.end_ms)}`
		: TIME_FORMAT.format(event.start_ms);
}

export function CalendarEventRow({ event, notePath, day, onOpenNote }: CalendarEventRowProps) {
	const { t } = useTranslation("shell");
	const { openSettings } = useUILayoutContext();
	const title = eventTitle(event);
	const timeLabel = timeLabelOnDay(event, day, t("calendar.events.allDay"));
	const actionLabel = notePath
		? t("calendar.events.openMeetingNote")
		: t("calendar.events.createMeetingNote");
	const timeRange = event.is_all_day
		? timeLabel
		: TIME_FORMAT.formatRange(event.start_ms, event.end_ms);

	const handleContextMenu = (mouseEvent: MouseEvent<HTMLButtonElement>) => {
		void showNativeContextMenu(mouseEvent, [
			{ label: actionLabel, action: () => onOpenNote(event) },
			{ type: "separator" },
			{ label: t("calendar.events.chooseCalendars"), action: () => openSettings("space") },
		]).catch((error: unknown) => {
			console.error("Failed to show calendar event context menu", error);
		});
	};

	return (
		<button
			type="button"
			className="calendarRow"
			data-kind="event"
			data-has-note={notePath ? "" : undefined}
			title={[title, timeRange, event.location, event.calendar_title].filter(Boolean).join("\n")}
			aria-label={`${actionLabel}: ${title}, ${timeRange}`}
			onClick={() => onOpenNote(event)}
			onContextMenu={handleContextMenu}
		>
			<span
				className="calendarEventBar"
				style={{ background: event.calendar_color ?? "var(--text-tertiary)" }}
				aria-hidden="true"
			/>
			<span className="calendarEventTime">{timeLabel}</span>
			<span className="calendarRowText">{title}</span>
			<span className="calendarEventAction" aria-hidden="true">
				<HugeiconsIcon icon={notePath ? NoteIcon : PlusSignIcon} size="var(--icon-xs)" />
			</span>
		</button>
	);
}
