import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSpace } from "../../contexts";
import { oldStatusUsageQueryOptions, useReplaceOldStatuses } from "../../hooks/useOldStatuses";
import { statusPropertyColorsQueryOptions } from "../../hooks/useStatusPropertyColors";
import { extractErrorMessage } from "../../lib/errorUtils";
import { OLD_STATUS_REPLACEMENTS } from "../../lib/statusProperties";
import { Button } from "../ui/shadcn/button";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "../ui/shadcn/dialog";
import { KEEP_STATUS, OldStatusRow } from "./OldStatusRow";

interface ChangeOldStatusesDialogProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
}

function ChangeOldStatusesForm({ onClose }: { onClose: () => void }) {
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const usage = useQuery(oldStatusUsageQueryOptions(spacePath));
	const { data: colors } = useQuery(statusPropertyColorsQueryOptions(spacePath));
	const replace = useReplaceOldStatuses();
	const [choices, setChoices] = useState<Record<string, string>>({});

	const rows = (usage.data ?? []).map((status) => ({
		...status,
		choice:
			choices[status.status_id] ?? OLD_STATUS_REPLACEMENTS.get(status.status_id) ?? KEEP_STATUS,
	}));
	const replacing = rows.filter((row) => row.choice !== KEEP_STATUS);
	const paths = [...new Set(replacing.flatMap((row) => row.note_paths))];
	const excludingViews = [...new Set(replacing.flatMap((row) => row.excluding_views))];

	const submit = () => {
		if (!spacePath) return;
		replace.mutate(
			{
				replacements: Object.fromEntries(replacing.map((row) => [row.status_id, row.choice])),
				paths,
				expectedSpace: spacePath,
			},
			{ onSuccess: onClose },
		);
	};

	return (
		<>
			{usage.error ? (
				<p className="oldStatusesError" role="alert">
					{extractErrorMessage(usage.error)}
				</p>
			) : null}
			<div>
				{rows.map((row) => (
					<OldStatusRow
						key={row.status_id}
						statusId={row.status_id}
						noteCount={row.note_paths.length}
						choice={row.choice}
						colors={colors}
						disabled={replace.isPending}
						onChoose={(choice) =>
							setChoices((current) => ({ ...current, [row.status_id]: choice }))
						}
					/>
				))}
			</div>
			{excludingViews.length > 0 ? (
				<div className="oldStatusesMessage">
					{t("collections.oldStatuses.keptFilters")}
					<ul className="oldStatusesViews">
						{excludingViews.map((view) => (
							<li key={view}>{view}</li>
						))}
					</ul>
				</div>
			) : null}
			<DialogFooter>
				<Button type="button" variant="ghost" size="sm" onClick={onClose}>
					{t("collections.creator.cancel")}
				</Button>
				<Button
					type="button"
					size="sm"
					disabled={paths.length === 0 || replace.isPending}
					onClick={submit}
				>
					{replace.isPending
						? t("collections.oldStatuses.changing")
						: t("collections.oldStatuses.change", { count: paths.length })}
				</Button>
			</DialogFooter>
		</>
	);
}

export function ChangeOldStatusesDialog({ open, onOpenChange }: ChangeOldStatusesDialogProps) {
	const { t } = useTranslation("shell");
	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			<DialogContent className="extractToNoteDialog">
				<DialogHeader className="oldStatusesHeader">
					<DialogTitle>{t("collections.oldStatuses.title")}</DialogTitle>
					<DialogDescription>{t("collections.oldStatuses.description")}</DialogDescription>
				</DialogHeader>
				<ChangeOldStatusesForm onClose={() => onOpenChange(false)} />
			</DialogContent>
		</Dialog>
	);
}
