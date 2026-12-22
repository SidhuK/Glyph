import type { Day } from "date-fns";
import type { ActivityDay } from "../../app/activity/activityDays";
import {
	type HeatmapLevel,
	type HeatmapPeriod,
	type HeatmapWeek,
	buildHeatmap,
	levelFor,
	quartiles,
} from "../../app/activity/heatmapModel";
import type { DaySpan } from "./daySpan";

export interface YearWeek extends HeatmapWeek {
	level: HeatmapLevel;
}

export function buildYear(
	days: Map<string, ActivityDay>,
	period: HeatmapPeriod,
	today: Date,
	weekStartsOn: Day,
) {
	const { weeks, stats } = buildHeatmap({ days, period, today, weekStartsOn });
	const counts = weeks.map((week) => week.days.reduce((sum, day) => sum + (day?.count ?? 0), 0));
	const thresholds = quartiles(counts.filter((count) => count > 0));
	return {
		stats,
		weeks: weeks.map((week, index): YearWeek => ({
			...week,
			level: levelFor(counts[index], thresholds),
		})),
	};
}

export function shownSpan(weeks: YearWeek[]): DaySpan {
	const keys = weeks.flatMap((week) => week.days.flatMap((day) => (day ? [day.dateKey] : [])));
	return { from: keys[0], to: keys[keys.length - 1] };
}
