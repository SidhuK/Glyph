import { type ReactNode, Suspense, lazy } from "react";
import { AboutSettingsPane } from "./AboutSettingsPane";
import { AiSettingsPane } from "./AiSettingsPane";
import { AppearanceSettingsPane } from "./AppearanceSettingsPane";
import { AttachmentBrowser } from "./attachments/AttachmentBrowser";
import { DeveloperSettingsPane } from "./DeveloperSettingsPane";
import { EditorSettingsPane } from "./EditorSettingsPane";
import { ExperimentalSettingsPane } from "./ExperimentalSettingsPane";
import { FolioSettingsPane } from "./FolioSettingsPane";
import { GeneralSettingsPane } from "./GeneralSettingsPane";
import { GitSettingsPane } from "./GitSettingsPane";
import { SidebarSettingsPane } from "./SidebarSettingsPane";
import { SpaceSettingsPane } from "./SpaceSettingsPane";
import { TypographySettingsPane } from "./TypographySettingsPane";
import type { SettingsTab } from "./settingsConfig";

const ShortcutsSettingsPane = lazy(() =>
	import("./ShortcutsSettingsPane").then((module) => ({
		default: module.ShortcutsSettingsPane,
	})),
);

export function SettingsTabContent({ tab }: { tab: SettingsTab }): ReactNode {
	switch (tab) {
		case "general":
			return <GeneralSettingsPane />;
		case "appearance":
			return <AppearanceSettingsPane />;
		case "typography":
			return <TypographySettingsPane />;
		case "sidebar":
			return <SidebarSettingsPane />;
		case "folio":
			return <FolioSettingsPane />;
		case "editor":
			return <EditorSettingsPane />;
		case "shortcuts":
			return (
				<Suspense fallback={null}>
					<ShortcutsSettingsPane />
				</Suspense>
			);
		case "ai":
			return <AiSettingsPane />;
		case "space":
			return <SpaceSettingsPane />;
		case "attachments":
			return (
				<div className="settingsPane">
					<div className="settingsGrid">
						<AttachmentBrowser />
					</div>
				</div>
			);
		case "git":
			return <GitSettingsPane />;
		case "about":
			return <AboutSettingsPane />;
		case "developer":
			return <DeveloperSettingsPane />;
		case "experimental":
			return <ExperimentalSettingsPane />;
		default: {
			const _exhaustive: never = tab;
			return _exhaustive;
		}
	}
}
