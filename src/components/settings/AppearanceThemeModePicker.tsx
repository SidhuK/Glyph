import { useRef } from "react";
import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import type { ThemeMode } from "../../lib/settings";
import { AppearancePreviewFrame } from "./AppearancePreviewFrame";
import { SettingsSegmentedPicker } from "./SettingsSegmentedPicker";
import { changeThemeWithSpread, type SpreadOrigin } from "./themeSpreadTransition";
import { getThemeModeOptions } from "./themeModeOptions";

interface AppearanceThemeModePickerProps {
	themeMode: ThemeMode;
	onThemeModeChange: (mode: ThemeMode) => void;
}

function originOfClick(event: MouseEvent<HTMLDivElement>): SpreadOrigin | null {
	if (event.detail !== 0) return { x: event.clientX, y: event.clientY };
	if (!(event.target instanceof Element)) return null;
	const rect = event.target.getBoundingClientRect();
	return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
}

export function AppearanceThemeModePicker({
	themeMode,
	onThemeModeChange,
}: AppearanceThemeModePickerProps) {
	const { t } = useTranslation("settings.appearance");
	const clickOriginRef = useRef<SpreadOrigin | null>(null);
	return (
		<div
			onClickCapture={(event) => {
				clickOriginRef.current = originOfClick(event);
			}}
		>
			<SettingsSegmentedPicker
				ariaLabel={t("theme.appearance.ariaLabel")}
				value={themeMode}
				options={getThemeModeOptions()}
				onChange={(next) => {
					const origin = clickOriginRef.current;
					clickOriginRef.current = null;
					changeThemeWithSpread(next, origin, onThemeModeChange);
				}}
				renderPreview={(value) => <AppearancePreviewFrame mode={value} />}
				getDataAttributes={(value) => ({
					"data-theme-mode-preview": value,
				})}
			/>
		</div>
	);
}
