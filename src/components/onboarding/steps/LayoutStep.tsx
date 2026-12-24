import { useTranslation } from "react-i18next";
import type { UiWindowFrame } from "../../../lib/settings";
import { MiniScene, MiniWindow } from "../MiniWindow";
import { useOnboardingSettings } from "../OnboardingSettings";
import { RadioTiles, type TileOption } from "../RadioTiles";
import { CornersPicker } from "./CornersPicker";
import { SettingsError } from "./SettingsError";
import { SidebarChips } from "./SidebarChips";
import { type PaneEntrance, StepPane } from "./StepPane";

interface LayoutStepProps {
	entrance: PaneEntrance;
	onLook: (closeUp: boolean) => void;
}

export function LayoutStep({ entrance, onLook }: LayoutStepProps) {
	const { t } = useTranslation("onboarding");
	const settings = useOnboardingSettings();
	const workspaces: TileOption<"list" | "page">[] = [
		{
			value: "list",
			label: t("layout.withNoteList"),
			picture: (
				<MiniScene>
					<MiniWindow list />
				</MiniScene>
			),
		},
		{
			value: "page",
			label: t("layout.pageOnly"),
			picture: (
				<MiniScene>
					<MiniWindow />
				</MiniScene>
			),
		},
	];
	const frames: TileOption<UiWindowFrame>[] = [
		{
			value: "frame",
			label: t("layout.frame"),
			picture: (
				<MiniScene>
					<MiniWindow framed />
				</MiniScene>
			),
		},
		{
			value: "frameless",
			label: t("layout.frameless"),
			picture: (
				<MiniScene>
					<MiniWindow />
				</MiniScene>
			),
		},
	];

	return (
		<StepPane step="layout" entrance={entrance} footer={<SettingsError />}>
			<RadioTiles
				size="workspace"
				label={t("layout.workspace")}
				options={workspaces}
				value={settings.hasNoteList ? "list" : "page"}
				onSelect={(workspace) => {
					settings.showNoteList(workspace === "list");
					onLook(false);
				}}
			/>
			<hr className="onboardingRule" />
			<RadioTiles
				size="window"
				label={t("layout.window")}
				options={frames}
				value={settings.windowFrame}
				onSelect={(frame) => {
					settings.chooseWindowFrame(frame);
					onLook(true);
				}}
			/>
			<hr className="onboardingRule" />
			<CornersPicker
				value={settings.corners}
				onSelect={(corners) => {
					settings.chooseCorners(corners);
					onLook(true);
				}}
			/>
			<hr className="onboardingRule" />
			<SidebarChips
				visibility={settings.sidebar}
				disabled={!settings.isLoaded}
				onToggle={(item, visible) => {
					settings.showInSidebar(item, visible);
					onLook(false);
				}}
			/>
		</StepPane>
	);
}
