import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import {
	ArrowRight01Icon,
	Calendar03Icon,
	NoteIcon,
	PlusSignIcon,
} from "@hugeicons/core-free-icons";
import { isSameDay } from "date-fns";
import { useTranslation } from "react-i18next";
import { useUILayoutContext } from "../../../contexts";
import { CalendarAccessNotice } from "./CalendarAccessNotice";
import { CalendarEventRow } from "./CalendarEventRow";
import { useCalendarDayNotes } from "./useCalendarQueries";
import { useDayEvents } from "./useDayEvents";

interface CalendarDaySummaryProps {
	selectedKey: string;
	selectedDate: Date;
	today: Date;
	locale: string;
	/** From the month activity, so the row is right before the day's notes load. */
	hasDailyNoteActivity: boolean;
	weekNumber: number;
	onOpenWeeklyNote: (() => void) | null;
	onOpenDailyNote: () => void;
	onOpenNote: (path: string) => void;
}

/** Selected day at a glance: its daily note, its events and the other notes created or edited that day. */
export function CalendarDaySummary({
	selectedKey,
	selectedDate,
	today,
	locale,
	hasDailyNoteActivity,
	weekNumber,
	onOpenWeeklyNote,
	onOpenDailyNote,
	onOpenNote,
}: CalendarDaySummaryProps) {
	const { t } = useTranslation("shell");
	const { dailyNotesFolder } = useUILayoutContext();
	const { notes, isPending, errorMessage } = useCalendarDayNotes(selectedKey);
	// Without a daily notes folder there is no daily row, so a dated note stays in the list.
	const dailyNote = dailyNotesFolder
		? notes.find((note) => note.kinds.includes("daily"))
		: undefined;
	const dayEvents = useDayEvents(selectedDate, onOpenNote);
	const meetingNotePaths = new Set(Object.values(dayEvents.notePaths));
	const otherNotes = notes.filter((note) => note !== dailyNote && !meetingNotePaths.has(note.path));
	const hasDailyNote = dailyNote !== undefined || hasDailyNoteActivity;
	const dateLabel = new Intl.DateTimeFormat(locale, {
		weekday: "short",
		month: "short",
		day: "numeric",
	}).format(selectedDate);

	const isLoading = isPending || dayEvents.isPending;
	const hasContent =
		otherNotes.length > 0 ||
		dayEvents.events.length > 0 ||
		errorMessage !== null ||
		dayEvents.errorMessage !== null;
	const emptyMessage =
		dayEvents.access === "granted"
			? t("calendar.events.noEventsOrNotes")
			: t("calendar.noOtherNotes");
	const placeholder = isLoading ? t("calendar.loading") : hasContent ? null : emptyMessage;

	return (
		<section className="calendarSummary" aria-label={dateLabel}>
			<header className="calendarSummaryHeader">
				<span className="calendarSummaryDate">
					{isSameDay(selectedDate, today) ? t("calendar.today") : dateLabel}
				</span>
				{onOpenWeeklyNote ? (
					<button
						type="button"
						className="calendarSummaryWeek"
						title={t("calendar.openWeeklyNoteForWeek", { week: weekNumber })}
						onClick={onOpenWeeklyNote}
					>
						{t("calendar.weekNumber", { week: weekNumber })}
						<HugeiconsIcon icon={ArrowRight01Icon} size="var(--icon-xs)" />
					</button>
				) : null}
			</header>
			{dailyNotesFolder ? (
				<button
					type="button"
					className="calendarRow"
					data-kind={hasDailyNote ? "daily" : "create"}
					onClick={onOpenDailyNote}
				>
					<span className="calendarRowIcon" aria-hidden="true">
						<HugeiconsIcon
							icon={hasDailyNote ? Calendar03Icon : PlusSignIcon}
							size="var(--icon-xs)"
						/>
					</span>
					<span className="calendarRowText">
						{hasDailyNote ? (dailyNote?.title ?? selectedKey) : t("calendar.createDailyNote")}
					</span>
				</button>
			) : (
				<p
					className="calendarMessage calendarSummarySlot"
					title={t("calendar.dailyNotesNotConfigured")}
				>
					{t("calendar.dailyNotesNotConfigured")}
				</p>
			)}
			{/* A fixed number of rows (scrolling past that) so the card keeps its size from day to day. */}
			<div className="calendarSummaryNotes" data-events={dayEvents.enabled || undefined}>
				{dayEvents.access && dayEvents.access !== "granted" ? (
					<CalendarAccessNotice access={dayEvents.access} />
				) : null}
				{dayEvents.errorMessage ? (
					<p className="calendarMessage" role="alert">
						{t("calendar.events.loadFailed", { message: dayEvents.errorMessage })}
					</p>
				) : null}
				<ul className="calendarSummaryList">
					{dayEvents.events.map((event) => (
						<li key={event.key}>
							<CalendarEventRow
								event={event}
								notePath={dayEvents.notePaths[event.key]}
								day={selectedDate}
								onOpenNote={dayEvents.openNote}
							/>
						</li>
					))}
				</ul>
				{errorMessage ? (
					<p className="calendarMessage" role="alert">
						{t("calendar.loadFailed", { message: errorMessage })}
					</p>
				) : null}
				<ul className="calendarSummaryList">
					{otherNotes.map((note) => (
						<li key={note.path}>
							<button
								type="button"
								className="calendarRow"
								title={note.path}
								onClick={() => onOpenNote(note.path)}
							>
								<span className="calendarRowIcon" aria-hidden="true">
									<HugeiconsIcon icon={NoteIcon} size="var(--icon-xs)" />
								</span>
								<span className="calendarRowText">{note.title}</span>
							</button>
						</li>
					))}
				</ul>
				{placeholder ? <p className="calendarMessage">{placeholder}</p> : null}
			</div>
		</section>
	);
}
