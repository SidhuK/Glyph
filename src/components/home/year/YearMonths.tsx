import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { activityDateKey } from "../../app/activity/activityDays";
import { type DaySpan, inSpan, monthSpan } from "./daySpan";
import { columnStyle } from "./yearLayout";
import type { YearWeek } from "./yearModel";

const LABEL_WEEKS = 2;

interface YearMonthsProps {
	weeks: YearWeek[];
	span: DaySpan | null;
	onChoose: (span: DaySpan) => void;
}

export function YearMonths({ weeks, span, onChoose }: YearMonthsProps) {
	const { i18n } = useTranslation("shell");
	const monthName = useMemo(
		() => new Intl.DateTimeFormat(i18n.language, { month: "short" }),
		[i18n.language],
	);
	return (
		<div className="yearMonths">
			{weeks.map(({ key, monthStart }, index) =>
				monthStart && index <= weeks.length - LABEL_WEEKS ? (
					<button
						key={key}
						type="button"
						style={columnStyle(index)}
						data-on={span && inSpan(activityDateKey(monthStart), span) ? "true" : undefined}
						onClick={() => onChoose(monthSpan(monthStart))}
					>
						{monthName.format(monthStart)}
					</button>
				) : null,
			)}
		</div>
	);
}
