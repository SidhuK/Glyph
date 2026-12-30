import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useSpace, useUILayoutContext } from "../../../contexts";
import {
	appleCalendarAccessQueryOptions,
	appleCalendarSettingsQueryOptions,
	setAppleCalendarEnabled,
	updateAppleCalendarSettings,
} from "../../../lib/appleCalendar";
import { extractErrorMessage } from "../../../lib/errorUtils";
import {
	type AppleCalendarSettings,
	DEFAULT_APPLE_CALENDAR_SETTINGS,
	DEFAULT_MEETING_NOTES_FOLDER,
} from "../../../lib/settings/appleCalendar";
import { CalendarAccessNotice } from "../../app/calendar/CalendarAccessNotice";
import { SettingsFolderPicker } from "../SettingsFolderPicker";
import { SettingsRow, SettingsSection, SettingsToggle } from "../SettingsScaffold";
import { requireSpacePath, selectFolderRelativeToSpace } from "../spaceFolderSelection";
import { AppleCalendarRows } from "./AppleCalendarRows";
import { MeetingNoteTemplateRow } from "./MeetingNoteTemplateRow";

export function MeetingNotesSettingsSection() {
	const { t } = useTranslation("settings.general");
	const { spacePath } = useSpace();
	const { setSidebarCalendar } = useUILayoutContext();
	const settingsQuery = useQuery(appleCalendarSettingsQueryOptions(spacePath));
	const settings = settingsQuery.data ?? DEFAULT_APPLE_CALENDAR_SETTINGS;
	const accessQuery = useQuery({
		...appleCalendarAccessQueryOptions(),
		enabled: settings.enabled,
	});
	const access = settings.enabled ? accessQuery.data : undefined;
	const setEnabled = useMutation({
		mutationFn: async (enabled: boolean) => {
			if (enabled) await setSidebarCalendar({ showDaySummary: true });
			await setAppleCalendarEnabled(requireSpacePath(spacePath), enabled);
		},
	});
	const update = useMutation({
		mutationFn: (change: (current: AppleCalendarSettings) => AppleCalendarSettings) =>
			updateAppleCalendarSettings(requireSpacePath(spacePath), change),
	});
	const browseFolder = useMutation({
		mutationFn: async () => {
			const selection = await selectFolderRelativeToSpace();
			if (!selection) return;
			await updateAppleCalendarSettings(selection.spacePath, (current) => ({
				...current,
				notesFolder: selection.relativePath,
			}));
		},
	});
	const error = settingsQuery.error ?? accessQuery.error ?? setEnabled.error ?? update.error;

	return (
		<SettingsSection title={t("meetingNotes.sectionTitle")}>
			<SettingsRow
				searchId="space-apple-calendar-events"
				label={t("meetingNotes.events.label")}
				description={t("meetingNotes.events.description")}
			>
				<SettingsToggle
					checked={settings.enabled}
					ariaLabel={t("meetingNotes.events.label")}
					disabled={!settingsQuery.isSuccess || setEnabled.isPending}
					onCheckedChange={(enabled) => setEnabled.mutate(enabled)}
				/>
			</SettingsRow>
			{access && access !== "granted" ? <CalendarAccessNotice access={access} /> : null}
			{access === "granted" ? (
				<>
					<SettingsRow
						searchId="space-apple-calendar-all-day"
						label={t("meetingNotes.allDay.label")}
						description={t("meetingNotes.allDay.description")}
					>
						<SettingsToggle
							checked={settings.showAllDayEvents}
							ariaLabel={t("meetingNotes.allDay.label")}
							onCheckedChange={(showAllDayEvents) =>
								update.mutate((current) => ({ ...current, showAllDayEvents }))
							}
						/>
					</SettingsRow>
					<AppleCalendarRows
						hiddenCalendarIds={settings.hiddenCalendarIds}
						onVisibilityChange={(id, visible) =>
							update.mutate((current) => {
								const others = current.hiddenCalendarIds.filter((hiddenId) => hiddenId !== id);
								return { ...current, hiddenCalendarIds: visible ? others : [...others, id] };
							})
						}
					/>
				</>
			) : null}
			<SettingsRow
				searchId="space-meeting-notes-folder"
				label={t("meetingNotes.folder.label")}
				description={t("meetingNotes.folder.description")}
				stacked
				interactive={false}
			>
				<SettingsFolderPicker
					path={settings.notesFolder || "/"}
					browseLabel={t("meetingNotes.folder.browse")}
					clearLabel={t("meetingNotes.folder.reset")}
					clearText={t("folderPicker.reset")}
					onBrowse={() => browseFolder.mutate()}
					onClear={
						settings.notesFolder !== DEFAULT_MEETING_NOTES_FOLDER
							? () =>
									update.mutate((current) => ({
										...current,
										notesFolder: DEFAULT_MEETING_NOTES_FOLDER,
									}))
							: undefined
					}
					error={browseFolder.error ? extractErrorMessage(browseFolder.error) : null}
				/>
			</SettingsRow>
			<MeetingNoteTemplateRow
				template={settings.notesTemplate}
				onChange={(notesTemplate) => update.mutate((current) => ({ ...current, notesTemplate }))}
			/>
			{error ? (
				<p className="settingsError" role="alert">
					{extractErrorMessage(error)}
				</p>
			) : null}
		</SettingsSection>
	);
}
