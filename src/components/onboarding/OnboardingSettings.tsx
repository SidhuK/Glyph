import { type ReactNode, createContext, useContext } from "react";
import type { HeadingPaletteId } from "../../lib/headingPalettes";
import { DURABLE_SETTINGS } from "../../lib/settings";
import type { SidebarVisibility, SidebarVisibilityKey } from "../../lib/settings/model";
import {
	pendingOr,
	useAppearanceSettingsQuery,
	useSettingWrite,
} from "../settings/themes/useAppearanceThemeSettings";

export type HeadingChoice = "plain" | HeadingPaletteId;

function useOnboardingSettingsState() {
	const { data, error: loadError } = useAppearanceSettingsQuery();
	const theme = useSettingWrite(DURABLE_SETTINGS.theme);
	const lightTheme = useSettingWrite(DURABLE_SETTINGS.lightThemeId);
	const darkTheme = useSettingWrite(DURABLE_SETTINGS.darkThemeId);
	const folioMode = useSettingWrite(DURABLE_SETTINGS.folioMode);
	const windowFrame = useSettingWrite(DURABLE_SETTINGS.windowFrame);
	const corners = useSettingWrite(DURABLE_SETTINGS.cornerRadiusStyle);
	const sidebar = useSettingWrite(DURABLE_SETTINGS.sidebarVisibility);
	const font = useSettingWrite(DURABLE_SETTINGS.editorFontFamily);
	const fontSize = useSettingWrite(DURABLE_SETTINGS.editorFontSize);
	const colorfulHeadings = useSettingWrite(DURABLE_SETTINGS.editorColorfulHeadings);
	const headingPalette = useSettingWrite(DURABLE_SETTINGS.editorHeadingPaletteId);

	const sidebarVisibility: SidebarVisibility | undefined = pendingOr(
		sidebar,
		data?.ui.sidebarVisibility,
	);
	const hasColorfulHeadings =
		pendingOr(colorfulHeadings, data?.editor.colorfulHeadings) ??
		DURABLE_SETTINGS.editorColorfulHeadings.defaultValue;
	const palette =
		pendingOr(headingPalette, data?.editor.headingPaletteId) ??
		DURABLE_SETTINGS.editorHeadingPaletteId.defaultValue;
	const headings: HeadingChoice = hasColorfulHeadings ? palette : "plain";

	return {
		isLoaded: data !== undefined,
		error:
			loadError ??
			theme.error ??
			lightTheme.error ??
			darkTheme.error ??
			folioMode.error ??
			windowFrame.error ??
			corners.error ??
			sidebar.error ??
			font.error ??
			fontSize.error ??
			colorfulHeadings.error ??
			headingPalette.error,
		theme: pendingOr(theme, data?.ui.theme) ?? DURABLE_SETTINGS.theme.defaultValue,
		lightTheme:
			pendingOr(lightTheme, data?.ui.lightThemeId) ?? DURABLE_SETTINGS.lightThemeId.defaultValue,
		darkTheme:
			pendingOr(darkTheme, data?.ui.darkThemeId) ?? DURABLE_SETTINGS.darkThemeId.defaultValue,
		hasNoteList:
			pendingOr(folioMode, data?.ui.folioMode) ?? DURABLE_SETTINGS.folioMode.defaultValue,
		windowFrame:
			pendingOr(windowFrame, data?.ui.windowFrame) ?? DURABLE_SETTINGS.windowFrame.defaultValue,
		corners:
			pendingOr(corners, data?.ui.cornerRadiusStyle) ??
			DURABLE_SETTINGS.cornerRadiusStyle.defaultValue,
		sidebar: sidebarVisibility ?? DURABLE_SETTINGS.sidebarVisibility.defaultValue,
		font:
			pendingOr(font, data?.ui.editorFontFamily) ?? DURABLE_SETTINGS.editorFontFamily.defaultValue,
		fontSize:
			pendingOr(fontSize, data?.ui.editorFontSize) ?? DURABLE_SETTINGS.editorFontSize.defaultValue,
		headings,
		chooseTheme: theme.mutate,
		chooseLightTheme: lightTheme.mutate,
		chooseDarkTheme: darkTheme.mutate,
		showNoteList: folioMode.mutate,
		chooseWindowFrame: windowFrame.mutate,
		chooseCorners: corners.mutate,
		showInSidebar: (key: SidebarVisibilityKey, visible: boolean) => {
			if (sidebarVisibility) sidebar.mutate({ ...sidebarVisibility, [key]: visible });
		},
		chooseFont: font.mutate,
		chooseFontSize: fontSize.mutate,
		chooseHeadings: (choice: HeadingChoice) => {
			if (choice !== "plain") headingPalette.mutate(choice);
			colorfulHeadings.mutate(choice !== "plain");
		},
	};
}

const OnboardingSettingsContext = createContext<ReturnType<
	typeof useOnboardingSettingsState
> | null>(null);

export function OnboardingSettingsProvider({ children }: { children: ReactNode }) {
	return (
		<OnboardingSettingsContext value={useOnboardingSettingsState()}>
			{children}
		</OnboardingSettingsContext>
	);
}

export function useOnboardingSettings() {
	const settings = useContext(OnboardingSettingsContext);
	if (!settings) throw new Error("Onboarding settings are only available inside onboarding.");
	return settings;
}
