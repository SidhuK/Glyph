import { Tooltip as TooltipPrimitive } from "@base-ui/react/tooltip";
import { type ReactElement, type ReactNode, useState } from "react";
import { formatShortcutPartsForPlatform } from "@/lib/shortcuts/platform";
import type { Shortcut } from "@/lib/shortcuts/types";
import { useCommandKeyHeld } from "./commandKeyHold";

const TOOLTIP_OPEN_DELAY_MS = 400;
const TOOLTIP_WARM_WINDOW_MS = 600;
const TOOLTIP_SIDE_OFFSET_PX = 6;

export function TooltipProvider({ children }: { children: ReactNode }) {
	return (
		<TooltipPrimitive.Provider delay={TOOLTIP_OPEN_DELAY_MS} timeout={TOOLTIP_WARM_WINDOW_MS}>
			{children}
		</TooltipPrimitive.Provider>
	);
}

interface TooltipProps {
	label: string;
	shortcut?: Shortcut | null;
	side?: TooltipPrimitive.Positioner.Props["side"];
	children: ReactElement;
}

function TooltipKeys({ shortcut }: { shortcut: Shortcut }) {
	return (
		<span className="glyphTooltipKeys" aria-hidden="true">
			{formatShortcutPartsForPlatform(shortcut).map((key) => (
				<kbd key={key} className="glyphTooltipKey">
					{key}
				</kbd>
			))}
		</span>
	);
}

export function Tooltip({ label, shortcut, side = "bottom", children }: TooltipProps) {
	const [open, setOpen] = useState(false);
	const showKeycaps = useCommandKeyHeld(Boolean(shortcut?.meta));
	const keycapsOnly = showKeycaps && !open;
	return (
		<TooltipPrimitive.Root open={open || showKeycaps} onOpenChange={setOpen}>
			<TooltipPrimitive.Trigger render={children} />
			<TooltipPrimitive.Portal>
				<TooltipPrimitive.Positioner
					className="glyphTooltipPositioner"
					side={side}
					sideOffset={TOOLTIP_SIDE_OFFSET_PX}
				>
					<TooltipPrimitive.Popup
						className="glyphTooltip"
						data-keycaps={keycapsOnly ? "true" : undefined}
					>
						{keycapsOnly ? null : <span className="glyphTooltipLabel">{label}</span>}
						{shortcut ? <TooltipKeys shortcut={shortcut} /> : null}
					</TooltipPrimitive.Popup>
				</TooltipPrimitive.Positioner>
			</TooltipPrimitive.Portal>
		</TooltipPrimitive.Root>
	);
}
