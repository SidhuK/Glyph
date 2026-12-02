import { useTranslation } from "react-i18next";
import { extractErrorMessage } from "../../lib/errorUtils";
import { DURABLE_SETTINGS, type UiWindowFrame } from "../../lib/settings";
import { AppearanceWindowFramePreview } from "./AppearancePreviewFrame";
import { SettingsRow } from "./SettingsScaffold";
import { SettingsSegmentedPicker } from "./SettingsSegmentedPicker";
import {
	pendingOr,
	useAppearanceSettingsQuery,
	useSettingWrite,
} from "./themes/useAppearanceThemeSettings";

const WINDOW_FRAME_VALUES = ["frameless", "frame"] as const satisfies readonly UiWindowFrame[];

export function AppearanceWindowFrameRow() {
	const { t } = useTranslation("settings.appearance");
	const settings = useAppearanceSettingsQuery();
	const windowFrame = useSettingWrite(DURABLE_SETTINGS.windowFrame);
	const options = WINDOW_FRAME_VALUES.map((value) => ({
		value,
		label: t(`layout.windowFrame.options.${value}.label`),
		description: t(`layout.windowFrame.options.${value}.description`),
	}));

	return (
		<>
			<SettingsRow
				label={t("layout.windowFrame.label")}
				description={t("layout.windowFrame.description")}
				interactive={false}
				searchId="appearance-window-frame"
			>
				<SettingsSegmentedPicker
					ariaLabel={t("layout.windowFrame.ariaLabel")}
					value={
						pendingOr(windowFrame, settings.data?.ui.windowFrame) ??
						DURABLE_SETTINGS.windowFrame.defaultValue
					}
					options={options}
					disabled={!settings.data}
					onChange={windowFrame.mutate}
					renderPreview={(frame) => <AppearanceWindowFramePreview frame={frame} />}
				/>
			</SettingsRow>
			{windowFrame.error ? (
				<div className="settingsError" role="alert">
					{extractErrorMessage(windowFrame.error)}
				</div>
			) : null}
		</>
	);
}
