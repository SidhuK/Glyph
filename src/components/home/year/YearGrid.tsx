import { type Day, parseISO } from "date-fns";
import { type FocusEvent, type KeyboardEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import { ActivityHeatmapDayPreview } from "../../app/activity/ActivityHeatmapDayPreview";
import { type ActivityDay, activityDateKey } from "../../app/activity/activityDays";
import { useActivityDateLabel } from "../../app/activity/useActivityDateLabel";
import { dateForNavigationKey } from "../../app/calendar/monthGrid";
import { Popover, PopoverContent } from "../../ui/shadcn/popover";
import { YearMonths } from "./YearMonths";
import { YearWeekColumn } from "./YearWeekColumn";
import { YearWeekdays } from "./YearWeekdays";
import { type DaySpan, inSpan, isSameSpan, isSingleDay, spanBetween } from "./daySpan";
import { dayCellOf, useDayDrag } from "./useDayDrag";
import { type YearWeek, shownSpan } from "./yearModel";

const CALENDAR_KEYS: Record<string, string> = {
	ArrowLeft: "ArrowUp",
	ArrowRight: "ArrowDown",
	ArrowUp: "ArrowLeft",
	ArrowDown: "ArrowRight",
};

interface YearGridProps {
	weeks: YearWeek[];
	days: Map<string, ActivityDay>;
	today: Date;
	weekStartsOn: Day;
	open: boolean;
	span: DaySpan | null;
	draft: DaySpan | null;
	onDraft: (span: DaySpan | null) => void;
	onSpan: (span: DaySpan | null) => void;
}

export function YearGrid({
	weeks,
	days,
	today,
	weekStartsOn,
	open,
	span,
	draft,
	onDraft,
	onSpan,
}: YearGridProps) {
	const { t } = useTranslation("shell");
	const formatDate = useActivityDateLabel();
	const [hovered, setHovered] = useState<HTMLElement | null>(null);
	const [focusedKey, setFocusedKey] = useState<string | null>(null);
	const choose = (next: DaySpan) => {
		if (span && isSameSpan(span, next)) onSpan(null);
		else if (!isSingleDay(next) || days.has(next.from)) onSpan(next);
	};
	const { isDragging, dragHandlers } = useDayDrag(onDraft, choose);
	const shown = shownSpan(weeks);
	const todayKey = activityDateKey(today);
	const tabStop =
		[focusedKey, span?.from, todayKey].find((key) => key && inSpan(key, shown)) ?? shown.to;
	const picked = draft ?? span;
	const preview = open && !isDragging ? days.get(hovered?.dataset.date ?? "") : undefined;

	const handleKeyDown = (event: KeyboardEvent<HTMLElement>) => {
		const dateKey = dayCellOf(event.target)?.dataset.date;
		if (!dateKey) return;
		if (event.key === "Enter" || event.key === " ") {
			event.preventDefault();
			choose(spanBetween(dateKey, dateKey));
			return;
		}
		const key = CALENDAR_KEYS[event.key] ?? event.key;
		const next = dateForNavigationKey(key, parseISO(dateKey), weekStartsOn);
		if (!next) return;
		event.preventDefault();
		const cell = event.currentTarget.querySelector(`[data-date="${activityDateKey(next)}"]`);
		if (cell instanceof HTMLElement) cell.focus({ preventScroll: true });
	};
	const handleFocus = (event: FocusEvent<HTMLElement>) => {
		const cell = dayCellOf(event.target);
		setHovered(cell);
		setFocusedKey(cell?.dataset.date ?? null);
	};

	return (
		<Popover open={preview !== undefined} onOpenChange={(_, details) => details.cancel()}>
			<div className="yearGrid" inert={!open}>
				<YearMonths weeks={weeks} span={span} onChoose={choose} />
				<div
					role="grid"
					aria-label={t("home.year.grid")}
					aria-multiselectable="true"
					className="yearWeeks"
					data-picking={picked ? "true" : undefined}
					{...dragHandlers}
					onKeyDown={handleKeyDown}
					onPointerOver={(event) => {
						const cell = dayCellOf(event.target);
						if (cell) setHovered(cell);
					}}
					onPointerLeave={() => setHovered(null)}
					onFocus={handleFocus}
					onBlur={() => setHovered(null)}
				>
					<YearWeekdays weekStartsOn={weekStartsOn} />
					{weeks.map((week, column) => (
						<YearWeekColumn
							key={week.key}
							week={week}
							column={column}
							picked={picked}
							todayKey={todayKey}
							tabStop={tabStop}
							formatDate={formatDate}
						/>
					))}
				</div>
			</div>
			{preview && hovered ? (
				<PopoverContent
					anchor={hovered}
					side="top"
					sideOffset={8}
					collisionPadding={12}
					className="activityHeatmapPreview"
					initialFocus={false}
					finalFocus={false}
				>
					<ActivityHeatmapDayPreview day={preview} dateLabel={formatDate(preview.date)} />
				</PopoverContent>
			) : null}
		</Popover>
	);
}
