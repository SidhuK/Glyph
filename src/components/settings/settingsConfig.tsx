import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import {
	AiBrain04Icon,
	Attachment01Icon,
	BookOpen01Icon,
	CodeSquareIcon,
	CommandIcon,
	CubeIcon,
	GitBranchIcon,
	InformationCircleIcon,
	PencilEdit02Icon,
	Settings01Icon,
	SidebarLeftIcon,
	Sun03Icon,
	TestTubeIcon,
	TextFontIcon,
} from "@hugeicons/core-free-icons";
import type { ReactElement } from "react";

export type SettingsTab =
	| "general"
	| "appearance"
	| "typography"
	| "sidebar"
	| "folio"
	| "editor"
	| "shortcuts"
	| "ai"
	| "space"
	| "attachments"
	| "git"
	| "about"
	| "developer"
	| "experimental";

export interface SettingsTabMeta {
	id: SettingsTab;
	renderIcon: () => ReactElement;
}

export interface SettingsTabGroup {
	id: "application" | "workspace" | "experimental";
	headingKey: "nav.groupApplication" | "nav.groupWorkspace" | "nav.groupLabs";
	tabs: SettingsTabMeta[];
}

export const SETTINGS_TAB_GROUPS: SettingsTabGroup[] = [
	{
		id: "application",
		headingKey: "nav.groupApplication",
		tabs: [
			{
				id: "general",
				renderIcon: () => <HugeiconsIcon icon={Settings01Icon} size="var(--icon-md)" />,
			},
			{
				id: "appearance",
				renderIcon: () => <HugeiconsIcon icon={Sun03Icon} size="var(--icon-md)" />,
			},
			{
				id: "typography",
				renderIcon: () => <HugeiconsIcon icon={TextFontIcon} size="var(--icon-md)" />,
			},
			{
				id: "sidebar",
				renderIcon: () => <HugeiconsIcon icon={SidebarLeftIcon} size="var(--icon-md)" />,
			},
			{
				id: "folio",
				renderIcon: () => <HugeiconsIcon icon={BookOpen01Icon} size="var(--icon-md)" />,
			},
			{
				id: "editor",
				renderIcon: () => <HugeiconsIcon icon={PencilEdit02Icon} size="var(--icon-md)" />,
			},
			{
				id: "shortcuts",
				renderIcon: () => <HugeiconsIcon icon={CommandIcon} size="var(--icon-md)" />,
			},
			{
				id: "about",
				renderIcon: () => <HugeiconsIcon icon={InformationCircleIcon} size="var(--icon-md)" />,
			},
			{
				id: "developer",
				renderIcon: () => <HugeiconsIcon icon={CodeSquareIcon} size="var(--icon-md)" />,
			},
		],
	},
	{
		id: "workspace",
		headingKey: "nav.groupWorkspace",
		tabs: [
			{
				id: "space",
				renderIcon: () => <HugeiconsIcon icon={CubeIcon} size="var(--icon-md)" />,
			},
			{
				id: "attachments",
				renderIcon: () => <HugeiconsIcon icon={Attachment01Icon} size="var(--icon-md)" />,
			},
			{
				id: "git",
				renderIcon: () => <HugeiconsIcon icon={GitBranchIcon} size="var(--icon-md)" />,
			},
			{
				id: "ai",
				renderIcon: () => <HugeiconsIcon icon={AiBrain04Icon} size="var(--icon-md)" />,
			},
		],
	},
	{
		id: "experimental",
		headingKey: "nav.groupLabs",
		tabs: [
			{
				id: "experimental",
				renderIcon: () => <HugeiconsIcon icon={TestTubeIcon} size="var(--icon-md)" />,
			},
		],
	},
];

export const SETTINGS_TABS: SettingsTabMeta[] = SETTINGS_TAB_GROUPS.flatMap((group) => group.tabs);
