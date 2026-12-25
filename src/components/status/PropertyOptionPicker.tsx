import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { priorityColorKey, priorityOptionsWithCustomValues } from "../../lib/priorityProperties";
import {
	OLD_STATUS_REPLACEMENTS,
	statusColorKey,
	statusOptionsWithCustomValues,
} from "../../lib/statusProperties";
import type { EditorTextColor } from "../editor/textColors";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuItemCheck,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "../ui/shadcn/dropdown-menu";
import { PriorityPropertyPill } from "./PriorityPropertyPill";
import { StatusIcon } from "./StatusIcon";
import { StatusPropertyPill } from "./StatusPropertyPill";

interface PropertyPickerBaseProps {
	value: string;
	valueOptions?: readonly string[];
	triggerClassName: string;
	triggerTitle?: string;
	triggerAriaLabel?: string;
	onTriggerFocus?: () => void;
	onTriggerClick?: () => void;
	stopTriggerClickPropagation?: boolean;
	onChange: (value: string) => void | Promise<void>;
	onError?: (error: unknown) => void;
}

interface StatusPropertyPickerProps extends PropertyPickerBaseProps {
	kind: "status";
	colors?: Record<string, EditorTextColor>;
	onChangeOldStatuses?: () => void;
}

interface PriorityPropertyPickerProps extends PropertyPickerBaseProps {
	kind: "priority";
}

export type PropertyOptionPickerProps = StatusPropertyPickerProps | PriorityPropertyPickerProps;

function handleTriggerClick(
	event: MouseEvent<HTMLButtonElement>,
	onClick: (() => void) | undefined,
	stopPropagation: boolean | undefined,
): void {
	onClick?.();
	if (stopPropagation) event.stopPropagation();
}

export function PropertyOptionPicker(props: PropertyOptionPickerProps) {
	const { t } = useTranslation("shell");
	const values = [props.value, ...(props.valueOptions ?? [])];
	const isStatus = props.kind === "status";
	const selectedId = isStatus ? statusColorKey(props.value) : priorityColorKey(props.value);
	const options = isStatus
		? statusOptionsWithCustomValues(values)
		: priorityOptionsWithCustomValues(values);

	const selectValue = async (value: string) => {
		try {
			await props.onChange(value);
		} catch (error) {
			props.onError?.(error);
		}
	};

	return (
		<DropdownMenu>
			<DropdownMenuTrigger
				render={
					<button
						type="button"
						className={props.triggerClassName}
						title={props.triggerTitle}
						aria-label={props.triggerAriaLabel}
						onFocus={props.onTriggerFocus}
						onClick={(event) =>
							handleTriggerClick(event, props.onTriggerClick, props.stopTriggerClickPropagation)
						}
					/>
				}
			>
				{isStatus ? (
					props.value.trim() ? (
						<StatusPropertyPill value={props.value} colors={props.colors} />
					) : (
						<span className="propertyValueText is-unset">
							<StatusIcon value={null} className="propertyValueTextIcon" />
							<span>{t("collections.setStatus")}</span>
						</span>
					)
				) : (
					<PriorityPropertyPill value={props.value || "no"} />
				)}
			</DropdownMenuTrigger>
			<DropdownMenuContent align="start" sideOffset={6}>
				<div className="notePropertyStatusOptions">
					{options.map((option) => (
						<DropdownMenuItem
							key={option.id}
							className="notePropertyStatusOption"
							onClick={() => void selectValue(option.label)}
						>
							{isStatus ? (
								<StatusPropertyPill value={option.label} colors={props.colors} />
							) : (
								<PriorityPropertyPill value={option.label} />
							)}
							{(isStatus ? statusColorKey(option.label) : priorityColorKey(option.label)) ===
							selectedId ? (
								<DropdownMenuItemCheck />
							) : null}
						</DropdownMenuItem>
					))}
				</div>
				{isStatus && props.onChangeOldStatuses && OLD_STATUS_REPLACEMENTS.has(selectedId ?? "") ? (
					<>
						<DropdownMenuSeparator />
						<DropdownMenuItem onClick={props.onChangeOldStatuses}>
							{t("collections.oldStatuses.menuItem")}
						</DropdownMenuItem>
					</>
				) : null}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
