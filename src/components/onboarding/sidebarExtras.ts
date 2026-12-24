import type { SidebarVisibilityKey } from "../../lib/settings/model";

export const SIDEBAR_EXTRAS = [
	"inbox",
	"tasks",
	"calendar",
	"search",
	"agent",
] as const satisfies readonly SidebarVisibilityKey[];

export type SidebarExtra = (typeof SIDEBAR_EXTRAS)[number];
