import { Extension } from "@tiptap/core";
import { innermostListItemDepth, isInsideNestedListItem } from "./listNodes";

const TAB_FALLBACK_PRIORITY = 1;

export const TopLevelListOutdentGuard = Extension.create({
	name: "topLevelListOutdentGuard",
	addKeyboardShortcuts() {
		return {
			"Shift-Tab": ({ editor }) => {
				const { $from } = editor.state.selection;
				if ($from.parent.type.name === "codeBlock") return false;
				return innermostListItemDepth($from) !== null && !isInsideNestedListItem($from);
			},
		};
	},
});

export const TabFallback = Extension.create({
	name: "tabFallback",
	priority: TAB_FALLBACK_PRIORITY,
	addKeyboardShortcuts() {
		return {
			Tab: ({ editor }) => editor.isEditable,
			"Shift-Tab": ({ editor }) => editor.isEditable,
		};
	},
});
