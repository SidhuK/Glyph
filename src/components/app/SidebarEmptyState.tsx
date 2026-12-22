import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import type { ComponentProps } from "react";

interface SidebarEmptyStateProps {
	icon: ComponentProps<typeof HugeiconsIcon>["icon"];
	title: string;
	hint?: string;
}

export function SidebarEmptyState({ icon, title, hint }: SidebarEmptyStateProps) {
	return (
		<div className="sidebarEmptyState">
			<span className="sidebarEmptyStateIcon" aria-hidden="true">
				<HugeiconsIcon icon={icon} size="var(--icon-lg)" />
			</span>
			<p className="sidebarEmptyStateTitle">{title}</p>
			{hint ? <p className="sidebarEmptyStateHint">{hint}</p> : null}
		</div>
	);
}
