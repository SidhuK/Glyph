import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSpace } from "../../contexts";
import { oldStatusUsageQueryOptions } from "../../hooks/useOldStatuses";
import { ChangeOldStatusesDialog } from "../status/ChangeOldStatusesDialog";
import { Button } from "../ui/shadcn/button";
import { SettingsRow, SettingsSection } from "./SettingsScaffold";

export function OldStatusesSettingsSection() {
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const { data: usage = [] } = useQuery(oldStatusUsageQueryOptions(spacePath));
	const [open, setOpen] = useState(false);
	const noteCount = new Set(usage.flatMap((status) => status.note_paths)).size;

	if (noteCount === 0 && !open) return null;

	return (
		<SettingsSection title={t("collections.oldStatuses.settingsSection")}>
			<SettingsRow
				label={t("collections.oldStatuses.title")}
				description={t("collections.oldStatuses.settingsDescription", { count: noteCount })}
				interactive={false}
			>
				<Button type="button" variant="secondary" size="sm" onClick={() => setOpen(true)}>
					{t("collections.oldStatuses.review")}
				</Button>
			</SettingsRow>
			<ChangeOldStatusesDialog open={open} onOpenChange={setOpen} />
		</SettingsSection>
	);
}
