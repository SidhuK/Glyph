import { useCallback, useEffect, useRef } from "react";
import {
	isExcalidrawPath,
	isMarkdownPath,
	isPdfPath,
	normalizeRelPath,
	parentDir,
} from "../utils/path";
import { i18n } from "../i18n";
import { renameMeetingNotePaths } from "./appleCalendar";
import { invalidateCalendarPrefetch } from "./calendarActivity";
import { extractErrorMessage } from "./errorUtils";
import { EXCALIDRAW_DOCUMENT_QUERY_ROOT } from "./excalidrawDocument";
import { PDF_DOCUMENT_QUERY_ROOT } from "./pdfDocument";
import {
	invalidateAllDocsPrefetch,
	invalidateDatabasePrefetch,
	invalidateNoteListsPrefetch,
	invalidatePrefetchedNote,
	invalidateTaskSummariesPrefetch,
	navigationQueryKeys,
} from "./navigationPrefetch";
import { queryClient } from "./queryClient";
import { updateRecentFilesForPathChange } from "./settings";
import { renameTasksExcludedFolder } from "./tasksExcludedFolders";
import { useTauriEvent } from "./tauriEvents";
import { toast } from "./toast";

export type SpaceChange =
	| {
			kind: "content" | "create";
			space_path: string;
			rel_path: string;
	  }
	| {
			kind: "remove";
			space_path: string;
			rel_path: string;
			recursive: boolean;
	  }
	| {
			kind: "rename";
			space_path: string;
			from_path: string;
			to_path: string;
			recursive: boolean;
	  }
	| {
			kind: "batch";
			space_path: string;
			changes: SpaceChange[];
	  };

export interface SpaceChangeHost {
	spacePath: string | null;
	refreshLoadedDirs: (refresh: TreeRefresh) => Promise<void>;
	closeTabsForPathRemoval: (path: string, recursive: boolean) => void;
	renameTabsForPath: (fromPath: string, toPath: string, recursive: boolean) => void;
	renamePinnedPath: (fromPath: string, toPath: string) => Promise<void>;
	deletePinnedPath: (path: string) => Promise<void>;
	renameSidebarFolderPath: (fromPath: string, toPath: string, recursive: boolean) => Promise<void>;
	deleteSidebarFolderPath: (path: string, recursive: boolean) => Promise<void>;
	refreshTags: () => Promise<void>;
}

const BATCH_MS = 50;
const NOTE_EDIT_REFRESH_INTERVAL_MS = 3000;
const previewInvalidators = new Set<(path: string, removed: boolean) => void>();
const openNoteListeners = new Set<(path: string) => void>();
let host: SpaceChangeHost | null = null;
let noteEditTimer: number | null = null;
let pendingNoteEditTree: TreeRefresh | null = null;

export function registerPreviewInvalidator(
	fn: (path: string, removed: boolean) => void,
): () => void {
	previewInvalidators.add(fn);
	return () => {
		previewInvalidators.delete(fn);
	};
}

export function subscribeOpenNoteContent(fn: (path: string) => void): () => void {
	openNoteListeners.add(fn);
	return () => {
		openNoteListeners.delete(fn);
	};
}

export interface TreeRefresh {
	dirs: Set<string>;
	removed: Set<string>;
	/** The watcher missed events, so every cached dir may be stale. */
	all: boolean;
}

function createTreeRefresh(): TreeRefresh {
	return { dirs: new Set(), removed: new Set(), all: false };
}

// The host refreshes only dirs it has cached, so a path that is not a loaded dir is a
// no-op. Removed paths are evicted from its cache instead of being refreshed.
function addTreeChange(tree: TreeRefresh, relPath: string, removed: boolean): void {
	tree.dirs.add("");
	tree.dirs.add(parentDir(relPath));
	if (removed) tree.removed.add(relPath);
	else tree.dirs.add(relPath);
}

