import { Activity, type ReactNode, useState } from "react";
import type { SidebarViewKind } from "./SidebarViewStrip";

interface SidebarViewPanelProps {
	view: SidebarViewKind;
	isVisible: boolean;
	labelledBy?: string;
	children: ReactNode;
}

export function SidebarViewPanel({
	view,
	isVisible,
	labelledBy = `sidebar-${view}-tab`,
	children,
}: SidebarViewPanelProps) {
	const [isScrolled, setIsScrolled] = useState(false);

	return (
		<Activity mode={isVisible ? "visible" : "hidden"}>
			<section
				className="sidebarStackItem sidebarStackItemGrow sidebarViewPanel"
				data-section={view}
				data-scrolled={isScrolled ? "true" : undefined}
				id={`sidebar-${view}-panel`}
				role="tabpanel"
				aria-labelledby={labelledBy}
				onScroll={(event) => setIsScrolled(event.currentTarget.scrollTop > 0)}
			>
				{children}
			</section>
		</Activity>
	);
}
