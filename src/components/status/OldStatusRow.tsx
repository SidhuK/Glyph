import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { ArrowRight02Icon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";
import { statusOptionsWithCustomValues, statusTextStyle } from "../../lib/statusProperties";
import type { EditorTextColor } from "../editor/textColors";
import { Select } from "../ui/shadcn/select";
import { StatusIcon } from "./StatusIcon";
import { StatusPropertyPill } from "./StatusPropertyPill";
import { statusDisplayLabel } from "./propertyOptionLabels";

export const KEEP_STATUS = "keep";

interface OldStatusRowProps {
	statusId: string;
	noteCount: number;
	choice: string;
	colors?: Record<string, EditorTextColor>;
	disabled: boolean;
	onChoose: (choice: string) => void;
}

export function OldStatusRow({
	statusId,
	noteCount,
	choice,
	colors,
	disabled,
	onChoose,
}: OldStatusRowProps) {
	const { t } = useTranslation("shell");
	const options = [
		...statusOptionsWithCustomValues([]).map((option) => ({
			value: option.label,
			label: statusDisplayLabel(option.label, t),
			icon: (
				<span className="oldStatusOptionIcon" style={statusTextStyle(option.label, colors)}>
					<StatusIcon value={option.label} />
				</span>
			),
		})),
		{ value: KEEP_STATUS, label: t("collections.oldStatuses.keep") },
	];
	return (
		<div className="oldStatusRow">
			<StatusPropertyPill value={statusId} colors={colors} />
			<span className="oldStatusCount">
				{t("collections.oldStatuses.noteCount", { count: noteCount })}
			</span>
			<HugeiconsIcon
				icon={ArrowRight02Icon}
				size="var(--icon-sm)"
				className="oldStatusArrow"
				aria-hidden="true"
			/>
			<Select
				value={choice}
				options={options}
				onValueChange={onChoose}
				disabled={disabled}
				className="oldStatusSelect"
				aria-label={t("collections.oldStatuses.becomes", {
					status: statusDisplayLabel(statusId, t),
				})}
			/>
		</div>
	);
}
