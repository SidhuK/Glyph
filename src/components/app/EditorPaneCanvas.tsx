import {
	type Dispatch,
	type ReactNode,
	type SetStateAction,
	Suspense,
	lazy,
	memo,
	useCallback,
	useState,
} from "react";
import { useAISidebarContext, useSpace, useUILayoutContext } from "../../contexts";
import {
	ACTIVITY_TIMELINE_TAB_ID,
	ARCHIVE_TAB_ID,
	INBOX_TAB_ID,
	isNotesHome,
} from "../../lib/activityTimeline";
import { AGENT_VIEW_TAB_ID } from "../../lib/agentView";
import type { DatabasesOpenRequest } from "../../lib/database/openDatabasesRequest";
import { DATABASES_TAB_ID } from "../../lib/databases";
import {
	getPrefetchedDatabaseDocument,
	getPrefetchedNote,
	prefetchDatabasesLanding,
	prefetchNote,
} from "../../lib/navigationPrefetch";
import { SPACE_CONNECTIONS_TAB_ID } from "../../lib/spaceConnections";
import { holdStartupReveal } from "../../lib/startupReveal";
import { TASKS_TAB_ID } from "../../lib/tasks";
import type { FsEntry, GitCommitDiff } from "../../lib/tauri";
import { isExcalidrawPath, isMarkdownPath, isPdfPath } from "../../utils/path";
import { onWindowDragMouseDown } from "../../utils/window";
import type { CreateMarkdownFileOptions, ExtractToNoteActions } from "../editor/types";
import { prefetchNotesHome } from "../home/homeQueries";
import { CanvasPaneAwait } from "./CanvasPaneAwait";
import { TabBar } from "./TabBar";
import {
	loadActivityTimelinePane,
	loadDatabasesPane,
	loadMarkdownEditorPane,
	loadNotesHome,
	loadTasksPane,
} from "./prefetchablePanes";
import type { WorkspaceEditorPane } from "./useTabManager";

const MarkdownEditorPane = lazy(loadMarkdownEditorPane);
const DatabasesPane = lazy(loadDatabasesPane);
const ActivityTimelinePane = lazy(loadActivityTimelinePane);
const NotesHome = lazy(loadNotesHome);
const TasksPane = lazy(loadTasksPane);
const AIPanel = lazy(() =>
	holdStartupReveal(
		import("../ai/AIPanel").then((module) => ({
			default: module.AIPanel,
		})),
	),
);
const SpaceConnectionsView = lazy(() =>
	holdStartupReveal(
		import("../connections/SpaceConnectionsView").then((module) => ({
			default: module.SpaceConnectionsView,
		})),
	),
);
const ExcalidrawCanvasPane = lazy(() =>
	holdStartupReveal(
		import("../excalidraw/ExcalidrawCanvasPane").then((module) => ({
			default: module.ExcalidrawCanvasPane,
		})),
	),
);

const PdfReaderPane = lazy(() =>
	holdStartupReveal(
		import("../pdf/PdfReaderPane").then((module) => ({
			default: module.PdfReaderPane,
		})),
	),
);

interface EditorPaneCanvasProps {
	pane: WorkspaceEditorPane;
	focused: boolean;
	allowWindowDrag: boolean;
	childrenByDir: Record<string, FsEntry[] | undefined>;
	emptyState: ReactNode;
	createMarkdownFileAtPath: (options: CreateMarkdownFileOptions) => Promise<string | null>;
	onRenameFile: (path: string, nextName: string) => Promise<string | null>;
	onOpenFile: (relPath: string) => Promise<void>;
	onBrowseFile: (relPath: string) => Promise<void>;
	onOpenFileInNewTab: (relPath: string) => Promise<void>;
	onOpenDailyNote: () => void;
	onNewNote: () => void;
	onStartRenamePath: (path: string) => void;
	onNavigateBreadcrumbPath: (dirPath: string) => void;
	onLoadBreadcrumbDir: (dirPath: string) => Promise<void>;
	onSelectTab: (tabId: string) => void;
	onCloseTab: (tabId: string) => void;
	onToggleTabPinned: (tabId: string) => void;
	onReorderTabs: (fromTabId: string, toTabId: string) => void;
	onOpenBlankTab: (paneId: string) => void;
	onGoBack: (paneId: string) => void;
	onGoForward: (paneId: string) => void;
	setDirtyByPath: Dispatch<SetStateAction<Record<string, boolean>>>;
	onInfoSidebarOpenChange: (open: boolean) => void;
	databasesOpenRequest: DatabasesOpenRequest;
}

