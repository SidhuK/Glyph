import { memo } from "react";
import { useTranslation } from "react-i18next";
import { type DaySpan, inSpan } from "./daySpan";
import { columnStyle, rowStyle } from "./yearLayout";
import type { YearWeek } from "./yearModel";

interface YearWeekColumnProps {
	week: YearWeek;
	column: number;
	picked: DaySpan | null;
	todayKey: string;
	tabStop: string;
	formatDate: (date: Date) => string;
}

export const YearWeekColumn = memo(function YearWeekColumn({
	week,
	column,
	picked,
	todayKey,
	tabStop,
	formatDate,
}: YearWeekColumnProps) {
	const { t } = useTranslation("shell");
	const isPicked = (dateKey: string) => picked !== null && inSpan(dateKey, picked);
	return (
		<div role="row" className="yearWeek" style={columnStyle(column)}>
			<span
				className="yearCell yearWeekCell"
				data-level={week.level}
				data-on={week.days.some((day) => day && isPicked(day.dateKey)) ? "true" : undefined}
				aria-hidden="true"
			/>
			{week.days.map((day, row) =>
				day ? (
					<div
						key={day.dateKey}
						role="gridcell"
						className="yearCell yearDay"
						style={rowStyle(row)}
						data-date={day.dateKey}
						data-level={day.level}
						aria-colindex={row + 1}
						aria-selected={isPicked(day.dateKey)}
						aria-current={day.dateKey === todayKey ? "date" : undefined}
						aria-label={t("activity.daySummary", {
							count: day.count,
							date: formatDate(day.date),
						})}
						tabIndex={day.dateKey === tabStop ? 0 : -1}
					/>
				) : null,
			)}
		</div>
	);
});
