import { parseISO } from "date-fns";
import { AnimatePresence, m } from "motion/react";
import { useState } from "react";
import { landDatePick } from "@/lib/flight";
import { useTranslation } from "react-i18next";
import { TaskDatePicker } from "@/components/taskDatePicker/TaskDatePicker";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/shadcn/popover";
import { dueTone } from "../model/taskDates";
import { useDueLabel } from "../row/TaskDateChip";
import { QuickAddChipRemove } from "./QuickAddChipRemove";
import { useQuickAddChipMotion } from "./useQuickAddChipMotion";

function CalendarDayIcon({ day }: { day: number | null }) {
	return (
		<svg className="tasksQuickAddCalendarIcon" viewBox="0 0 16 16" aria-hidden="true">
			<rect x="1.75" y="2.75" width="12.5" height="11.5" rx="2.5" />
			<path d="M1.75 6.25h12.5" />
			{day === null ? (
				<path d="M5 1.25v2.5M11 1.25v2.5" />
			) : (
				<text x="8" y="12.6" textAnchor="middle">
					{day}
				</text>
			)}
		</svg>
	);
}

export function QuickAddDateChip({
	today,
	due,
	onChange,
}: {
	today: string;
	due: string | null;
	onChange: (due: string | null) => void;
}) {
	const { t } = useTranslation("shell");
	const dueLabel = useDueLabel(today);
	const [open, setOpen] = useState(false);
	const chipMotion = useQuickAddChipMotion();
	const label = due ? dueLabel(due) : t("tasks.quickAdd.date");
	const choose = (next: string | null) => {
		setOpen(false);
		onChange(next);
	};
	return (
		<m.span
			layout="position"
			transition={chipMotion.transition}
			className="tasksQuickAddChip"
			data-tone={due ? dueTone(due, today) : undefined}
		>
			<Popover open={open} onOpenChange={setOpen}>
				<PopoverTrigger
					render={
						<button
							type="button"
							className="tasksQuickAddChipButton"
							aria-label={t("tasks.properties.dueLabel", { value: label })}
						/>
					}
				>
					<CalendarDayIcon day={due ? parseISO(due).getDate() : null} />
					<AnimatePresence initial={false} mode="popLayout">
						<m.span key={label} ref={landDatePick} {...chipMotion} layout={false}>
							{label}
						</m.span>
					</AnimatePresence>
				</PopoverTrigger>
				<PopoverContent align="start" sideOffset={6} className="tasksPopover">
					<TaskDatePicker
						value={due}
						onSelect={choose}
						onRemove={due ? () => choose(null) : undefined}
					/>
				</PopoverContent>
			</Popover>
			{due ? <QuickAddChipRemove label={label} onRemove={() => onChange(null)} /> : null}
		</m.span>
	);
}