export const EditorPaneCanvas = memo(function EditorPaneCanvas({
	pane,
	focused,
	allowWindowDrag,
	childrenByDir,
	emptyState,
	createMarkdownFileAtPath,
	onRenameFile,
	onOpenFile,
	onBrowseFile,
	onOpenFileInNewTab,
	onOpenDailyNote,
	onNewNote,
	onStartRenamePath,
	onNavigateBreadcrumbPath,
	onLoadBreadcrumbDir,
	onSelectTab,
	onCloseTab,
	onToggleTabPinned,
	onReorderTabs,
	onOpenBlankTab,
	onGoBack,
	onGoForward,
	setDirtyByPath,
	onInfoSidebarOpenChange,
	databasesOpenRequest,
}: EditorPaneCanvasProps) {
	const { spacePath } = useSpace();
	const { zenMode, folioMode, templateFolder } = useUILayoutContext();
	const handlePrefetchTab = useCallback(
		(target: string | null) => {
			if (!target) return;
			if (isMarkdownPath(target)) {
				void loadMarkdownEditorPane();
				prefetchNote(target);
			} else if (target === ACTIVITY_TIMELINE_TAB_ID) {
				void loadNotesHome();
				prefetchNotesHome(templateFolder);
			} else if (target === DATABASES_TAB_ID) {
				void loadDatabasesPane();
				void prefetchDatabasesLanding(databasesOpenRequest.databaseId);
			} else if (target === TASKS_TAB_ID) {
				void loadTasksPane();
			}
		},
		[databasesOpenRequest.databaseId, templateFolder],
	);

	const viewerPath = pane.activeTabPath;
	const showsNotesHome = isNotesHome(viewerPath, folioMode);
	const content = showsNotesHome ? (
		<Suspense fallback={<CanvasPaneAwait variant="home" />}>
			<NotesHome
				key={spacePath}
				focused={focused}
				onOpenFile={onBrowseFile}
				onOpenDailyNote={onOpenDailyNote}
				onNewNote={onNewNote}
			/>
		</Suspense>
	) : viewerPath ? (
		<EditorPaneContent
			key={pane.activeTabId}
			viewerPath={viewerPath}
			focused={focused}
			createMarkdownFileAtPath={createMarkdownFileAtPath}
			onRenameFile={onRenameFile}
			onOpenFile={onOpenFile}
			onBrowseFile={onBrowseFile}
			onOpenFileInNewTab={onOpenFileInNewTab}
			setDirtyByPath={setDirtyByPath}
			onInfoSidebarOpenChange={onInfoSidebarOpenChange}
			databasesOpenRequest={databasesOpenRequest}
		/>
	) : null;

	return (
		<div
			className="canvasPaneHost"
			data-editor-pane-id={pane.id}
			data-space-connections={viewerPath === SPACE_CONNECTIONS_TAB_ID ? "true" : undefined}
			data-notes-home={showsNotesHome ? "true" : undefined}
			data-all-docs={
				viewerPath === INBOX_TAB_ID ||
				viewerPath === ARCHIVE_TAB_ID ||
				viewerPath === TASKS_TAB_ID
					? "true"
					: undefined
			}
			data-databases={viewerPath === DATABASES_TAB_ID ? "true" : undefined}
		>
			{!zenMode && pane.tabs.length > 0 ? (
				<div className="mainTabBarTransition">
					<TabBar
						paneId={pane.id}
						tabs={pane.tabs}
						childrenByDir={childrenByDir}
						activeTabId={pane.activeTabId}
						activeTabPath={pane.activeTabPath}
						useWindowBackground={!content}
						allowWindowDrag={allowWindowDrag}
						canGoBack={pane.canGoBack}
						canGoForward={pane.canGoForward}
						onGoBack={() => onGoBack(pane.id)}
						onGoForward={() => onGoForward(pane.id)}
						onOpenBlankTab={() => onOpenBlankTab(pane.id)}
						onPrefetchTab={handlePrefetchTab}
						onNavigateBreadcrumbPath={onNavigateBreadcrumbPath}
						onLoadBreadcrumbDir={onLoadBreadcrumbDir}
						onOpenBreadcrumbFile={onOpenFile}
						onRenameFile={onRenameFile}
						onSelectTab={onSelectTab}
						onCloseTab={onCloseTab}
						onToggleTabPinned={onToggleTabPinned}
						onStartRenamePath={onStartRenamePath}
						onReorder={onReorderTabs}
					/>
				</div>
			) : (
				<div
					aria-hidden="true"
					className="mainTabsEmptyDragRegion"
					data-zen-mode={zenMode ? "true" : undefined}
					data-tauri-drag-region={allowWindowDrag ? "" : undefined}
					onMouseDown={allowWindowDrag ? onWindowDragMouseDown : undefined}
				/>
			)}
			{content ?? <div className="mainEmptyState">{emptyState}</div>}
		</div>
	);
});

