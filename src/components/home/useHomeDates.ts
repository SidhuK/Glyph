import { differenceInCalendarDays, isSameYear } from "date-fns";
import { useCallback, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useDateDisplayFormat } from "../../contexts";
import { formatDisplayDate, parseDisplayDateInput } from "../../lib/dateDisplayFormat";
import { basename, displayNameFromPath, isExcalidrawPath, isMarkdownPath } from "../../utils/path";
import { type DatedPath, noteTime } from "./homeModel";

const DAY_NAME = /^\d{4}-\d{2}-\d{2}$/;
const MINUTE_MS = 60_000;

function dateFormatter(language: string, options: Intl.DateTimeFormatOptions) {
	const formatter = new Intl.DateTimeFormat(language, options);
	return (date: Date) => formatter.format(date);
}

export function useHomeDates(now: Date, today: Date) {
	const { t, i18n } = useTranslation("shell");
	const displayFormat = useDateDisplayFormat();
	const labels = useMemo(
		() => ({
			weekday: dateFormatter(i18n.language, { weekday: "long" }),
			longDay: dateFormatter(i18n.language, { month: "long", day: "numeric" }),
			shortDay: dateFormatter(i18n.language, { month: "short", day: "numeric" }),
			dailyNote: dateFormatter(i18n.language, { weekday: "long", month: "short", day: "numeric" }),
			fullDate:
				displayFormat === "friendly"
					? dateFormatter(i18n.language, { year: "numeric", month: "short", day: "numeric" })
					: (date: Date) => formatDisplayDate(date, displayFormat),
		}),
		[displayFormat, i18n.language],
	);
	const titleOf = useCallback(
		(path: string) => {
			if (!isMarkdownPath(path)) {
				return isExcalidrawPath(path) ? displayNameFromPath(path) : basename(path);
			}
			const name = displayNameFromPath(path);
			const day = DAY_NAME.test(name) ? parseDisplayDateInput(name) : null;
			if (!day) return name;
			return isSameYear(day, today) ? labels.dailyNote(day) : labels.fullDate(day);
		},
		[labels, today],
	);
	const ageOf = (note: DatedPath) => {
		const time = noteTime(note);
		if (!time) return "";
		const minutes = Math.floor((now.getTime() - time) / MINUTE_MS);
		if (minutes < 1) return t("home.justNow");
		if (minutes < 60) return t("home.minutesAgo", { count: minutes });
		const date = new Date(time);
		const daysAgo = differenceInCalendarDays(now, date);
		if (daysAgo === 0) return t("home.hoursAgo", { count: Math.floor(minutes / 60) });
		if (daysAgo === 1) return t("home.yesterday");
		if (daysAgo < 7) return labels.weekday(date);
		return isSameYear(date, now) ? labels.shortDay(date) : labels.fullDate(date);
	};
	return { weekday: labels.weekday(today), longDay: labels.longDay(today), titleOf, ageOf };
}

export type HomeDates = ReturnType<typeof useHomeDates>;
