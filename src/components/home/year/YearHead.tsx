import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { ArrowDown01Icon, ArrowLeft01Icon, ArrowRight01Icon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";
import type { HeatmapPeriod } from "../../app/activity/heatmapModel";

interface YearHeadProps {
	title: string;
	summary: string | null;
	period: HeatmapPeriod;
	periods: HeatmapPeriod[];
	open: boolean;
	onPeriod: (period: HeatmapPeriod) => void;
	onFold: () => void;
}

export function YearHead({
	title,
	summary,
	period,
	periods,
	open,
	onPeriod,
	onFold,
}: YearHeadProps) {
	const { t, i18n } = useTranslation("shell");
	const index = periods.indexOf(period);
	return (
		<div className="yearHead" inert={!open}>
			<div>
				<p>
					<strong>{title}</strong>
					{summary}
				</p>
				<span className="yearPeriod">
					<button
						type="button"
						aria-label={t("activity.previousPeriod")}
						disabled={index === periods.length - 1}
						onClick={() => onPeriod(periods[index + 1])}
					>
						<HugeiconsIcon icon={ArrowLeft01Icon} size="var(--icon-lg)" />
					</button>
					<span aria-live="polite">
						{period === null
							? t("activity.pastYear")
							: new Intl.DateTimeFormat(i18n.language, { year: "numeric" }).format(
									new Date(period, 0, 1),
								)}
					</span>
					<button
						type="button"
						aria-label={t("activity.nextPeriod")}
						disabled={index === 0}
						onClick={() => onPeriod(periods[index - 1])}
					>
						<HugeiconsIcon icon={ArrowRight01Icon} size="var(--icon-lg)" />
					</button>
				</span>
				<button
					type="button"
					className="yearFold"
					aria-label={t("home.year.fold")}
					onClick={onFold}
				>
					<HugeiconsIcon icon={ArrowDown01Icon} size="var(--icon-lg)" />
				</button>
			</div>
		</div>
	);
}
