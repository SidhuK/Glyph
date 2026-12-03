import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Cancel01Icon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";

export function QuickAddChipRemove({ label, onRemove }: { label: string; onRemove: () => void }) {
	const { t } = useTranslation("shell");
	return (
		<button
			type="button"
			className="tasksQuickAddChipRemove"
			aria-label={t("tasks.quickAdd.removeToken", { token: label })}
			onClick={onRemove}
		>
			<HugeiconsIcon icon={Cancel01Icon} size="var(--icon-xs)" aria-hidden="true" />
		</button>
	);
}
