import { NoteIcon, UnavailableIcon } from "@hugeicons/core-free-icons";
import { skipToken, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useSpace, useUILayoutContext } from "../../../contexts";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { listTemplates } from "../../../lib/templates";
import { SettingsRow } from "../SettingsScaffold";
import { SettingsSelect } from "../SettingsSelect";
import { toDisplayPath } from "../TemplatesSettingsPane";
import { SelectIcon } from "../../ui/shadcn/select";

interface MeetingNoteTemplateRowProps {
	template: string | null;
	onChange: (template: string | null) => void;
}

const EVENT_VARIABLES = "{{event_time}}, {{event_attendees}}, {{event_location}}, {{event_notes}}";

export function MeetingNoteTemplateRow({ template, onChange }: MeetingNoteTemplateRowProps) {
	const { t } = useTranslation("settings.general");
	const { spacePath } = useSpace();
	const { templateFolder } = useUILayoutContext();
	const templates = useQuery({
		queryKey: ["settings", "meeting-note-templates", spacePath, templateFolder] as const,
		queryFn: spacePath && templateFolder !== null ? () => listTemplates(templateFolder) : skipToken,
	});
	const paths = new Set(templates.data?.map((entry) => entry.relPath));
	if (template) paths.add(template);
	const options = [
		{ value: "", label: t("templates.none"), icon: <SelectIcon icon={UnavailableIcon} /> },
		...[...paths].map((path) => ({
			value: path,
			label: toDisplayPath(path, templateFolder),
			icon: <SelectIcon icon={NoteIcon} />,
		})),
	];

	return (
		<>
			<SettingsRow
				searchId="space-meeting-notes-template"
				label={t("meetingNotes.template.label")}
				description={
					templateFolder === null
						? t("meetingNotes.template.needsFolder")
						: t("meetingNotes.template.description", { variables: EVENT_VARIABLES })
				}
			>
				<SettingsSelect
					aria-label={t("meetingNotes.template.label")}
					value={template ?? ""}
					options={options}
					disabled={paths.size === 0}
					onValueChange={(value) => onChange(value || null)}
				/>
			</SettingsRow>
			{templates.error ? (
				<p className="settingsError" role="alert">
					{extractErrorMessage(templates.error)}
				</p>
			) : null}
		</>
	);
}
