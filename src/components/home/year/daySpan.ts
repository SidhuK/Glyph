import { endOfMonth, isSameYear, parseISO, startOfMonth } from "date-fns";
import { type ActivityDay, activityDateKey } from "../../app/activity/activityDays";

export interface DaySpan {
	from: string;
	to: string;
}

export function spanBetween(left: string, right: string): DaySpan {
	return left < right ? { from: left, to: right } : { from: right, to: left };
}

export function monthSpan(date: Date): DaySpan {
	return { from: activityDateKey(startOfMonth(date)), to: activityDateKey(endOfMonth(date)) };
}

export function isSameSpan(left: DaySpan, right: DaySpan): boolean {
	return left.from === right.from && left.to === right.to;
}

export function isSingleDay(span: DaySpan): boolean {
	return span.from === span.to;
}

export function inSpan(dateKey: string, span: DaySpan): boolean {
	return dateKey >= span.from && dateKey <= span.to;
}

export function pathsInSpan(days: Map<string, ActivityDay>, span: DaySpan): string[] {
	const paths = new Set<string>();
	for (const day of days.values()) {
		if (!inSpan(day.dateKey, span)) continue;
		for (const path of day.notes.keys()) paths.add(path);
	}
	return [...paths];
}

export function spanLabel(span: DaySpan, today: Date, locale: string): string {
	const from = parseISO(span.from);
	const to = parseISO(span.to);
	const year = isSameYear(from, today) && isSameYear(to, today) ? undefined : "numeric";
	if (isSameSpan(span, monthSpan(from))) {
		return new Intl.DateTimeFormat(locale, { month: "long", year }).format(from);
	}
	if (isSingleDay(span)) {
		return new Intl.DateTimeFormat(locale, {
			weekday: "long",
			month: "long",
			day: "numeric",
			year,
		}).format(from);
	}
	return new Intl.DateTimeFormat(locale, { month: "long", day: "numeric", year }).formatRange(
		from,
		to,
	);
}
