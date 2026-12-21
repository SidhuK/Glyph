import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { isPointerActivation, prefersReducedMotion } from "../../lib/motionPreferences";
import {
	type EditorTextColor,
	type EditorTextColorOption,
	getEditorTextColorLabel,
} from "../editor/textColors";

const COLOR_WIPE_MS = 220;

function wipeSelectedIcon(event: MouseEvent<HTMLButtonElement>) {
	if (!isPointerActivation(event) || prefersReducedMotion()) return;
	const popup = event.currentTarget.closest(".appearancePicker");
	const selected = popup?.querySelector('.appearancePickerOption[aria-pressed="true"]');
	if (!selected) return;
	const from = event.currentTarget.getBoundingClientRect();
	const to = selected.getBoundingClientRect();
	const x = from.left + from.width / 2 - to.left;
	const y = from.top + from.height / 2 - to.top;
	const reach = Math.hypot(Math.max(Math.abs(x), to.width), Math.max(Math.abs(y), to.height));
	selected.animate(
		[
			{ clipPath: `circle(0px at ${x}px ${y}px)` },
			{ clipPath: `circle(${reach}px at ${x}px ${y}px)` },
		],
		{ duration: COLOR_WIPE_MS, easing: "ease-out" },
	);
}

interface AppearancePickerColorsProps {
	value: EditorTextColor | null;
	options: readonly EditorTextColorOption[];
	onChange: (color: EditorTextColor | null) => void;
}

export function AppearancePickerColors({ value, options, onChange }: AppearancePickerColorsProps) {
	const { t } = useTranslation("shell");
	return (
		<div className="appearancePickerColors" role="group" aria-label={t("appearancePicker.color")}>
			<span className="appearancePickerColorsLabel" aria-hidden="true">
				{t("appearancePicker.color")}
			</span>
			{[null, ...options].map((color) => {
				const id = color?.id ?? null;
				const label = id ? getEditorTextColorLabel(id) : t("appearancePicker.defaultColor");
				return (
					<button
						key={id ?? "default"}
						type="button"
						aria-pressed={value === id}
						title={label}
						aria-label={label}
						className={
							color
								? "appearancePickerSwatch"
								: "appearancePickerSwatch appearancePickerSwatchDefault"
						}
						style={color ? { color: `var(${color.cssVar})` } : undefined}
						onClick={(event) => {
							if (value !== id) wipeSelectedIcon(event);
							onChange(id);
						}}
					/>
				);
			})}
		</div>
	);
}