function invalidatePath(path: string, removed: boolean): void {
	invalidatePrefetchedNote(path);
	void queryClient.invalidateQueries({
		queryKey: navigationQueryKeys.noteScans(),
		predicate: ({ queryKey }) =>
			typeof queryKey[2] === "string" &&
			(queryKey[2] === path || queryKey[2].startsWith(`${path}/`)),
	});
	for (const fn of previewInvalidators) fn(path, removed);
	// Open canvases keep their scene forever, so an outside write (an AI agent, git) must refetch.
	if (!removed && (isExcalidrawPath(path) || isPdfPath(path))) {
		void queryClient.invalidateQueries({
			queryKey: isPdfPath(path) ? PDF_DOCUMENT_QUERY_ROOT : EXCALIDRAW_DOCUMENT_QUERY_ROOT,
			predicate: ({ queryKey }) => queryKey[2] === path,
		});
	}
}

// Space-wide lists are refetched once per batch; per-change calls would cancel and
// restart every mounted list (and all its loaded pages) once for each changed note.
function invalidateSpaceWide(
	current: SpaceChangeHost,
	tree: TreeRefresh,
	invalidateLists: () => void,
): void {
	void current.refreshLoadedDirs(tree);
	void current.refreshTags();
	void queryClient.invalidateQueries({ queryKey: ["navigation", "archived-paths"] });
	void queryClient.invalidateQueries({ queryKey: ["navigation", "search"] });
	invalidateTaskSummariesPrefetch();
	invalidateCalendarPrefetch();
	invalidateLists();
	invalidateDatabasePrefetch();
	for (const list of ["collection-folders", "task-notes", "task-folders"]) {
		void queryClient.invalidateQueries({ queryKey: [...navigationQueryKeys.all, list] });
	}
	void queryClient.invalidateQueries({ queryKey: ["unlinked-mentions"] });
}

function isNoteEdit(change: SpaceChange): boolean {
	if (change.kind === "batch") return change.changes.every(isNoteEdit);
	return change.kind === "content" && isMarkdownPath(change.rel_path);
}

function takePendingNoteEdits(tree: TreeRefresh): TreeRefresh {
	for (const dir of pendingNoteEditTree?.dirs ?? []) tree.dirs.add(dir);
	pendingNoteEditTree = null;
	return tree;
}

function refreshAfterNoteEdits(tree: TreeRefresh): void {
	const merged = takePendingNoteEdits(tree);
	if (noteEditTimer !== null) {
		pendingNoteEditTree = merged;
		return;
	}
	if (!host) return;
	invalidateSpaceWide(host, merged, invalidateNoteListsPrefetch);
	noteEditTimer = window.setTimeout(() => {
		noteEditTimer = null;
		if (pendingNoteEditTree) refreshAfterNoteEdits(pendingNoteEditTree);
	}, NOTE_EDIT_REFRESH_INTERVAL_MS);
}

function stopNoteEditRefreshes(): void {
	if (noteEditTimer !== null) window.clearTimeout(noteEditTimer);
	noteEditTimer = null;
	pendingNoteEditTree = null;
}

async function syncRecentFilesForPathChange(
	change: Parameters<typeof updateRecentFilesForPathChange>[0],
): Promise<void> {
	await updateRecentFilesForPathChange(change);
	await queryClient.invalidateQueries({
		queryKey: ["settings", "recent-files"],
	});
}

export function applySpaceChange(change: SpaceChange): void {
	const current = host;
	if (!current) return;
	const tree = createTreeRefresh();
	if (applyChange(change, current, tree)) {
		invalidateSpaceWide(current, tree, invalidateAllDocsPrefetch);
	}
}

