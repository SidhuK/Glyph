import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { SidebarLeftIcon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";
import { formatShortcutForPlatform } from "../../lib/shortcuts/platform";
import type { Shortcut } from "../../lib/shortcuts/types";

interface SidebarToggleButtonProps {
	sidebarCollapsed: boolean;
	shortcut: Shortcut | null;
	onToggle: () => void;
}

export function SidebarToggleButton({
	sidebarCollapsed,
	shortcut,
	onToggle,
}: SidebarToggleButtonProps) {
	const { t } = useTranslation("shell");
	const label = sidebarCollapsed ? t("sidebar.expand") : t("sidebar.collapse");

	return (
		<button
			type="button"
			className="windowChromeSidebarToggle"
			data-window-drag-ignore
			aria-label={label}
			aria-expanded={!sidebarCollapsed}
			title={shortcut ? `${label} (${formatShortcutForPlatform(shortcut)})` : label}
			onClick={onToggle}
		>
			<HugeiconsIcon icon={SidebarLeftIcon} size="var(--icon-lg)" />
		</button>
	);
}
