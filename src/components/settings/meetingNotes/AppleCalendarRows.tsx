import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { invoke } from "../../../lib/tauri";
import { SettingsRow, SettingsToggle } from "../SettingsScaffold";

interface AppleCalendarRowsProps {
	hiddenCalendarIds: readonly string[];
	onVisibilityChange: (calendarId: string, visible: boolean) => void;
}

export function AppleCalendarRows({
	hiddenCalendarIds,
	onVisibilityChange,
}: AppleCalendarRowsProps) {
	const { t } = useTranslation("settings.general");
	const calendars = useQuery({
		queryKey: ["apple-calendar", "calendars"] as const,
		queryFn: () => invoke("apple_calendar_list"),
	});

	return (
		<>
			<SettingsRow
				searchId="space-apple-calendar-calendars"
				label={t("meetingNotes.calendars.label")}
				description={t("meetingNotes.calendars.description")}
				interactive={false}
			>
				{null}
			</SettingsRow>
			{calendars.error ? (
				<p className="settingsError" role="alert">
					{extractErrorMessage(calendars.error)}
				</p>
			) : null}
			{calendars.data?.map((calendar) => (
				<SettingsRow
					key={calendar.id}
					className="settingsAppleCalendarRow"
					title={calendar.title}
					label={
						<span className="settingsAppleCalendarLabel">
							<span
								className="settingsAppleCalendarDot"
								style={{ background: calendar.color ?? "var(--text-tertiary)" }}
								aria-hidden="true"
							/>
							<span>{calendar.title}</span>
							<span className="settingsAppleCalendarAccount">{calendar.account}</span>
						</span>
					}
				>
					<SettingsToggle
						checked={!hiddenCalendarIds.includes(calendar.id)}
						ariaLabel={t("meetingNotes.calendars.show", { calendar: calendar.title })}
						onCheckedChange={(visible) => onVisibilityChange(calendar.id, visible)}
					/>
				</SettingsRow>
			))}
		</>
	);
}
