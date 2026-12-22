import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { useQuery } from "@tanstack/react-query";
import {
	Activity,
	Children,
	type ComponentProps,
	type MouseEvent,
	type ReactNode,
	isValidElement,
	memo,
	useCallback,
	useEffect,
	useMemo,
	useState,
} from "react";
import { useTranslation } from "react-i18next";
import {
	useAISidebarContext,
	useFileTreeContext,
	useSpace,
	useUILayoutContext,
} from "../../contexts";
import { useFileTreeSortMode } from "../../hooks/useFileTreeSortMode";
import { useHoverPrefetch } from "../../hooks/useHoverPrefetch";
import { useShortcutBindings } from "../../hooks/useShortcutBindings";
import { useTagRefactor } from "../../hooks/useTagRefactor";
import { FILE_TREE_START_RENAME_EVENT } from "../../lib/appEvents";
import { extractErrorMessage } from "../../lib/errorUtils";
import { scheduleScrollFileTreePathIntoView } from "../../lib/fileTreeScroll";
import { showNativeContextMenu } from "../../lib/nativeContextMenu";
import { allDocsCountQueryOptions, formatAllDocsCountLabel } from "../../lib/navigationPrefetch";
import type { PeriodKind } from "../../lib/periodNotes";
import type { SidebarOrder, SidebarVisibilityKey } from "../../lib/settings/model";
import { formatShortcutForPlatform } from "../../lib/shortcuts/platform";
import { spaceDisplayName } from "../../lib/spaceRegistry";
import type { FsEntry } from "../../lib/tauri";
import { toast } from "../../lib/toast";
import { basename } from "../../utils/path";
import { TagsPane } from "../TagsPane";
import { FileTreePane } from "../filetree";
import { SIDEBAR_ITEM_ICONS } from "./sidebarItemIcons";
import { PinnedFilesPane, RecentFilesPane } from "./RecentFilesPane";
import { SidebarCreateMenu, enabledPeriodItems } from "./SidebarCreateMenu";
import { type SidebarView, type SidebarViewKind, SidebarViewStrip } from "./SidebarViewStrip";
import { useSidebarPaneSlide } from "./useSidebarPaneSlide";
import { SidebarCalendar } from "./calendar/SidebarCalendar";
import type { OpenPeriodNoteAtDate } from "./calendar/useCalendarView";

export interface SidebarContentProps {
	onToggleDir: (dirPath: string) => void;
	onLoadDir: (dirPath: string, force?: boolean) => Promise<void>;
	onExpandAllDirs: () => Promise<void>;
	onCollapseAllDirs: () => void;
	onSelectDir: (dirPath: string) => void;
	onOpenFile: (relPath: string) => void;
	onNewNote: () => void;
	onNewCanvas: () => void;
	newNoteFolder: string;
	onNewFileInDir: (dirPath: string) => void;
	onCreateFromTemplateInDir: (dirPath: string) => void;
	onImportFilesInDir: (dirPath: string) => void;
	onImportFolderInDir: (dirPath: string) => void;
	onImportPathsInDir: (paths: string[], dirPath: string) => void;
	onRequestCreateFolder: (dirPath: string) => Promise<string | null>;
	onDuplicateFile: (path: string) => Promise<string | null>;
	onRenameDir: (dirPath: string, nextName: string, kind: "dir" | "file") => Promise<string | null>;
	onDeletePath: (path: string, kind: "dir" | "file") => Promise<boolean>;
	onMovePath: (
		fromPath: string,
		toDirPath: string,
		kind?: "dir" | "file",
	) => Promise<string | null>;
	onSelectTag: (tag: string) => void;
	onOpenDatabases: (databaseId?: string | null) => void;
	onPrefetchDatabases: (databaseId?: string | null) => void;
	onPrefetchAllDocs: () => void;
	onPrefetchFile: (relPath: string) => void;
	onOpenAllDocs: () => void;
	onOpenTasks: () => void;
	onOpenInbox: () => void;
	onOpenArchive: () => void;
	onOpenConnections: () => void;
	onOpenAgent: () => void;
	spacePath: string | null;
	activeTopSection:
		| "agent"
		| "all-notes"
		| "inbox"
		| "archive"
		| "connections"
		| "databases"
		| "tasks"
		| null;
	onOpenSearch: () => void;
	onOpenPeriodNote: (kind: PeriodKind) => void;
	onOpenPeriodNoteAtDate: OpenPeriodNoteAtDate;
	onOpenQuickNote: () => void;
	onCreateFromTemplate: () => void;
	onGitSyncNow: () => void;
}

