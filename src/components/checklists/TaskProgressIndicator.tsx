import { useTranslation } from "react-i18next";
import type { NoteTaskSummary } from "../../lib/tauri";
import { type CssVars, cn } from "../../lib/utils";

const LOWEST_STARTED_LEVEL = 16;
const HIGHEST_UNFINISHED_LEVEL = 86;

interface TaskProgressIndicatorProps {
	summary: NoteTaskSummary;
	className?: string;
}

export function TaskProgressIndicator({ summary, className }: TaskProgressIndicatorProps) {
	const { t } = useTranslation("shell");
	const { completed_count, total_count } = summary;
	const label = t("tasks.progress", { completed: completed_count, total: total_count });
	const percent = (completed_count / total_count) * 100;
	const level =
		percent > 0 && percent < 100
			? Math.min(HIGHEST_UNFINISHED_LEVEL, Math.max(LOWEST_STARTED_LEVEL, percent))
			: percent;
	const levelStyle: CssVars<"--task-progress-level"> = { "--task-progress-level": `${level}%` };

	return (
		<span
			className={cn("taskProgress", className)}
			role="img"
			title={label}
			aria-label={label}
			style={levelStyle}
		>
			<span className="taskProgressBox" data-done={percent === 100} />
		</span>
	);
}
