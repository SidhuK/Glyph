import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Calendar03Icon } from "@hugeicons/core-free-icons";
import { type CSSProperties, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ActivityDay } from "../../app/activity/activityDays";
import { type HeatmapPeriod, heatmapPeriods } from "../../app/activity/heatmapModel";
import { weekStartsOnForLocale } from "../../app/calendar/monthGrid";
import type { EditorTextColor } from "../../editor/textColors";
import { useElementSize } from "../useElementSize";
import { YearGrid } from "./YearGrid";
import { YearHead } from "./YearHead";
import { type DaySpan, isSingleDay, spanLabel } from "./daySpan";
import { buildYear } from "./yearModel";

const GUTTER = 34;
const LEAST_PITCH = 4;
const GAP = 3;

interface YearTrayProps {
	days: Map<string, ActivityDay>;
	folder: { name: string; color: EditorTextColor | null } | null;
	today: Date;
	open: boolean;
	span: DaySpan | null;
	onOpen: (open: boolean) => void;
	onSpan: (span: DaySpan | null) => void;
}

function cellGap(pitch: number) {
	if (pitch > 12) return GAP;
	return pitch > 5 ? 2 : 1;
}

function traySizes(
	width: number,
	weekCount: number,
): CSSProperties & Record<"--left" | "--pitch" | "--cell" | "--weeks", string | number> {
	const pitch = Math.max(LEAST_PITCH, Math.floor(width / weekCount));
	return {
		"--left": `${Math.max(GUTTER, width + GUTTER - weekCount * pitch + GAP)}px`,
		"--pitch": `${pitch}px`,
		"--cell": `${pitch - cellGap(pitch)}px`,
		"--weeks": weekCount,
	};
}

export function YearTray({ days, folder, today, open, span, onOpen, onSpan }: YearTrayProps) {
	const { t, i18n } = useTranslation("shell");
	const [requestedPeriod, setPeriod] = useState<HeatmapPeriod>(null);
	const [draft, setDraft] = useState<DaySpan | null>(null);
	const unfoldButton = useRef<HTMLButtonElement>(null);
	const { ref, width } = useElementSize(GUTTER);
	const weekStartsOn = weekStartsOnForLocale(i18n.language);
	const periods = useMemo(() => heatmapPeriods(days, today), [days, today]);
	const period = periods.includes(requestedPeriod) ? requestedPeriod : null;
	const { weeks, stats } = useMemo(
		() => buildYear(days, period, today, weekStartsOn),
		[days, period, today, weekStartsOn],
	);
	const name = folder?.name ?? t("home.year.title");
	const drawnRange = draft && !isSingleDay(draft) ? draft : null;
	const fold = () => {
		unfoldButton.current?.focus({ preventScroll: true });
		onOpen(false);
	};
	return (
		<section
			className="yearTray"
			aria-label={name}
			data-open={open ? "true" : undefined}
			data-ink={folder ? "folder" : "accent"}
			data-color={folder ? (folder.color ?? "none") : undefined}
			style={traySizes(width, weeks.length)}
			onKeyDown={(event) => {
				if (event.key !== "Escape" || !open || span) return;
				event.stopPropagation();
				fold();
			}}
		>
			<YearHead
				title={drawnRange ? spanLabel(drawnRange, today, i18n.language) : name}
				summary={
					drawnRange
						? null
						: t("home.year.summary", {
								notes: t("home.noteCount", { count: stats.notes }),
								days: t("activity.activeDays", { count: stats.activeDays }),
							})
				}
				period={period}
				periods={periods}
				open={open}
				onPeriod={setPeriod}
				onFold={fold}
			/>
			<button
				ref={unfoldButton}
				type="button"
				className="yearUnfold"
				aria-label={t("home.year.show")}
				aria-expanded={open}
				tabIndex={open ? -1 : 0}
				onClick={() => onOpen(!open)}
			/>
			<div ref={ref} className="yearBody">
				<span className="yearMark" aria-hidden="true">
					<HugeiconsIcon icon={Calendar03Icon} size="var(--icon-lg)" />
				</span>
				{width > 0 ? (
					<YearGrid
						weeks={weeks}
						days={days}
						today={today}
						weekStartsOn={weekStartsOn}
						open={open}
						span={span}
						draft={drawnRange}
						onDraft={setDraft}
						onSpan={onSpan}
					/>
				) : null}
			</div>
		</section>
	);
}
