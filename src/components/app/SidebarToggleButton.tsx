import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { SidebarLeftIcon } from "@hugeicons/core-free-icons";
import { useTranslation } from "react-i18next";
import { formatShortcutForPlatform } from "../../lib/shortcuts/platform";
import type { Shortcut } from "../../lib/shortcuts/types";

export const TOGGLE_SIDEBAR_SHORTCUT = {
	meta: true,
	shift: true,
	key: "b",
} as const satisfies Shortcut;

interface SidebarToggleButtonProps {
	sidebarCollapsed: boolean;
	onToggle: () => void;
}

export function SidebarToggleButton({ sidebarCollapsed, onToggle }: SidebarToggleButtonProps) {
	const { t } = useTranslation("shell");
	const label = sidebarCollapsed ? t("sidebar.expand") : t("sidebar.collapse");

	return (
		<button
			type="button"
			className="windowChromeSidebarToggle"
			data-window-drag-ignore
			aria-label={label}
			aria-expanded={!sidebarCollapsed}
			title={`${label} (${formatShortcutForPlatform(TOGGLE_SIDEBAR_SHORTCUT)})`}
			onClick={onToggle}
		>
			<HugeiconsIcon icon={SidebarLeftIcon} size="var(--icon-lg)" />
		</button>
	);
}
