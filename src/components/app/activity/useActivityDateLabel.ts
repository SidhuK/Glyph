import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useDateDisplayFormat } from "../../../contexts";
import { formatDisplayDate } from "../../../lib/dateDisplayFormat";

export function useActivityDateLabel(): (date: Date) => string {
	const { i18n } = useTranslation("shell");
	const dateDisplayFormat = useDateDisplayFormat();
	return useMemo(() => {
		if (dateDisplayFormat !== "friendly") {
			return (date: Date) => formatDisplayDate(date, dateDisplayFormat);
		}
		const formatter = new Intl.DateTimeFormat(i18n.language, { dateStyle: "full" });
		return (date: Date) => formatter.format(date);
	}, [dateDisplayFormat, i18n.language]);
}