function isSpaceContainerEntry(entry: FsEntry, spaceLabel: string): boolean {
	const normalizedSpaceLabel = spaceLabel.trim().toLocaleLowerCase();
	return (
		entry.kind === "dir" &&
		normalizedSpaceLabel.length > 0 &&
		entry.name.trim().toLocaleLowerCase() === normalizedSpaceLabel
	);
}

function folderEntries(entries: FsEntry[] | undefined): FsEntry[] {
	return (entries ?? []).filter((entry) => entry.kind === "dir");
}

function folioTreeRootEntries(
	rootEntries: FsEntry[],
	childrenByDir: Record<string, FsEntry[] | undefined>,
	spaceLabel: string,
): FsEntry[] {
	const spaceContainer = rootEntries.find((entry) => isSpaceContainerEntry(entry, spaceLabel));
	if (!spaceContainer) return folderEntries(rootEntries);
	return folderEntries([
		...rootEntries.filter((entry) => entry !== spaceContainer),
		...(childrenByDir[spaceContainer.rel_path] ?? []),
	]);
}

function AllNotesCountBadge({ inbox = false }: { inbox?: boolean }) {
	const { spacePath } = useSpace();
	const { defaultNewNoteFolder, settingsSpacePath } = useUILayoutContext();
	const enabled = !inbox || Boolean(defaultNewNoteFolder && settingsSpacePath === spacePath);
	const count = useQuery({
		...allDocsCountQueryOptions(inbox ? defaultNewNoteFolder : null),
		enabled,
	});
	const label = formatAllDocsCountLabel(count.data ?? 0);
	return enabled && label ? <span className="sidebarQuickActionCount">{label}</span> : null;
}

function SidebarActionButton({
	icon,
	label,
	onClick,
	active,
	"data-sidebar-key": sidebarKey,
	badge,
}: {
	icon: ComponentProps<typeof HugeiconsIcon>["icon"];
	label: string;
	onClick: () => void;
	active?: boolean;
	"data-sidebar-key"?: SidebarVisibilityKey;
	badge?: ReactNode;
}) {
	return (
		<button
			type="button"
			className="sidebarQuickActionBtn sidebarNavBtn"
			data-sidebar-key={sidebarKey}
			data-active={active ? "true" : undefined}
			aria-label={label}
			aria-pressed={active}
			aria-current={active ? "page" : undefined}
			onClick={onClick}
			title={label}
		>
			<HugeiconsIcon icon={icon} size="var(--icon-lg)" />
			<span className="sidebarQuickActionLabel">{label}</span>
			{badge}
		</button>
	);
}

function OrderedSidebarItems({ children, order }: { children: ReactNode; order: SidebarOrder }) {
	return Children.toArray(children).sort((left, right) => {
		if (
			!isValidElement<{ "data-sidebar-key": SidebarVisibilityKey }>(left) ||
			!isValidElement<{ "data-sidebar-key": SidebarVisibilityKey }>(right)
		)
			return 0;
		return (
			order.indexOf(left.props["data-sidebar-key"]) - order.indexOf(right.props["data-sidebar-key"])
		);
	});
}

