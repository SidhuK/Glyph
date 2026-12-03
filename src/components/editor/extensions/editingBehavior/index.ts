import type { AnyExtension } from "@tiptap/core";
import { AdjacentListJoin } from "./adjacentListJoin";
import { BlockStartKeys } from "./blockStartKeys";
import { TabFallback, TopLevelListOutdentGuard } from "./tabKeys";
import { TaskListShortcut } from "./taskListShortcut";

export const editingBehaviorExtensions: AnyExtension[] = [
	TaskListShortcut,
	AdjacentListJoin,
	BlockStartKeys,
	TopLevelListOutdentGuard,
	TabFallback,
];
