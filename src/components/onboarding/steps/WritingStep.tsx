import { useId } from "react";
import { useTranslation } from "react-i18next";
import { useIsDarkTheme } from "../../../hooks/useIsDarkTheme";
import { getHeadingPalette } from "../../../lib/headingPalettes";
import { type HeadingChoice, useOnboardingSettings } from "../OnboardingSettings";
import { RadioTiles, type TileOption } from "../RadioTiles";
import { SettingsError } from "./SettingsError";
import { type PaneEntrance, StepPane } from "./StepPane";
import { TextSizeSlider } from "./TextSizeSlider";

const FONTS = [
	{ family: "Geist", label: "Geist" },
	{ family: "Avenir Next", label: "Avenir Next" },
	{ family: "Charter", label: "Charter" },
	{ family: "Iowan Old Style", label: "Iowan" },
	{ family: "Georgia", label: "Georgia" },
	{ family: "JetBrains Mono", label: "JetBrains" },
] as const;

const FONT_TILES = FONTS.map(({ family, label }) => ({
	value: family,
	label,
	picture: (
		<span
			className="onboardingTilePicture onboardingFontSample"
			style={{ fontFamily: `"${family}", serif` }}
			aria-hidden="true"
		>
			Ag
		</span>
	),
}));

const MUTED_TEXT = "color-mix(in srgb, var(--text-primary) 45%, transparent)";
const PLAIN_BARS = ["var(--text-primary)", MUTED_TEXT, MUTED_TEXT] as const;
const BAR_WIDTHS = [28, 21, 14] as const;
const HEADING_CHOICES = [
	"plain",
	"theme",
	"classy",
	"seaside",
	"sunset",
] as const satisfies readonly HeadingChoice[];

function HeadingBars({ colors }: { colors: readonly string[] }) {
	return (
		<span className="onboardingTilePicture onboardingHeadingBars" aria-hidden="true">
			{BAR_WIDTHS.map((width, index) => (
				<span key={width} style={{ width, background: colors[index] }} />
			))}
		</span>
	);
}

export function WritingStep({ entrance }: { entrance: PaneEntrance }) {
	const { t } = useTranslation("onboarding");
	const settings = useOnboardingSettings();
	const isDark = useIsDarkTheme();
	const sizeId = useId();
	const headings: TileOption<HeadingChoice>[] = HEADING_CHOICES.map((choice) => ({
		value: choice,
		label: t(`writing.${choice}`),
		picture: (
			<HeadingBars
				colors={
					choice === "plain" ? PLAIN_BARS : getHeadingPalette(choice)[isDark ? "dark" : "light"]
				}
			/>
		),
	}));

	return (
		<StepPane step="writing" entrance={entrance} footer={<SettingsError />}>
			<RadioTiles
				size="font"
				label={t("writing.font")}
				options={FONT_TILES}
				value={settings.font}
				onSelect={(font) => settings.chooseFont(font)}
			/>
			<hr className="onboardingRule" />
			<div className="onboardingInline">
				<label htmlFor={sizeId} className="onboardingInlineLabel">
					{t("writing.textSize")}
				</label>
				<TextSizeSlider
					id={sizeId}
					value={settings.fontSize}
					onChange={(size) => settings.chooseFontSize(size)}
				/>
			</div>
			<hr className="onboardingRule" />
			<RadioTiles
				size="palette"
				label={t("writing.headingColors")}
				options={headings}
				value={settings.headings}
				onSelect={(choice) => settings.chooseHeadings(choice)}
			/>
		</StepPane>
	);
}
