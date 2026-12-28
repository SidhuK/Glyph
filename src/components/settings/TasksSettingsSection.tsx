import { Cancel01Icon, Folder01Icon } from "@hugeicons/core-free-icons";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useSpace } from "../../contexts";
import { extractErrorMessage } from "../../lib/errorUtils";
import {
	tasksExcludedFoldersQueryOptions,
	updateTasksExcludedFolders,
} from "../../lib/tasksExcludedFolders";
import { HugeiconsIcon } from "../HugeiconsIcon";
import { toggledValue } from "../tasks/filters/taskFilterKinds";
import { FolderFilterEditor } from "../tasks/filters/TaskFilterListEditors";
import { Button } from "../ui/shadcn/button";
import { Popover, PopoverContent, PopoverTrigger } from "../ui/shadcn/popover";
import { SettingsRow, SettingsSection } from "./SettingsScaffold";
import { requireSpacePath } from "./spaceFolderSelection";

const NO_FOLDERS: readonly string[] = [];

export function TasksSettingsSection() {
	const { t } = useTranslation("settings.general");
	const { spacePath } = useSpace();
	const excluded = useQuery(tasksExcludedFoldersQueryOptions(spacePath));
	const updateFolders = useMutation({
		mutationFn: (update: (current: string[]) => string[]) =>
			updateTasksExcludedFolders(requireSpacePath(spacePath), update),
	});
	const folders = excluded.data ?? NO_FOLDERS;
	const error = updateFolders.error ?? excluded.error;

	return (
		<SettingsSection title={t("tasks.sectionTitle")}>
			<SettingsRow
				searchId="space-tasks-excluded-folders"
				label={t("tasks.excludedFolders.label")}
				description={t("tasks.excludedFolders.description")}
				interactive={false}
			>
				<Popover>
					<PopoverTrigger
						render={
							<Button type="button" variant="secondary" size="sm" disabled={!excluded.isSuccess} />
						}
					>
						{t("tasks.excludedFolders.add")}
					</PopoverTrigger>
					<PopoverContent align="end" sideOffset={6} className="tasksPopover">
						<FolderFilterEditor
							selected={folders}
							onToggle={(path) => updateFolders.mutate((current) => toggledValue(current, path))}
							hideNested
						/>
					</PopoverContent>
				</Popover>
			</SettingsRow>
			{folders.map((folder) => {
				const removeLabel = t("tasks.excludedFolders.remove", { folder });
				return (
					<SettingsRow
						key={folder}
						className="settingsExcludedFolderRow"
						title={folder}
						label={
							<span className="settingsExcludedFolderLabel">
								<HugeiconsIcon icon={Folder01Icon} size="var(--icon-md)" aria-hidden="true" />
								<span title={folder}>{folder}</span>
							</span>
						}
						interactive={false}
					>
						<Button
							type="button"
							variant="ghost"
							size="icon-sm"
							aria-label={removeLabel}
							title={removeLabel}
							onClick={() =>
								updateFolders.mutate((current) => current.filter((path) => path !== folder))
							}
						>
							<HugeiconsIcon icon={Cancel01Icon} size="var(--icon-sm)" />
						</Button>
					</SettingsRow>
				);
			})}
			{error ? (
				<p className="settingsError" role="alert">
					{extractErrorMessage(error)}
				</p>
			) : null}
		</SettingsSection>
	);
}
