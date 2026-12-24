import { useTranslation } from "react-i18next";
import { useIsDarkTheme } from "../../../hooks/useIsDarkTheme";
import type { ThemeMode } from "../../../lib/settings";
import { DARK_THEME_OPTIONS, LIGHT_THEME_OPTIONS } from "../../../lib/uiThemes";
import { type SpreadOrigin, changeThemeWithSpread } from "../../settings/themeSpreadTransition";
import { MiniScene, MiniWindow } from "../MiniWindow";
import { useOnboardingSettings } from "../OnboardingSettings";
import { RadioTiles, type TileOption } from "../RadioTiles";
import { SettingsError } from "./SettingsError";
import { type PaneEntrance, StepPane } from "./StepPane";
import { ThemeSwatch } from "./ThemeSwatch";

const TILE_PICTURE_CENTER = 34;
const CHOSEN_THEME_OFFSET = 90;

const LIGHT_TILES = LIGHT_THEME_OPTIONS.map(({ id, label }) => ({
	value: id,
	label,
	picture: <ThemeSwatch mode="light" themeId={id} />,
}));

const DARK_TILES = DARK_THEME_OPTIONS.map(({ id, label }) => ({
	value: id,
	label,
	picture: <ThemeSwatch mode="dark" themeId={id} />,
}));

function pictureCenter(input: HTMLInputElement): SpreadOrigin {
	const { left, top, width } = input.getBoundingClientRect();
	return { x: left + width / 2, y: top + TILE_PICTURE_CENTER };
}

function scrollToChosenTheme(scroller: HTMLDivElement | null) {
	const chosen = scroller?.querySelector(":checked")?.closest("label");
	if (scroller && chosen) scroller.scrollTop = chosen.offsetTop - CHOSEN_THEME_OFFSET;
}

export function ColorsStep({ entrance }: { entrance: PaneEntrance }) {
	const { t } = useTranslation("onboarding");
	const settings = useOnboardingSettings();
	const isDark = useIsDarkTheme();
	const modes: TileOption<ThemeMode>[] = [
		{
			value: "system",
			label: t("colors.auto"),
			picture: (
				<MiniScene>
					<MiniWindow tone="light" />
					<MiniWindow tone="dark" half />
				</MiniScene>
			),
		},
		{
			value: "light",
			label: t("colors.light"),
			picture: (
				<MiniScene>
					<MiniWindow tone="light" />
				</MiniScene>
			),
		},
		{
			value: "dark",
			label: t("colors.dark"),
			picture: (
				<MiniScene>
					<MiniWindow tone="dark" />
				</MiniScene>
			),
		},
	];

	return (
		<StepPane step="colors" entrance={entrance} footer={<SettingsError />}>
			<RadioTiles
				size="mode"
				label={t("colors.mode")}
				options={modes}
				value={settings.theme}
				onSelect={(mode, input) =>
					changeThemeWithSpread(mode, pictureCenter(input), (next) => settings.chooseTheme(next))
				}
			/>
			<hr className="onboardingRule" />
			{isDark ? (
				<RadioTiles
					key="dark"
					size="theme"
					label={t("colors.theme")}
					options={DARK_TILES}
					value={settings.darkTheme}
					onSelect={(id) => settings.chooseDarkTheme(id)}
					frameRef={scrollToChosenTheme}
				/>
			) : (
				<RadioTiles
					key="light"
					size="theme"
					label={t("colors.theme")}
					options={LIGHT_TILES}
					value={settings.lightTheme}
					onSelect={(id) => settings.chooseLightTheme(id)}
					frameRef={scrollToChosenTheme}
				/>
			)}
		</StepPane>
	);
}
