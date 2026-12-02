import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import {
	AiBrain04Icon,
	ArrowLeft01Icon,
	ArrowRight01Icon,
	ArrowLeft,
	ArrowRight,
	Attachment01Icon,
	Calendar01Icon,
	Calendar02Icon,
	Calendar03Icon,
	Calendar04Icon,
	CancelSquareIcon,
	ChartRelationshipIcon,
	CheckmarkSquare02Icon,
	Copy01Icon,
	CursorInWindowIcon,
	Database01Icon,
	FileExportIcon,
	FileImportIcon,
	Files02Icon,
	FloppyDiskIcon,
	Folder01Icon,
	FolderAddIcon,
	FolderImportIcon,
	FolderOpenIcon,
	InformationCircleIcon,
	Layout01Icon,
	LayoutBottomIcon,
	LayoutLeftIcon,
	LayoutRightIcon,
	LayoutTopIcon,
	Link01Icon,
	Logout05Icon,
	MultiplicationSignIcon,
	MoveIcon,
	PaintBoardIcon,
	PinIcon,
	PinOffIcon,
	PlusSignIcon,
	Refresh04Icon,
	Search02Icon,
	SearchIcon,
	Settings01Icon,
	SidebarLeftIcon,
	SparklesIcon,
	SquareLock02Icon,
	StickyNote03Icon,
	TableIcon,
} from "@hugeicons/core-free-icons";
import { openUrl } from "@tauri-apps/plugin-opener";
import { type Dispatch, type SetStateAction, useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { UseFileTreeResult } from "../../hooks/useFileTree";
import { i18n } from "../../i18n";
import { dispatchOpenLocalConnections, dispatchToggleNoteInfoSidebar } from "../../lib/appEvents";
import { getCommandDefinition } from "../../lib/commands/commandManifest";
import type { EditorViewMode } from "../../lib/editorMode";
import { getLicenseStatus } from "../../lib/license";
import { copyAbsolutePath, copyRelativePath } from "../../lib/pathClipboard";
import type { PeriodKind, PeriodNotesEnabled } from "../../lib/periodNotes";
import type { EffectiveShortcutBindings } from "../../lib/settings";
import { type ShortcutActionId, isShortcutActionId } from "../../lib/shortcuts/registry";
import type { SplitDropEdge } from "../../lib/splitEditor";
import type { TagRefactorAction } from "../../hooks/useTagRefactor";
import { toast } from "../../lib/toast";
import { isMarkdownPath, parentDir } from "../../utils/path";
import type { SettingsTab } from "../settings/settingsConfig";
import type { Command } from "./CommandPalette";
import type { PaletteLaunchMode } from "./commandPaletteHelpers";
import { TOGGLE_SIDEBAR_SHORTCUT } from "./SidebarToggleButton";
import { buildEditorCommands } from "./editorCommands";
import { useNoteCollectionCommands } from "./useNoteCollectionCommands";
import { useTagRefactorCommands } from "./useTagRefactorCommands";

interface GitSyncCommandActions {
	syncNow: () => Promise<unknown>;
	openGitSettings: () => void;
}

interface UseAppCommandsDeps {
	activeDirPath: string | null;
	activeFilePath: string | null;
	activeMarkdownTabPath: string | null;
	aiEnabled: boolean;
	attachAllOpenNotesToAi: () => Promise<void>;
	attachCurrentNoteToAi: () => Promise<void>;
	activateNextTab: () => void;
	activatePreviousTab: () => void;
	activeTabCanPin: boolean;
	activeTabIsPinned: boolean;
	canGoBack: boolean;
	canGoForward: boolean;
	closeActiveTab: () => void;
	closeAllTabs: () => void;
	closeSpace: () => void;
	createDatabaseAndOpen: () => void;
	createCanvasInSelectedFolder: () => Promise<string | null>;
	createNoteInSelectedFolder: () => Promise<string | null>;
	fileTree: UseFileTreeResult;
	getBinding: (actionId: ShortcutActionId) => EffectiveShortcutBindings[string];
	gitSync: GitSyncCommandActions;
	goBack: () => void;
	goForward: () => void;
	handleCopyOpenNoteAsMarkdown: () => Promise<void>;
	handleCreateFromTemplateFromMenu: () => void;
	handleImportFilesFromMenu: () => void;
	handleImportFolderFromMenu: () => void;
	handleDuplicateActiveMarkdown: () => Promise<void>;
	exportPdf: () => Promise<void>;
	exportDocx: () => Promise<void>;
	handleGitSyncFailure: (cause: unknown) => void;
	handleOpenAiSettings: () => void;
	handleOpenSpaceSettings: () => void;
	handleRevealSpaceFromMenu: () => void;
	onCreateSpace: () => void;
	onOpenSpace: () => void;
	openAgentView: () => void;
	openAllDocsTab: () => void;
	openTasksTab: () => void;
	openBlankTab: () => void;
	splitPaneWithBlank: (edge: SplitDropEdge) => void;
	openDatabasesTab: (databaseId?: string | null) => void;
	openCalendar: () => void;
	openConnectionsView: () => void;
	openPalette: (mode: PaletteLaunchMode, query?: string) => void;
	openQuickNoteWindow: () => void;
	openQuickSearchWindow: () => void;
	openSearchPalette: () => void;
	openSettings: (tab?: SettingsTab) => void;
	openWorkspaceFile: (path: string) => Promise<void>;
	periodNotesEnabled: PeriodNotesEnabled;
	openMarkdownTabsLength: number;
	pinnedFiles: string[];
	requestOpenDailyNote: () => void;
	requestOpenPeriodNote: (kind: PeriodKind) => void;
	saveCurrentEditor: () => Promise<unknown>;
	setCurrentEditorMode: (mode: EditorViewMode) => boolean;
	setAiPanelOpen: Dispatch<SetStateAction<boolean>>;
	setMovePickerSourcePath: (path: string | null) => void;
	setTagPickerAction: (action: TagRefactorAction | null) => void;
	setSidebarCollapsed: (collapsed: boolean) => void;
	showCollapsibleHeadings: boolean;
	showCollapsibleLists: boolean;
	sidebarCollapsed: boolean;
	spacePath: string | null;
	tabsLength: number;
	tagPickerAction: TagRefactorAction | null;
	unpinnedTabsLength: number;
	toggleActiveTabPinned: () => void;
	togglePinnedFile: (path: string) => Promise<void>;
}

function buildAiCommands({
	activeMarkdownTabPath,
	aiEnabled,
	attachAllOpenNotesToAi,
	attachCurrentNoteToAi,
	openAgentView,
	openMarkdownTabsLength,
	setAiPanelOpen,
	spacePath,
}: Pick<
	UseAppCommandsDeps,
	| "activeMarkdownTabPath"
	| "aiEnabled"
	| "attachAllOpenNotesToAi"
	| "attachCurrentNoteToAi"
	| "openAgentView"
	| "openMarkdownTabsLength"
	| "setAiPanelOpen"
	| "spacePath"
>): Command[] {
	if (!aiEnabled) return [];
	return [
		{
			id: "open-agent",
			icon: <HugeiconsIcon icon={AiBrain04Icon} size="var(--icon-lg)" />,
			enabled: Boolean(spacePath),
			action: openAgentView,
		},
		{
			id: "toggle-ai",
			icon: <HugeiconsIcon icon={SparklesIcon} size="var(--icon-lg)" />,
			shortcut: { meta: true, shift: true, key: "a" },
			enabled: Boolean(spacePath),
			action: () => setAiPanelOpen((v) => !v),
		},
		{
			id: "ai-attach-current-note",
			icon: <HugeiconsIcon icon={Attachment01Icon} size="var(--icon-lg)" />,
			shortcut: { meta: true, alt: true, key: "a" },
			enabled: Boolean(activeMarkdownTabPath),
			action: () => void attachCurrentNoteToAi(),
		},
		{
			id: "ai-attach-all-open-notes",
			icon: <HugeiconsIcon icon={Attachment01Icon} size="var(--icon-lg)" />,
			shortcut: { meta: true, alt: true, shift: true, key: "a" },
			enabled: openMarkdownTabsLength > 0,
			action: () => void attachAllOpenNotesToAi(),
		},
	];
}

function resolveCommandShortcuts(
	commands: Command[],
	getBinding: UseAppCommandsDeps["getBinding"],
	language: string,
): Command[] {
	return commands.map((command) => {
		const definition = getCommandDefinition(command.id);
		const label = command.labelKey
			? i18n.t(command.labelKey, { lng: language })
			: definition
				? i18n.t(`commands:commands.${command.id}.label`, { lng: language })
				: (command.label ?? command.id);
		const commandWithManifest = definition
			? {
					...command,
					label,
					category: i18n.t(`commands:categories.${definition.category}`, {
						lng: language,
					}),
					categoryId: definition.category,
					description: i18n.t(`commands:commands.${command.id}.description`, {
						lng: language,
						defaultValue: "",
					}),
					allowInEditable: definition.allowInEditable,
					shortcut: definition.defaultBinding ?? command.shortcut,
				}
			: {
					...command,
					label,
				};

		return isShortcutActionId(command.id)
			? {
					...commandWithManifest,
					shortcut: getBinding(command.id) ?? undefined,
				}
			: commandWithManifest;
	});
}

export function useAppCommands({
	activeDirPath,
	activeFilePath,
	activeMarkdownTabPath,
	aiEnabled,
	attachAllOpenNotesToAi,
	attachCurrentNoteToAi,
	activateNextTab,
	activatePreviousTab,
	activeTabCanPin,
	activeTabIsPinned,
	canGoBack,
	canGoForward,
	closeActiveTab,
	closeAllTabs,
	closeSpace,
	createDatabaseAndOpen,
	createCanvasInSelectedFolder,
	createNoteInSelectedFolder,
	fileTree,
	getBinding,
	gitSync,
	goBack,
	goForward,
	handleCopyOpenNoteAsMarkdown,
	handleCreateFromTemplateFromMenu,
	handleImportFilesFromMenu,
	handleImportFolderFromMenu,
	handleDuplicateActiveMarkdown,
	exportPdf,
	exportDocx,
	handleGitSyncFailure,
	handleOpenAiSettings,
	handleOpenSpaceSettings,
	handleRevealSpaceFromMenu,
	onCreateSpace,
	onOpenSpace,
	openAgentView,
	openAllDocsTab,
	openTasksTab,
	openBlankTab,
	splitPaneWithBlank,
	openDatabasesTab,
	openCalendar,
	openConnectionsView,
	openPalette,
	openQuickNoteWindow,
	openQuickSearchWindow,
	openSearchPalette,
	openSettings,
	openWorkspaceFile,
	periodNotesEnabled,
	openMarkdownTabsLength,
	pinnedFiles,
	requestOpenDailyNote,
	requestOpenPeriodNote,
	saveCurrentEditor,
	setCurrentEditorMode,
	setAiPanelOpen,
	setMovePickerSourcePath,
	setTagPickerAction,
	setSidebarCollapsed,
	showCollapsibleHeadings,
	showCollapsibleLists,
	sidebarCollapsed,
	spacePath,
	tabsLength,
	tagPickerAction,
	unpinnedTabsLength,
	toggleActiveTabPinned,
	togglePinnedFile,
}: UseAppCommandsDeps): Command[] {
	const { i18n: i18nInstance } = useTranslation();
	const language = i18nInstance.language;
	const noteCollectionCommands = useNoteCollectionCommands(
		activeMarkdownTabPath,
		openWorkspaceFile,
	);
	const tagRefactorCommands = useTagRefactorCommands(
		tagPickerAction,
		setTagPickerAction,
		openPalette,
	);
	return useMemo<Command[]>(() => {
		if (tagRefactorCommands.picker) return tagRefactorCommands.picker;
		const aiCommands = buildAiCommands({
			activeMarkdownTabPath,
			aiEnabled,
			attachAllOpenNotesToAi,
			attachCurrentNoteToAi,
			openAgentView,
			openMarkdownTabsLength,
			setAiPanelOpen,
			spacePath,
		});
		const editorCommands = buildEditorCommands({
			activeMarkdownTabPath,
			aiEnabled,
			setCurrentEditorMode,
			showCollapsibleHeadings,
			showCollapsibleLists,
		});
		const baseCommands: Command[] = [
			{
				id: "new-note",
				icon: <HugeiconsIcon icon={PlusSignIcon} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "n" },
				enabled: Boolean(spacePath),
				action: () => void createNoteInSelectedFolder(),
			},
			{
				id: "new-canvas",
				icon: <HugeiconsIcon icon={PaintBoardIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: () => void createCanvasInSelectedFolder(),
			},
			{
				id: "open-quick-note",
				icon: <HugeiconsIcon icon={StickyNote03Icon} size="var(--icon-lg)" />,
				enabled: true,
				allowInEditable: true,
				action: openQuickNoteWindow,
			},
			{
				id: "open-quick-search",
				icon: <HugeiconsIcon icon={Search02Icon} size="var(--icon-lg)" />,
				enabled: true,
				allowInEditable: true,
				action: openQuickSearchWindow,
			},
			{
				id: "create-from-template",
				icon: <HugeiconsIcon icon={Layout01Icon} size="var(--icon-lg)" />,
				shortcut: { meta: true, shift: true, key: "m" },
				enabled: Boolean(spacePath),
				action: handleCreateFromTemplateFromMenu,
			},
			{
				id: "import-files",
				icon: <HugeiconsIcon icon={FileImportIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: handleImportFilesFromMenu,
			},
			{
				id: "import-folder",
				icon: <HugeiconsIcon icon={FolderImportIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: handleImportFolderFromMenu,
			},
			{
				id: "new-tab",
				icon: <HugeiconsIcon icon={CursorInWindowIcon} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "t" },
				enabled: Boolean(spacePath),
				allowInEditable: true,
				action: openBlankTab,
			},
			...(
				[
					["split-editor-left", LayoutLeftIcon, "left"],
					["split-editor-right", LayoutRightIcon, "right"],
					["split-editor-above", LayoutTopIcon, "top"],
					["split-editor-below", LayoutBottomIcon, "bottom"],
				] as const
			).map(([id, icon, edge]) => ({
				id,
				icon: <HugeiconsIcon icon={icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: () => splitPaneWithBlank(edge),
			})),
			{
				id: "close-active-tab",
				icon: <HugeiconsIcon icon={MultiplicationSignIcon} size="var(--icon-lg)" />,
				enabled: tabsLength > 0 && !activeTabIsPinned,
				action: closeActiveTab,
			},
			{
				id: "close-all-tabs",
				icon: <HugeiconsIcon icon={CancelSquareIcon} size="var(--icon-lg)" />,
				enabled: unpinnedTabsLength > 0,
				action: closeAllTabs,
			},
			{
				id: "toggle-pin-active-tab",
				labelKey: activeTabIsPinned ? "shell:tabs.unpinTab" : "shell:tabs.pinTab",
				icon: (
					<HugeiconsIcon icon={activeTabIsPinned ? PinOffIcon : PinIcon} size="var(--icon-lg)" />
				),
				enabled: activeTabCanPin,
				action: toggleActiveTabPinned,
			},
			{
				id: "next-tab",
				icon: <HugeiconsIcon icon={ArrowRight01Icon} size="var(--icon-lg)" />,
				enabled: tabsLength > 1,
				action: activateNextTab,
			},
			{
				id: "previous-tab",
				icon: <HugeiconsIcon icon={ArrowLeft01Icon} size="var(--icon-lg)" />,
				enabled: tabsLength > 1,
				action: activatePreviousTab,
			},
			{
				id: "new-database",
				icon: <HugeiconsIcon icon={TableIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: createDatabaseAndOpen,
			},
			{
				id: "new-folder",
				icon: <HugeiconsIcon icon={FolderAddIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: () => {
					const dir = activeDirPath ?? (activeFilePath ? parentDir(activeFilePath) : "");
					void fileTree.requestCreateFolder(dir);
				},
			},
			{
				id: "duplicate-current-note",
				icon: <HugeiconsIcon icon={Copy01Icon} size="var(--icon-lg)" />,
				enabled: activeMarkdownTabPath !== null && isMarkdownPath(activeMarkdownTabPath),
				action: () => void handleDuplicateActiveMarkdown(),
			},
			{
				id: "open-daily-note",
				icon: <HugeiconsIcon icon={Calendar03Icon} size="var(--icon-lg)" />,
				shortcut: { meta: true, shift: true, key: "d" },
				enabled: Boolean(spacePath),
				action: requestOpenDailyNote,
			},
			{
				id: "open-weekly-note",
				icon: <HugeiconsIcon icon={Calendar02Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath) && periodNotesEnabled.week,
				action: () => requestOpenPeriodNote("week"),
			},
			{
				id: "open-monthly-note",
				icon: <HugeiconsIcon icon={Calendar01Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath) && periodNotesEnabled.month,
				action: () => requestOpenPeriodNote("month"),
			},
			{
				id: "open-quarterly-note",
				icon: <HugeiconsIcon icon={Calendar04Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath) && periodNotesEnabled.quarter,
				action: () => requestOpenPeriodNote("quarter"),
			},
			{
				id: "toggle-pin-active-file",
				labelKey:
					activeFilePath && pinnedFiles.includes(activeFilePath)
						? "shell:fileTree.unpinFile"
						: "shell:fileTree.pinFile",
				icon: (
					<HugeiconsIcon
						icon={activeFilePath && pinnedFiles.includes(activeFilePath) ? PinOffIcon : PinIcon}
						size="var(--icon-lg)"
					/>
				),
				enabled: Boolean(spacePath) && Boolean(activeFilePath),
				allowInEditable: true,
				action: () => {
					if (!activeFilePath) return;
					void togglePinnedFile(activeFilePath);
				},
			},
			{
				id: "save-note",
				icon: <HugeiconsIcon icon={FloppyDiskIcon} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "s" },
				enabled: Boolean(spacePath),
				allowInEditable: true,
				action: () => void saveCurrentEditor(),
			},
			{
				id: "print-note",
				icon: <HugeiconsIcon icon={FileExportIcon} size="var(--icon-lg)" />,
				enabled: Boolean(activeMarkdownTabPath),
				allowInEditable: true,
				action: () => void exportPdf(),
			},
			{
				id: "export-note-docx",
				icon: <HugeiconsIcon icon={FileExportIcon} size="var(--icon-lg)" />,
				enabled: Boolean(activeMarkdownTabPath),
				allowInEditable: true,
				action: () => void exportDocx(),
			},
			{
				id: "open-local-connections",
				icon: <HugeiconsIcon icon={ChartRelationshipIcon} size="var(--icon-lg)" />,
				shortcut: { meta: true, shift: true, key: "g" },
				enabled: Boolean(activeMarkdownTabPath),
				allowInEditable: true,
				action: () => {
					if (!activeMarkdownTabPath) return;
					dispatchOpenLocalConnections({ path: activeMarkdownTabPath });
				},
			},
			{
				id: "toggle-note-info-sidebar",
				icon: <HugeiconsIcon icon={InformationCircleIcon} size="var(--icon-lg)" />,
				shortcut: { meta: true, shift: true, key: "i" },
				enabled: Boolean(activeMarkdownTabPath),
				allowInEditable: true,
				action: () => {
					if (!activeMarkdownTabPath) return;
					dispatchToggleNoteInfoSidebar({ path: activeMarkdownTabPath });
				},
			},
			{
				id: "copy-note-markdown",
				icon: <HugeiconsIcon icon={Copy01Icon} size="var(--icon-lg)" />,
				shortcut: { meta: true, shift: true, key: "c" },
				enabled: Boolean(activeMarkdownTabPath),
				allowInEditable: true,
				action: () => void handleCopyOpenNoteAsMarkdown(),
			},
			{
				id: "copy-active-file-relative-path",
				label: "Copy current file relative path",
				icon: <HugeiconsIcon icon={Link01Icon} size="var(--icon-lg)" />,
				enabled: Boolean(activeFilePath),
				allowInEditable: true,
				searchTerms: ["copy file path", "relative path"],
				action: () => {
					if (!activeFilePath) return;
					void copyRelativePath(activeFilePath);
				},
			},
			{
				id: "copy-active-file-absolute-path",
				label: "Copy current file absolute path",
				icon: <HugeiconsIcon icon={Link01Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath) && Boolean(activeFilePath),
				allowInEditable: true,
				searchTerms: ["copy file path", "absolute path", "full path"],
				action: () => {
					if (!activeFilePath) return;
					void copyAbsolutePath(spacePath, activeFilePath);
				},
			},
			{
				id: "move-active-file",
				icon: <HugeiconsIcon icon={MoveIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath) && Boolean(activeFilePath),
				action: () => {
					if (!activeFilePath) return;
					setMovePickerSourcePath(activeFilePath);
					openPalette("move");
				},
			},
			{
				id: "go-back-note",
				icon: <HugeiconsIcon icon={ArrowLeft} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "[" },
				enabled: canGoBack,
				allowInEditable: true,
				action: goBack,
			},
			{
				id: "go-forward-note",
				icon: <HugeiconsIcon icon={ArrowRight} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "]" },
				enabled: canGoForward,
				allowInEditable: true,
				action: goForward,
			},
			{
				id: "quick-open",
				icon: <HugeiconsIcon icon={SearchIcon} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "p" },
				enabled: Boolean(spacePath),
				allowInEditable: true,
				action: openSearchPalette,
			},
			{
				id: "open-all-docs",
				icon: <HugeiconsIcon icon={Files02Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: openAllDocsTab,
			},
			{
				id: "open-tasks",
				icon: <HugeiconsIcon icon={CheckmarkSquare02Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: openTasksTab,
			},
			{
				id: "open-connections",
				label: "Open Connections",
				icon: <HugeiconsIcon icon={ChartRelationshipIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: openConnectionsView,
			},
			{
				id: "open-databases",
				icon: <HugeiconsIcon icon={Database01Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: () => openDatabasesTab(),
			},
			{
				id: "open-calendar",
				label: "Open calendar",
				icon: <HugeiconsIcon icon={Calendar03Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: openCalendar,
			},
			{
				id: "create-space",
				icon: <HugeiconsIcon icon={Folder01Icon} size="var(--icon-lg)" />,
				shortcut: { meta: true, shift: true, key: "n" },
				action: onCreateSpace,
			},
			{
				id: "open-space",
				labelKey: spacePath ? "shell:workspace.openAnotherSpace" : "shell:workspace.openSpace",
				icon: <HugeiconsIcon icon={FolderOpenIcon} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "o" },
				action: onOpenSpace,
			},
			{
				id: "reveal-space",
				icon: <HugeiconsIcon icon={FolderOpenIcon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: handleRevealSpaceFromMenu,
			},
			{
				id: "close-space",
				icon: <HugeiconsIcon icon={Logout05Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: closeSpace,
			},
			{
				id: "git-sync-now",
				icon: <HugeiconsIcon icon={Refresh04Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: async () => {
					try {
						await gitSync.syncNow();
					} catch (error) {
						handleGitSyncFailure(error);
					}
				},
			},
			{
				id: "toggle-sidebar",
				icon: <HugeiconsIcon icon={SidebarLeftIcon} size="var(--icon-lg)" />,
				shortcut: TOGGLE_SIDEBAR_SHORTCUT,
				action: () => setSidebarCollapsed(!sidebarCollapsed),
			},
			{
				id: "buy-glyph-license",
				icon: <HugeiconsIcon icon={SquareLock02Icon} size="var(--icon-lg)" />,
				action: async () => {
					try {
						const status = await getLicenseStatus();
						await openUrl(status.purchase_url);
					} catch (error) {
						console.error("Failed to open Gumroad purchase page", error);
						toast.error("Could not open the license page", {
							description: error instanceof Error ? error.message : "Try again in a moment.",
						});
					}
				},
			},
			{
				id: "open-settings",
				icon: <HugeiconsIcon icon={Settings01Icon} size="var(--icon-lg)" />,
				shortcut: { meta: true, key: "," },
				action: () => openSettings(),
			},
			{
				id: "open-space-settings",
				icon: <HugeiconsIcon icon={Settings01Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: handleOpenSpaceSettings,
			},
			{
				id: "open-license-settings",
				icon: <HugeiconsIcon icon={SquareLock02Icon} size="var(--icon-lg)" />,
				action: () => openSettings("general"),
			},
			{
				id: "open-git-sync-settings",
				icon: <HugeiconsIcon icon={Settings01Icon} size="var(--icon-lg)" />,
				enabled: Boolean(spacePath),
				action: gitSync.openGitSettings,
			},
			{
				id: "open-ai-settings",
				icon: <HugeiconsIcon icon={Settings01Icon} size="var(--icon-lg)" />,
				action: handleOpenAiSettings,
			},
		];
		return resolveCommandShortcuts(
			[
				...baseCommands,
				...aiCommands,
				...editorCommands,
				...noteCollectionCommands,
				...tagRefactorCommands.commands,
			],
			getBinding,
			language,
		);
	}, [
		noteCollectionCommands,
		tagRefactorCommands,
		activeMarkdownTabPath,
		activeFilePath,
		activeTabCanPin,
		activeTabIsPinned,
		activateNextTab,
		activatePreviousTab,
		pinnedFiles,
		aiEnabled,
		attachAllOpenNotesToAi,
		attachCurrentNoteToAi,
		activeDirPath,
		closeActiveTab,
		closeAllTabs,
		handleGitSyncFailure,
		handleCopyOpenNoteAsMarkdown,
		handleDuplicateActiveMarkdown,
		exportPdf,
		exportDocx,
		handleImportFilesFromMenu,
		handleImportFolderFromMenu,
		handleOpenAiSettings,
		handleOpenSpaceSettings,
		handleRevealSpaceFromMenu,
		fileTree,
		closeSpace,
		onCreateSpace,
		onOpenSpace,
		openAgentView,
		openMarkdownTabsLength,
		createDatabaseAndOpen,
		createCanvasInSelectedFolder,
		createNoteInSelectedFolder,
		periodNotesEnabled,
		requestOpenDailyNote,
		requestOpenPeriodNote,
		saveCurrentEditor,
		setCurrentEditorMode,
		handleCreateFromTemplateFromMenu,
		setAiPanelOpen,
		togglePinnedFile,
		setSidebarCollapsed,
		sidebarCollapsed,
		showCollapsibleHeadings,
		showCollapsibleLists,
		spacePath,
		openAllDocsTab,
		openTasksTab,
		openSearchPalette,
		openDatabasesTab,
		openCalendar,
		openConnectionsView,
		openBlankTab,
		splitPaneWithBlank,
		openQuickNoteWindow,
		openQuickSearchWindow,
		openWorkspaceFile,
		gitSync,
		getBinding,
		openSettings,
		openPalette,
		setMovePickerSourcePath,
		tabsLength,
		unpinnedTabsLength,
		toggleActiveTabPinned,
		canGoBack,
		canGoForward,
		goBack,
		goForward,
		language,
	]);
}
