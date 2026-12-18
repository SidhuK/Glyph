import { AnimatePresence, m } from "motion/react";
import { useTranslation } from "react-i18next";
import { DatabasePriorityBars } from "@/components/status/DatabasePriorityBars";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuItemCheck,
	DropdownMenuTrigger,
} from "@/components/ui/shadcn/dropdown-menu";
import type { TaskPriority } from "@/lib/tauri";
import { PRIORITY_MENU_VALUES, priorityLabelKey, priorityLevel } from "../model/taskPriority";
import { TaskPriorityIcon } from "../row/TaskPriorityIcon";
import { QuickAddChipRemove } from "./QuickAddChipRemove";
import { useQuickAddChipMotion } from "./useQuickAddChipMotion";

export function QuickAddPriorityChip({
	priority,
	onChange,
}: {
	priority: TaskPriority | null;
	onChange: (priority: TaskPriority | null) => void;
}) {
	const { t } = useTranslation("shell");
	const level = priorityLevel(priority);
	const label = t(priorityLabelKey(priority));
	const chipMotion = useQuickAddChipMotion();
	return (
		<m.span
			layout="position"
			transition={chipMotion.transition}
			className="tasksQuickAddChip"
			data-icon-only={level ? undefined : "true"}
		>
			<DropdownMenu>
				<DropdownMenuTrigger
					render={
						<button
							type="button"
							className="tasksQuickAddChipButton"
							title={level ? undefined : t("tasks.properties.priority")}
							aria-label={t("tasks.properties.priorityLabel", { value: label })}
						/>
					}
				>
					{level ? (
						<>
							<TaskPriorityIcon priority={priority} />
							<AnimatePresence initial={false} mode="popLayout">
								<m.span key={label} {...chipMotion} layout={false}>
									{label}
								</m.span>
							</AnimatePresence>
						</>
					) : (
						<span className="tasksPriorityIcon">
							<DatabasePriorityBars value={null} />
						</span>
					)}
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" sideOffset={6}>
					{PRIORITY_MENU_VALUES.map((value) => (
						<DropdownMenuItem key={value ?? "none"} onClick={() => onChange(value)}>
							<TaskPriorityIcon priority={value} />
							<span className="glyphMenuItemLabel">{t(priorityLabelKey(value))}</span>
							{priorityLevel(value) === level ? <DropdownMenuItemCheck /> : null}
						</DropdownMenuItem>
					))}
				</DropdownMenuContent>
			</DropdownMenu>
			{level ? <QuickAddChipRemove label={label} onRemove={() => onChange(null)} /> : null}
		</m.span>
	);
}