export const SidebarContent = memo(function SidebarContent({
	onToggleDir,
	onLoadDir,
	onExpandAllDirs,
	onCollapseAllDirs,
	onSelectDir,
	onOpenFile,
	onNewNote,
	onNewCanvas,
	newNoteFolder,
	onNewFileInDir,
	onCreateFromTemplateInDir,
	onImportFilesInDir,
	onImportFolderInDir,
	onImportPathsInDir,
	onRequestCreateFolder,
	onDuplicateFile,
	onRenameDir,
	onDeletePath,
	onMovePath,
	onSelectTag,
	onOpenDatabases,
	onPrefetchDatabases,
	onPrefetchAllDocs,
	onPrefetchFile,
	onOpenAllDocs,
	onOpenTasks,
	onOpenInbox,
	onOpenArchive,
	onOpenConnections,
	onOpenAgent,
	spacePath,
	activeTopSection,
	onOpenSearch,
	onOpenPeriodNote,
	onOpenPeriodNoteAtDate,
	onOpenQuickNote,
	onCreateFromTemplate,
	onGitSyncNow,
}: SidebarContentProps) {
	const { t } = useTranslation("shell");
	// Contexts
	const { getBinding } = useShortcutBindings();
	const { aiEnabled } = useAISidebarContext();
	const {
		rootEntries,
		childrenByDir,
		expandedDirs,
		activeDirPath,
		activeFilePath,
		pinnedFiles,
		togglePinnedFile,
		itemAppearance,
		sidebarFolderTabs,
		toggleSidebarFolderTab,
		tags,
		people,
		beautifulTags,
		tagAppearance,
		tagsError,
		ensureTagsFresh,
		setTagAppearance,
	} = useFileTreeContext();
	const { openTagMenu } = useTagRefactor();
	const {
		folioMode,
		folioScope,
		defaultNewNoteFolder,
		periodNotesEnabled,
		sidebarOrder,
		setFolioScope,
		sidebarVisibility,
		archiveEnabled,
		settingsSpacePath,
	} = useUILayoutContext();
	const shownScope = folioMode && activeTopSection === null ? folioScope : null;
	const shownFolderPath = shownScope?.kind === "folder" ? shownScope.folderPrefix : null;
	const allNotesSelected = activeTopSection === "all-notes" || shownScope?.kind === "all";
	// Files › Inbox and the Inbox row are one place, so selecting either lights the row.
	const inboxFolderSelected =
		shownFolderPath !== null &&
		settingsSpacePath === spacePath &&
		shownFolderPath === defaultNewNoteFolder;
	const [renamingPath, setRenamingPath] = useState<string | null>(null);
	const [pendingNewNotePath, setPendingNewNotePath] = useState<string | null>(null);
	const [sidebarView, setSidebarView] = useState<SidebarView>({
		kind: "files",
	});
	const fileTreeSort = useFileTreeSortMode({
		onError: (message) => {
			toast.error("Could not update file tree sorting", {
				description: message,
			});
		},
	});
	const newNoteShortcut = getBinding("new-note");
	const searchShortcut = getBinding("open-command-palette") ?? getBinding("quick-open");
	const searchShortcutLabel = searchShortcut ? formatShortcutForPlatform(searchShortcut) : "";
	const searchPlaceholder =
		t("sidebar.searchPlaceholder") !== "sidebar.searchPlaceholder"
			? t("sidebar.searchPlaceholder")
			: t("sidebar.search");
	const newNoteTitle = newNoteFolder
		? t("sidebar.newNoteInFolder", { folder: newNoteFolder })
		: t("sidebar.newNoteInRoot");
	const {
		cancelHoverPrefetch: cancelAllDocsHoverPrefetch,
		hoverPrefetchProps: allDocsHoverPrefetchProps,
	} = useHoverPrefetch(onPrefetchAllDocs);
	const {
		cancelHoverPrefetch: cancelDatabasesHoverPrefetch,
		hoverPrefetchProps: databasesHoverPrefetchProps,
	} = useHoverPrefetch(() => {
		onPrefetchDatabases();
	});
	const spaceLabel = spacePath ? spaceDisplayName(spacePath) : "Glyph";
	const folioSpaceContainerPath = useMemo(() => {
		if (!folioMode) return null;
		return rootEntries.find((entry) => isSpaceContainerEntry(entry, spaceLabel))?.rel_path ?? null;
	}, [folioMode, rootEntries, spaceLabel]);
	const folioRootEntries = useMemo(
		() => folioTreeRootEntries(rootEntries, childrenByDir, spaceLabel),
		[rootEntries, childrenByDir, spaceLabel],
	);
	const folioChildrenByDir = useMemo(() => {
		const next: Record<string, FsEntry[] | undefined> = {};
		for (const [dirPath, entries] of Object.entries(childrenByDir)) {
			next[dirPath] = entries ? folderEntries(entries) : entries;
		}
		return next;
	}, [childrenByDir]);
	useEffect(() => {
		if (!folioMode || !folioSpaceContainerPath) return;
		if (childrenByDir[folioSpaceContainerPath] !== undefined) return;
		void onLoadDir(folioSpaceContainerPath);
	}, [childrenByDir, folioMode, folioSpaceContainerPath, onLoadDir]);

	const handleStartRename = useCallback((path: string) => {
		const nextPath = path.trim();
		if (!nextPath) return;
		setRenamingPath(nextPath);
		setPendingNewNotePath(nextPath);
	}, []);

	useEffect(() => {
		const handleStartRenameEvent = (event: Event) => {
			const customEvent = event as CustomEvent<{ path?: string }>;
			const path = customEvent.detail?.path;
			if (!path) return;
			handleStartRename(path);
		};
		window.addEventListener(FILE_TREE_START_RENAME_EVENT, handleStartRenameEvent);
		return () => window.removeEventListener(FILE_TREE_START_RENAME_EVENT, handleStartRenameEvent);
	}, [handleStartRename]);

	useEffect(() => {
		if (!renamingPath) return;
		return scheduleScrollFileTreePathIntoView(renamingPath, {
			warmupFrames: 2,
		});
	}, [renamingPath]);

	const handleCancelRename = useCallback(() => {
		setRenamingPath(null);
		setPendingNewNotePath(null);
	}, []);

	const handleChangeTagIcon = useCallback(
		async (tag: string, iconName: string | null) => {
			try {
				await setTagAppearance(tag, iconName);
			} catch (error) {
				toast.error("Could not update tag icon", {
					description: extractErrorMessage(error),
				});
				throw error;
			}
		},
		[setTagAppearance],
	);

	const handleCommitDirRename = useCallback(
		async (dirPath: string, nextName: string) => {
			const renamed = await onRenameDir(dirPath, nextName, "dir");
			if (renamed) {
				setRenamingPath(null);
			}
			return renamed !== null;
		},
		[onRenameDir],
	);

	const handleCommitFileRename = useCallback(
		async (path: string, nextName: string) => {
			const renamed = await onRenameDir(path, nextName, "file");
			if (!renamed) return false;
			setRenamingPath(null);
			if (pendingNewNotePath === path) {
				onOpenFile(renamed);
				setPendingNewNotePath(null);
			}
			return true;
		},
		[onOpenFile, onRenameDir, pendingNewNotePath],
	);
	const showAllFolioDocs = useCallback(() => {
		if (!folioMode) return;
		setFolioScope({ kind: "all" });
		onPrefetchAllDocs();
	}, [folioMode, onPrefetchAllDocs, setFolioScope]);

	const handleOpenAllNotes = useCallback(() => {
		onOpenAllDocs();
		showAllFolioDocs();
	}, [onOpenAllDocs, showAllFolioDocs]);
	const activeSidebarView: SidebarView =
		sidebarView.kind === "folder" && !sidebarFolderTabs.includes(sidebarView.path)
			? { kind: "files" }
			: sidebarView;
	const activeFolderPath = activeSidebarView.kind === "folder" ? activeSidebarView.path : null;
	const handleSelectFolioFolder = useCallback(
		(dirPath: string) => {
			onSelectDir(dirPath);
			if (!dirPath) {
				setFolioScope({ kind: "all" });
				return;
			}
			setFolioScope({ kind: "folder", folderPrefix: dirPath });
		},
		[onSelectDir, setFolioScope],
	);
	const handleSidebarViewChange = useCallback(
		(view: SidebarViewKind) => {
			if (
				folioMode &&
				activeSidebarView.kind !== view &&
				(activeSidebarView.kind === "folder" ||
					view === "files" ||
					view === "pinned" ||
					view === "recents")
			) {
				handleSelectFolioFolder("");
			}
			if (activeSidebarView.kind === view) return;
			setSidebarView({ kind: view });
			if (activeSidebarView.kind === "folder" && !folioMode) {
				onSelectDir("");
			}
			if (view === "tags") {
				void ensureTagsFresh();
			}
		},
		[activeSidebarView.kind, ensureTagsFresh, folioMode, handleSelectFolioFolder, onSelectDir],
	);
	const sidebarPaneSlide = useSidebarPaneSlide(activeSidebarView, sidebarFolderTabs);
	const handleSelectSidebarFolder = useCallback(
		(folderPath: string) => {
			if (!sidebarFolderTabs.includes(folderPath)) return;
			setSidebarView({ kind: "folder", path: folderPath });
			if (folioMode) {
				handleSelectFolioFolder(folderPath);
				return;
			}
			onSelectDir(folderPath);
		},
		[folioMode, handleSelectFolioFolder, onSelectDir, sidebarFolderTabs],
	);
	const handleToggleSidebarFolderTab = useCallback(
		async (folderPath: string) => {
			const isRemoving = sidebarFolderTabs.includes(folderPath);
			try {
				await toggleSidebarFolderTab(folderPath);
				if (isRemoving && activeFolderPath === folderPath) {
					handleSidebarViewChange("files");
				}
			} catch (error) {
				toast.error(t("sidebar.folderTabUpdateFailed"), {
					description: extractErrorMessage(error),
				});
			}
		},
		[activeFolderPath, handleSidebarViewChange, sidebarFolderTabs, t, toggleSidebarFolderTab],
	);
	const handleFolderTabContextMenu = useCallback(
		(event: MouseEvent<HTMLButtonElement>, folderPath: string) => {
			void showNativeContextMenu(event, [
				{
					label: t("sidebar.removeFolderTab", {
						folder: basename(folderPath),
					}),
					action: () => void handleToggleSidebarFolderTab(folderPath),
				},
			]).catch((error: unknown) => {
				console.error("Failed to show folder tab context menu", error);
			});
		},
		[handleToggleSidebarFolderTab, t],
	);
	const handleSelectTag = useCallback(
		(tag: string) => {
			if (!folioMode) {
				onSelectTag(tag);
				return;
			}
			setFolioScope({ kind: "tag", tag });
		},
		[folioMode, onSelectTag, setFolioScope],
	);
	const handleSelectPerson = useCallback(
		(handle: string) => {
			if (!folioMode) {
				onSelectTag(handle);
				return;
			}
			setFolioScope({ kind: "person", handle });
		},
		[folioMode, onSelectTag, setFolioScope],
	);

	if (!spacePath) {
		return (
			<div className="sidebarSection sidebarSectionGrow sidebarEmpty">
				<div className="sidebarEmptyTitle">No space open</div>
				<div className="sidebarEmptyHint">Open or create a space to get started.</div>
			</div>
		);
	}

	return (
		<>
			<div className="sidebarSection sidebarSectionGrow">
				<div className="sidebarSectionContent">
					<div className="sidebarTopNavigation">
						<OrderedSidebarItems order={sidebarOrder}>
							{aiEnabled && sidebarVisibility.agent ? (
								<SidebarActionButton
									key="agent"
									data-sidebar-key="agent"
									label={t("sidebar.agent")}
									icon={SIDEBAR_ITEM_ICONS.agent}
									active={activeTopSection === "agent"}
									onClick={onOpenAgent}
								/>
							) : null}
							{sidebarVisibility.newNote || sidebarVisibility.newCanvas ? (
								<div
									key="create"
									className="sidebarCreateRow"
									data-sidebar-key={sidebarVisibility.newNote ? "newNote" : "newCanvas"}
								>
									{sidebarVisibility.newNote ? (
										<button
											type="button"
											className="sidebarQuickActionBtn sidebarNavBtn sidebarNewNoteBtn"
											data-kind="new-note"
											aria-label={t("sidebar.newNote")}
											onClick={onNewNote}
											title={`${newNoteTitle}${
												newNoteShortcut ? ` (${formatShortcutForPlatform(newNoteShortcut)})` : ""
											}`}
										>
											<HugeiconsIcon icon={SIDEBAR_ITEM_ICONS.newNote} size="var(--icon-lg)" />
											<span className="sidebarQuickActionLabel">{t("sidebar.newNote")}</span>
											{newNoteShortcut ? (
												<span className="sidebarQuickActionShortcut">
													{formatShortcutForPlatform(newNoteShortcut)}
												</span>
											) : null}
										</button>
									) : null}
									<span className="sidebarCreateDivider" aria-hidden="true" />
									<SidebarCreateMenu
										showCanvas={sidebarVisibility.newCanvas}
										onNewCanvas={onNewCanvas}
										onOpenPeriodNote={onOpenPeriodNote}
										onOpenQuickNote={onOpenQuickNote}
										onCreateFromTemplate={onCreateFromTemplate}
										getBinding={getBinding}
									/>
								</div>
							) : null}
							{sidebarVisibility.inbox ? (
								<SidebarActionButton
									key="inbox"
									data-sidebar-key="inbox"
									badge={<AllNotesCountBadge inbox />}
									label={t("sidebar.inbox")}
									icon={SIDEBAR_ITEM_ICONS.inbox}
									onClick={onOpenInbox}
									active={activeTopSection === "inbox" || inboxFolderSelected}
								/>
							) : null}
							{sidebarVisibility.archive && archiveEnabled && settingsSpacePath === spacePath ? (
								<SidebarActionButton
									key="archive"
									data-sidebar-key="archive"
									label={t("sidebar.archive")}
									icon={SIDEBAR_ITEM_ICONS.archive}
									onClick={onOpenArchive}
									active={activeTopSection === "archive"}
								/>
							) : null}
							{sidebarVisibility.allNotes ? (
								<button
									key="allNotes"
									type="button"
									className="sidebarQuickActionBtn sidebarNavBtn"
									data-sidebar-key="allNotes"
									data-active={allNotesSelected ? "true" : "false"}
									aria-label={t("sidebar.allNotes")}
									aria-pressed={allNotesSelected}
									aria-current={allNotesSelected ? "page" : undefined}
									onClick={() => {
										cancelAllDocsHoverPrefetch();
										handleOpenAllNotes();
									}}
									{...allDocsHoverPrefetchProps}
									onFocus={onPrefetchAllDocs}
									title={t("sidebar.allNotes")}
								>
									<HugeiconsIcon icon={SIDEBAR_ITEM_ICONS.allNotes} size="var(--icon-lg)" />
									<span className="sidebarQuickActionLabel">{t("sidebar.allNotes")}</span>
									<AllNotesCountBadge />
								</button>
							) : null}
							{sidebarVisibility.databases ? (
								<button
									key="databases"
									type="button"
									className="sidebarQuickActionBtn sidebarNavBtn"
									data-sidebar-key="databases"
									data-active={activeTopSection === "databases" ? "true" : "false"}
									aria-label={t("sidebar.collections")}
									aria-pressed={activeTopSection === "databases"}
									aria-current={activeTopSection === "databases" ? "page" : undefined}
									onClick={() => {
										cancelDatabasesHoverPrefetch();
										onOpenDatabases();
									}}
									{...databasesHoverPrefetchProps}
									onFocus={() => onPrefetchDatabases()}
									title={t("sidebar.collections")}
								>
									<HugeiconsIcon icon={SIDEBAR_ITEM_ICONS.databases} size="var(--icon-lg)" />
									<span className="sidebarQuickActionLabel">{t("sidebar.collections")}</span>
								</button>
							) : null}
							{sidebarVisibility.tasks ? (
								<SidebarActionButton
									key="tasks"
									data-sidebar-key="tasks"
									label={t("sidebar.tasks")}
									icon={SIDEBAR_ITEM_ICONS.tasks}
									onClick={onOpenTasks}
									active={activeTopSection === "tasks"}
								/>
							) : null}
							{sidebarVisibility.connections ? (
								<button
									key="connections"
									type="button"
									className="sidebarQuickActionBtn sidebarNavBtn"
									data-sidebar-key="connections"
									data-active={activeTopSection === "connections" ? "true" : "false"}
									aria-label={t("sidebar.connections")}
									aria-pressed={activeTopSection === "connections"}
									aria-current={activeTopSection === "connections" ? "page" : undefined}
									onClick={onOpenConnections}
									title={t("sidebar.connections")}
								>
									<HugeiconsIcon icon={SIDEBAR_ITEM_ICONS.connections} size="var(--icon-lg)" />
									<span className="sidebarQuickActionLabel">{t("sidebar.connections")}</span>
								</button>
							) : null}
							{sidebarVisibility.search ? (
								<button
									key="search"
									type="button"
									className="sidebarSearchBar"
									data-sidebar-key="search"
									aria-label={t("sidebar.search")}
									title={
										searchShortcutLabel
											? `${t("sidebar.search")} (${searchShortcutLabel})`
											: t("sidebar.search")
									}
									onClick={onOpenSearch}
								>
									<HugeiconsIcon
										icon={SIDEBAR_ITEM_ICONS.search}
										size="var(--icon-sm)"
										className="sidebarSearchBarIcon"
										aria-hidden="true"
									/>
									<span className="sidebarSearchBarLabel">{searchPlaceholder}</span>
									{searchShortcutLabel ? (
										<span className="sidebarSearchBarShortcut" aria-hidden="true">
											{searchShortcutLabel}
										</span>
									) : null}
								</button>
							) : null}
							{sidebarVisibility.quickNote ? (
								<SidebarActionButton
									key="quickNote"
									data-sidebar-key="quickNote"
									label={t("sidebar.quickNote")}
									icon={SIDEBAR_ITEM_ICONS.quickNote}
									onClick={onOpenQuickNote}
								/>
							) : null}
							{sidebarVisibility.templates ? (
								<SidebarActionButton
									key="templates"
									data-sidebar-key="templates"
									label={t("sidebar.templates")}
									icon={SIDEBAR_ITEM_ICONS.templates}
									onClick={onCreateFromTemplate}
								/>
							) : null}
							{sidebarVisibility.gitSync ? (
								<SidebarActionButton
									key="gitSync"
									data-sidebar-key="gitSync"
									label={t("sidebar.gitSync")}
									icon={SIDEBAR_ITEM_ICONS.gitSync}
									onClick={onGitSyncNow}
								/>
							) : null}
							{sidebarVisibility.periodNotes ? (
								<div
									key="periodNotes"
									className="sidebarNavRow"
									data-sidebar-key="periodNotes"
									data-section="period-notes"
								>
									{enabledPeriodItems(periodNotesEnabled).map((item) => (
										<SidebarActionButton
											key={item.kind}
											label={t(item.labelKey)}
											icon={item.icon}
											onClick={() => onOpenPeriodNote(item.kind)}
										/>
									))}
								</div>
							) : null}
						</OrderedSidebarItems>
						<SidebarViewStrip
							view={activeSidebarView}
							folderTabs={sidebarFolderTabs}
							folderIcons={itemAppearance}
							sortMode={fileTreeSort.sortMode}
							onSortModeChange={(sortMode) => {
								void fileTreeSort.setSortMode(sortMode);
							}}
							onSelectView={(nextView) => {
								sidebarPaneSlide.slideTo({ kind: nextView });
								handleSidebarViewChange(nextView);
							}}
							onSelectFolder={(folderPath) => {
								sidebarPaneSlide.slideTo({ kind: "folder", path: folderPath });
								handleSelectSidebarFolder(folderPath);
							}}
							onFolderContextMenu={handleFolderTabContextMenu}
							onExpandAllDirs={() => {
								void onExpandAllDirs();
							}}
							onCollapseAllDirs={onCollapseAllDirs}
						/>
					</div>
					<div className="sidebarViewContent" ref={sidebarPaneSlide.paneRef}>
						<Activity
							mode={
								activeSidebarView.kind === "files" || activeSidebarView.kind === "folder"
									? "visible"
									: "hidden"
							}
						>
							<section
								className="sidebarStackItem sidebarStackItemGrow sidebarViewPanel"
								data-section="files"
								id="sidebar-files-panel"
								role="tabpanel"
								aria-labelledby={
									activeSidebarView.kind === "folder"
										? `sidebar-folder-tab-${sidebarFolderTabs.indexOf(activeSidebarView.path) + 1}`
										: "sidebar-files-tab"
								}
							>
								<FileTreePane
									key={
										activeSidebarView.kind === "folder"
											? `folder:${activeSidebarView.path}`
											: "files"
									}
									rootEntries={folioMode ? folioRootEntries : rootEntries}
									childrenByDir={folioMode ? folioChildrenByDir : childrenByDir}
									expandedDirs={expandedDirs}
									activeFilePath={folioMode ? null : activeFilePath}
									activeDirPath={folioMode ? shownFolderPath : activeDirPath}
									onToggleDir={onToggleDir}
									onLoadDir={onLoadDir}
									onSelectDir={folioMode ? handleSelectFolioFolder : onSelectDir}
									onOpenFile={onOpenFile}
									onPrefetchFile={onPrefetchFile}
									onNewFileInDir={onNewFileInDir}
									onCreateFromTemplateInDir={onCreateFromTemplateInDir}
									onImportFilesInDir={onImportFilesInDir}
									onImportFolderInDir={onImportFolderInDir}
									onImportPathsInDir={onImportPathsInDir}
									onRequestCreateFolder={onRequestCreateFolder}
									onDuplicateFile={onDuplicateFile}
									onDeletePath={onDeletePath}
									renamingPath={renamingPath}
									onStartRename={handleStartRename}
									onCancelRename={handleCancelRename}
									onCommitFileRename={handleCommitFileRename}
									onCommitDirRename={handleCommitDirRename}
									onMovePath={onMovePath}
									initialFocusedDirPath={
										activeSidebarView.kind === "folder" ? activeSidebarView.path : null
									}
									onExitFocusedDir={
										activeSidebarView.kind === "folder"
											? () => handleSidebarViewChange("files")
											: undefined
									}
									sidebarFolderTabs={sidebarFolderTabs}
									onToggleSidebarFolderTab={handleToggleSidebarFolderTab}
									pinnedFiles={folioMode ? [] : pinnedFiles}
									onTogglePinnedFile={togglePinnedFile}
								/>
							</section>
						</Activity>
						<Activity mode={activeSidebarView.kind === "pinned" ? "visible" : "hidden"}>
							<section
								className="sidebarStackItem sidebarStackItemGrow sidebarViewPanel"
								data-section="pinned"
								id="sidebar-pinned-panel"
								role="tabpanel"
								aria-labelledby="sidebar-pinned-tab"
							>
								<PinnedFilesPane
									pinnedFiles={pinnedFiles}
									activeFilePath={activeFilePath}
									onOpenFile={onOpenFile}
								/>
							</section>
						</Activity>
						<Activity mode={activeSidebarView.kind === "recents" ? "visible" : "hidden"}>
							<section
								className="sidebarStackItem sidebarStackItemGrow sidebarViewPanel"
								data-section="recents"
								id="sidebar-recents-panel"
								role="tabpanel"
								aria-labelledby="sidebar-recents-tab"
							>
								<RecentFilesPane
									spacePath={spacePath}
									activeFilePath={activeFilePath}
									onOpenFile={onOpenFile}
								/>
							</section>
						</Activity>
						<Activity mode={activeSidebarView.kind === "tags" ? "visible" : "hidden"}>
							<section
								className="sidebarStackItem sidebarStackItemGrow sidebarViewPanel"
								data-section="tags"
								id="sidebar-tags-panel"
								role="tabpanel"
								aria-labelledby="sidebar-tags-tab"
							>
								<TagsPane
									tags={tags}
									people={people}
									selectedTag={shownScope?.kind === "tag" ? shownScope.tag : null}
									selectedPerson={shownScope?.kind === "person" ? shownScope.handle : null}
									onSelectTag={handleSelectTag}
									onSelectPerson={handleSelectPerson}
									beautifulTags={beautifulTags}
									tagAppearance={tagAppearance}
									tagsError={tagsError}
									onChangeTagIcon={handleChangeTagIcon}
									onTagContextMenu={openTagMenu}
								/>
							</section>
						</Activity>
					</div>
					{sidebarVisibility.calendar ? (
						<SidebarCalendar
							onOpenPeriodNoteAtDate={onOpenPeriodNoteAtDate}
							onOpenFile={onOpenFile}
						/>
					) : null}
				</div>
			</div>
		</>
	);
});