function applyChange(change: SpaceChange, current: SpaceChangeHost, tree: TreeRefresh): boolean {
	if (!current.spacePath || change.space_path !== current.spacePath) return false;
	if (change.kind === "batch") {
		let applied = false;
		for (const child of change.changes) applied = applyChange(child, current, tree) || applied;
		return applied;
	}
	// Embeds resolve targets by name, so any structural change can retarget them.
	void queryClient.invalidateQueries({
		queryKey: ["navigation", "wiki-embed"],
		predicate: (query) => {
			if (change.kind !== "content") return true;
			// The source path is unknown until a read finishes, so in-flight and failed reads retry too.
			if (query.state.fetchStatus === "fetching" || query.state.status === "error") return true;
			const data: unknown = query.state.data;
			return (
				typeof data === "object" &&
				data !== null &&
				"path" in data &&
				data.path === normalizeRelPath(change.rel_path)
			);
		},
	});
	if (change.kind === "rename") {
		const from = normalizeRelPath(change.from_path);
		const to = normalizeRelPath(change.to_path);
		addTreeChange(tree, from, true);
		addTreeChange(tree, to, false);
		current.renameTabsForPath(from, to, change.recursive);
		void current.renamePinnedPath(from, to);
		void current.renameSidebarFolderPath(from, to, change.recursive);
		if (change.recursive) {
			renameTasksExcludedFolder(change.space_path, from, to).catch((error: unknown) => {
				toast.error(i18n.t("shell:tasks.excludedFolderRenameFailed"), {
					description: extractErrorMessage(error),
				});
			});
		}
		renameMeetingNotePaths(change.space_path, from, to).catch((error: unknown) => {
			toast.error(i18n.t("shell:calendar.events.folderRenameFailed"), {
				description: extractErrorMessage(error),
			});
		});
		void syncRecentFilesForPathChange({
			kind: "rename",
			spacePath: change.space_path,
			fromPath: from,
			toPath: to,
			recursive: change.recursive,
		});
		invalidatePath(from, true);
		invalidatePath(to, false);
		for (const fn of openNoteListeners) fn(to);
		return true;
	}
	const path = normalizeRelPath(change.rel_path);
	// An empty path is the space root: the watcher rescanned after dropped events.
	if (!path) {
		tree.all = true;
		void queryClient.invalidateQueries({ queryKey: navigationQueryKeys.noteScans() });
		for (const queryKey of [EXCALIDRAW_DOCUMENT_QUERY_ROOT, PDF_DOCUMENT_QUERY_ROOT]) {
			void queryClient.invalidateQueries({
				queryKey,
				predicate: (query) => query.queryKey[1] === change.space_path,
			});
		}
		return true;
	}
	addTreeChange(tree, path, change.kind === "remove");
	if (change.kind === "remove") {
		current.closeTabsForPathRemoval(path, change.recursive);
		void current.deletePinnedPath(path);
		void current.deleteSidebarFolderPath(path, change.recursive);
		void syncRecentFilesForPathChange({
			kind: "remove",
			spacePath: change.space_path,
			path,
			recursive: change.recursive,
		});
		invalidatePath(path, true);
		return true;
	}
	invalidatePath(path, false);
	if (change.kind === "content") {
		for (const fn of openNoteListeners) fn(path);
	}
	return true;
}

export function useSpaceChangePropagation(nextHost: SpaceChangeHost): void {
	const queueRef = useRef(new Map<string, SpaceChange>());
	const timerRef = useRef<number | null>(null);
	const hostRef = useRef(nextHost);
	hostRef.current = nextHost;

	useEffect(() => {
		host = nextHost;
	}, [nextHost]);

	useEffect(() => {
		return () => {
			host = null;
			stopNoteEditRefreshes();
			if (timerRef.current !== null) {
				window.clearTimeout(timerRef.current);
				timerRef.current = null;
			}
			queueRef.current.clear();
		};
	}, []);

	const flush = useCallback(() => {
		timerRef.current = null;
		const current = host;
		const queued = [...queueRef.current.values()];
		queueRef.current.clear();
		if (!current) return;
		const tree = createTreeRefresh();
		let applied = false;
		for (const change of queued) applied = applyChange(change, current, tree) || applied;
		if (!applied) return;
		if (queued.every(isNoteEdit)) {
			refreshAfterNoteEdits(tree);
			return;
		}
		invalidateSpaceWide(current, takePendingNoteEdits(tree), invalidateAllDocsPrefetch);
	}, []);

	const enqueue = useCallback(
		(change: SpaceChange) => {
			if (change.space_path !== hostRef.current.spacePath) return;
			queueRef.current.set(JSON.stringify(change), change);
			if (timerRef.current !== null) return;
			timerRef.current = window.setTimeout(flush, BATCH_MS);
		},
		[flush],
	);

	useTauriEvent("space:fs_changed", enqueue);
}
