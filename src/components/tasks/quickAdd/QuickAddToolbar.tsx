import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { ArrowUp02Icon, Cancel01Icon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";
import { Tooltip } from "@/components/ui/Tooltip";
import { useFileTreeContext } from "@/contexts";
import type { TaskPriority } from "@/lib/tauri";
import type { QuickAddToken } from "@/lib/taskFields/quickAdd";
import { QuickAddDateChip } from "./QuickAddDateChip";
import { QuickAddPriorityChip } from "./QuickAddPriorityChip";
import { QuickAddTagChips } from "./QuickAddTagChips";
import { QuickAddTargetPicker } from "./QuickAddTargetPicker";

interface QuickAddToolbarProps {
	today: string;
	due: string | null;
	priority: TaskPriority | null;
	tags: readonly QuickAddToken[];
	canAdd: boolean;
	onDueChange: (due: string | null) => void;
	onPriorityChange: (priority: TaskPriority | null) => void;
	onAddTag: (tag: string) => void;
	onRemoveTag: (token: QuickAddToken) => void;
	onCancel: () => void;
	onSubmit: () => void;
}

export function QuickAddToolbar({
	today,
	due,
	priority,
	tags,
	canAdd,
	onDueChange,
	onPriorityChange,
	onAddTag,
	onRemoveTag,
	onCancel,
	onSubmit,
}: QuickAddToolbarProps) {
	const { t } = useTranslation("shell");
	const { tags: spaceTags } = useFileTreeContext();
	return (
		<div className="tasksQuickAddToolbar">
			<QuickAddDateChip today={today} due={due} onChange={onDueChange} />
			<QuickAddPriorityChip priority={priority} onChange={onPriorityChange} />
			<QuickAddTagChips spaceTags={spaceTags} tags={tags} onAdd={onAddTag} onRemove={onRemoveTag} />
			<span className="tasksQuickAddSeparator" aria-hidden="true" />
			<QuickAddTargetPicker />
			<span className="tasksQuickAddActions">
				<Tooltip label={t("tasks.quickAdd.cancel")} shortcut={{ key: "Escape" }}>
					<button
						type="button"
						className="tasksQuickAddCancel"
						aria-label={t("tasks.quickAdd.cancel")}
						onClick={onCancel}
					>
						<HugeiconsIcon icon={Cancel01Icon} size="var(--icon-sm)" aria-hidden="true" />
					</button>
				</Tooltip>
				<Tooltip label={t("tasks.quickAdd.add")} shortcut={{ key: "Enter" }}>
					<button
						type="button"
						className="tasksQuickAddSubmit"
						aria-label={t("tasks.quickAdd.add")}
						disabled={!canAdd}
						onClick={onSubmit}
					>
						<HugeiconsIcon
							icon={ArrowUp02Icon}
							size="var(--icon-md)"
							strokeWidth={2}
							aria-hidden="true"
						/>
					</button>
				</Tooltip>
			</span>
		</div>
	);
}
