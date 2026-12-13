import { cn } from "@/lib/utils";
import type { FocusEventHandler, ReactNode } from "react";
import "./toggle.css";

interface ToggleProps {
	checked?: boolean;
	onCheckedChange?: (checked: boolean) => void;
	label?: ReactNode;
	ariaLabel?: string;
	disabled?: boolean;
	slim?: boolean;
	size?: "sm" | "md";
	className?: string;
	onFocus?: FocusEventHandler<HTMLInputElement>;
}

function getAriaText(value: ReactNode): string | undefined {
	if (typeof value === "string") {
		const trimmed = value.trim();
		return trimmed || undefined;
	}
	if (typeof value === "number") {
		return String(value);
	}
	return undefined;
}

export function Toggle({
	checked,
	onCheckedChange,
	label,
	ariaLabel,
	disabled = false,
	slim = false,
	size = "md",
	className,
	onFocus,
}: ToggleProps) {
	const hasCopy = Boolean(label);
	const computedAriaLabel = ariaLabel ?? getAriaText(label);

	if (import.meta.env.DEV && !computedAriaLabel) {
		console.warn("Toggle rendered without an accessible label. Pass ariaLabel or label.");
	}

	return (
		<label
			className={cn(
				"uiToggle",
				size === "md" && "uiToggle--md",
				hasCopy && "uiToggle--withCopy",
				slim && hasCopy && "uiToggle--slim",
				className,
			)}
			aria-disabled={disabled || undefined}
		>
			<input
				className="uiToggleInput"
				type="checkbox"
				role="switch"
				checked={checked}
				onChange={(event) => onCheckedChange?.(event.target.checked)}
				onFocus={onFocus}
				aria-checked={checked ?? false}
				aria-label={computedAriaLabel}
				disabled={disabled}
			/>
			{hasCopy ? (
				<span className="uiToggleCopy">
					<span className="uiToggleLabel">{label}</span>
				</span>
			) : null}
			<span className="uiToggleControl" aria-hidden="true">
				<span className="uiToggleThumb" />
			</span>
		</label>
	);
}