interface EditorPaneContentProps {
	viewerPath: string;
	focused: boolean;
	createMarkdownFileAtPath: EditorPaneCanvasProps["createMarkdownFileAtPath"];
	onRenameFile: EditorPaneCanvasProps["onRenameFile"];
	onOpenFile: EditorPaneCanvasProps["onOpenFile"];
	onBrowseFile: EditorPaneCanvasProps["onBrowseFile"];
	onOpenFileInNewTab: EditorPaneCanvasProps["onOpenFileInNewTab"];
	setDirtyByPath: EditorPaneCanvasProps["setDirtyByPath"];
	onInfoSidebarOpenChange: EditorPaneCanvasProps["onInfoSidebarOpenChange"];
	databasesOpenRequest: DatabasesOpenRequest;
}

function EditorPaneContent({
	viewerPath,
	focused,
	createMarkdownFileAtPath,
	onRenameFile,
	onOpenFile,
	onBrowseFile,
	onOpenFileInNewTab,
	setDirtyByPath,
	onInfoSidebarOpenChange,
	databasesOpenRequest,
}: EditorPaneContentProps) {
	const { aiEnabled, aiPanelOpen } = useAISidebarContext();
	const { spacePath } = useSpace();
	// A version belongs to the note it was opened from, so it closes when the tab shows another note.
	const [gitDiff, setGitDiff] = useState<GitCommitDiff | null>(null);
	const [gitDiffPath, setGitDiffPath] = useState(viewerPath);
	if (gitDiffPath !== viewerPath) {
		setGitDiffPath(viewerPath);
		setGitDiff(null);
	}
	const handleDirtyChange = useCallback(
		(dirty: boolean) =>
			setDirtyByPath((previous) =>
				previous[viewerPath] === dirty ? previous : { ...previous, [viewerPath]: dirty },
			),
		[setDirtyByPath, viewerPath],
	);

	if (viewerPath === INBOX_TAB_ID || viewerPath === ARCHIVE_TAB_ID) {
		return (
			<Suspense fallback={<CanvasPaneAwait variant="all-docs" />}>
				<ActivityTimelinePane
					key={viewerPath}
					kind={viewerPath === INBOX_TAB_ID ? "inbox" : "archive"}
					onOpenFile={onBrowseFile}
				/>
			</Suspense>
		);
	}
	if (viewerPath === TASKS_TAB_ID) {
		return (
			<Suspense fallback={<CanvasPaneAwait variant="all-docs" />}>
				<TasksPane key={spacePath ?? ""} onOpenFile={onBrowseFile} />
			</Suspense>
		);
	}
	if (viewerPath === DATABASES_TAB_ID) {
		const initialDatabaseId = databasesOpenRequest.databaseId;
		return (
			<Suspense fallback={<CanvasPaneAwait variant="databases" />}>
				<DatabasesPane
					onOpenFile={onBrowseFile}
					onRenameNotePath={onRenameFile}
					databasesOpenRequest={databasesOpenRequest}
					initialDocument={
						initialDatabaseId ? getPrefetchedDatabaseDocument(initialDatabaseId) : null
					}
				/>
			</Suspense>
		);
	}
	if (viewerPath === SPACE_CONNECTIONS_TAB_ID) {
		return (
			<Suspense fallback={<CanvasPaneAwait variant="connections" />}>
				<SpaceConnectionsView />
			</Suspense>
		);
	}
	if (viewerPath === AGENT_VIEW_TAB_ID) {
		if (!aiEnabled) return null;
		return (
			<Suspense fallback={<div className="aiAgentView" />}>
				<div className="aiAgentView">
					<AIPanel surface="agent" />
				</div>
			</Suspense>
		);
	}
	if (isExcalidrawPath(viewerPath)) {
		return (
			<Suspense fallback={<div className="canvasPaneAwait" aria-busy="true" />}>
				<ExcalidrawCanvasPane
					relPath={viewerPath}
					active={focused && !aiPanelOpen}
					onOpenNote={onOpenFileInNewTab}
					onDirtyChange={handleDirtyChange}
				/>
			</Suspense>
		);
	}
	if (isPdfPath(viewerPath)) {
		return (
			<Suspense fallback={<div className="canvasPaneAwait" aria-busy="true" />}>
				<PdfReaderPane relPath={viewerPath} onDirtyChange={handleDirtyChange} />
			</Suspense>
		);
	}
	if (!isMarkdownPath(viewerPath)) return null;

	const extractToNoteActions = {
		createMarkdownFile: createMarkdownFileAtPath,
		openNote: onOpenFile,
		openNoteInNewTab: onOpenFileInNewTab,
	} satisfies ExtractToNoteActions;

	return (
		<Suspense fallback={<div className="canvasPaneAwait" aria-busy="true" />}>
			<MarkdownEditorPane
				relPath={viewerPath}
				initialDoc={getPrefetchedNote(viewerPath)}
				extractToNoteActions={extractToNoteActions}
				active={focused}
				onInfoSidebarOpenChange={focused ? onInfoSidebarOpenChange : undefined}
				gitDiff={gitDiff}
				onGitDiffChange={setGitDiff}
				onDirtyChange={handleDirtyChange}
			/>
		</Suspense>
	);
}
