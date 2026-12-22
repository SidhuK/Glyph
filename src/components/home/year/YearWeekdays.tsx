import type { Day } from "date-fns";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { weekdayLabels } from "../../app/calendar/monthGrid";
import { rowStyle } from "./yearLayout";

const LABELED_WEEKDAYS = new Set([1, 3, 5]);

export function YearWeekdays({ weekStartsOn }: { weekStartsOn: Day }) {
	const { i18n } = useTranslation("shell");
	const weekdays = useMemo(
		() => weekdayLabels(i18n.language, weekStartsOn),
		[i18n.language, weekStartsOn],
	);
	return weekdays.map(({ long, short }, row) =>
		LABELED_WEEKDAYS.has((weekStartsOn + row) % 7) ? (
			<span key={long} className="yearWeekday" style={rowStyle(row)} aria-hidden="true">
				{short}
			</span>
		) : null,
	);
}
