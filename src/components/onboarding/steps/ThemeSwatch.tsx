import { cn } from "@/lib/utils";

const DOT_TONES = ["red", "orange", "yellow", "green", "cyan", "blue", "purple"] as const;

export function ThemeSwatch({ mode, themeId }: { mode: "light" | "dark"; themeId: string }) {
	return (
		<span
			className={cn("onboardingTilePicture onboardingSwatch appearanceThemePreview", mode)}
			data-light-theme={mode === "light" ? themeId : undefined}
			data-dark-theme={mode === "dark" ? themeId : undefined}
			aria-hidden="true"
		>
			<span className="onboardingSwatchTop">
				<span className="onboardingSwatchSample">Aa</span>
				<span className="onboardingSwatchAccent" />
			</span>
			<span className="onboardingSwatchDots">
				{DOT_TONES.map((tone) => (
					<span key={tone} className="onboardingSwatchDot" data-tone={tone} />
				))}
			</span>
		</span>
	);
}
