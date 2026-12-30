import { join } from "@tauri-apps/api/path";
import { openPath, openUrl } from "@tauri-apps/plugin-opener";
import { useCallback, useRef } from "react";
import { extractErrorMessage } from "../lib/errorUtils";
import { promptCreateFolderName } from "../lib/promptCreateFolderName";
import type { TreeRefresh } from "../lib/spaceChange";
import type { FsEntry } from "../lib/tauri";
import { invoke } from "../lib/tauri";
import { toast } from "../lib/toast";
import { isMarkdownPath, parentDir } from "../utils/path";
import { areEntriesEqual, normalizeEntries } from "./fileTreeHelpers";
import { useFileTreeCRUD } from "./useFileTreeCRUD";
import type { CreateMarkdownFileOptions } from "./useFileTreeCRUD";
import { useRecentFiles } from "./useRecentFiles";

export interface UseFileTreeResult {
	loadDir: (dirPath: string, force?: boolean) => Promise<void>;
	refreshLoadedDirs: (refresh: TreeRefresh) => Promise<void>;
	toggleDir: (dirPath: string) => void;
	expandAllDirs: () => Promise<void>;
	collapseAllDirs: () => void;
	openFile: (relPath: string) => Promise<void>;
	openMarkdownFile: (relPath: string) => Promise<void>;
	openNonMarkdownExternally: (relPath: string) => Promise<void>;
	createMarkdownFileAtPath: (options: CreateMarkdownFileOptions) => Promise<string | null>;
	onNewFile: () => Promise<string | null>;
	onNewFileInDir: (dirPath: string, title?: string) => Promise<string | null>;
	onNewCanvasInDir: (dirPath: string) => Promise<string | null>;
	createFolderInDir: (dirPath: string, folderName: string) => Promise<string | null>;
	requestCreateFolder: (dirPath: string) => Promise<string | null>;
	onDuplicateFile: (path: string) => Promise<string | null>;
	onRenameDir: (path: string, nextName: string, kind: "dir" | "file") => Promise<string | null>;
	onDeletePath: (path: string, kind: "dir" | "file") => Promise<boolean>;
	onMovePath: (
		fromPath: string,
		toDirPath: string,
		kind?: "dir" | "file",
	) => Promise<string | null>;
}

interface UseFileTreeDeps {
	spacePath: string | null;
	expandedDirs: Set<string>;
	updateChildrenByDir: (
		next:
			| Record<string, FsEntry[] | undefined>
			| ((prev: Record<string, FsEntry[] | undefined>) => Record<string, FsEntry[] | undefined>),
	) => void;
	updateExpandedDirs: (next: Set<string> | ((prev: Set<string>) => Set<string>)) => void;
	updateRootEntries: (next: FsEntry[] | ((prev: FsEntry[]) => FsEntry[])) => void;
	renameItemAppearance: (fromPath: string, toPath: string) => Promise<void>;
	deleteItemAppearance: (path: string) => Promise<void>;
	setActiveFilePath: (path: string | null) => void;
	setActiveDirPath: (path: string | null) => void;
	activeFilePath: string | null;
	setError: (error: string) => void;
}

export function useFileTree(deps: UseFileTreeDeps): UseFileTreeResult {
	const {
		spacePath,
		expandedDirs,
		updateChildrenByDir,
		updateExpandedDirs,
		updateRootEntries,
		renameItemAppearance,
		deleteItemAppearance,
		setActiveFilePath,
		setActiveDirPath,
		setError,
		activeFilePath,
	} = deps;
	const { addRecentFile } = useRecentFiles(spacePath);

	const loadedDirsRef = useRef(new Set<string>());
	const loadRequestVersionRef = useRef(new Map<string, number>());
	const previousSpacePathRef = useRef<string | null>(spacePath);
	const expandedDirsRef = useRef(expandedDirs);
	expandedDirsRef.current = expandedDirs;

	if (previousSpacePathRef.current !== spacePath) {
		previousSpacePathRef.current = spacePath;
		loadedDirsRef.current.clear();
		loadRequestVersionRef.current.clear();
	}

	const updateExpandedDirsAndRef = useCallback(
		(next: Set<string> | ((prev: Set<string>) => Set<string>)) => {
			updateExpandedDirs((prev) => {
				const resolved = typeof next === "function" ? next(prev) : next;
				expandedDirsRef.current = resolved;
				return resolved;
			});
		},
		[updateExpandedDirs],
	);

	// Drops cached children under dirPath (and dirPath itself when it no longer exists).
	const evictDirState = useCallback(
		(dirPath: string, includeSelf: boolean) => {
			const isEvicted = (key: string) =>
				key.startsWith(`${dirPath}/`) || (includeSelf && key === dirPath);
			updateChildrenByDir((prev) => {
				let changed = false;
				const next: Record<string, FsEntry[] | undefined> = {};
				for (const [key, value] of Object.entries(prev)) {
					if (isEvicted(key)) {
						changed = true;
						continue;
					}
					next[key] = value;
				}
				return changed ? next : prev;
			});
			loadedDirsRef.current = new Set(
				Array.from(loadedDirsRef.current).filter((key) => !isEvicted(key)),
			);
			for (const key of loadRequestVersionRef.current.keys()) {
				if (isEvicted(key)) loadRequestVersionRef.current.delete(key);
			}
		},
		[updateChildrenByDir],
	);

	const loadDir = useCallback(
		async (dirPath: string, force = false) => {
			if (!force && loadedDirsRef.current.has(dirPath)) return;
			const nextVersion = (loadRequestVersionRef.current.get(dirPath) ?? 0) + 1;
			loadRequestVersionRef.current.set(dirPath, nextVersion);
			const entries = await invoke("space_list_dir", dirPath ? { dir: dirPath } : {});
			if (loadRequestVersionRef.current.get(dirPath) !== nextVersion) return;
			const normalizedEntries = normalizeEntries(entries);
			if (dirPath) {
				updateChildrenByDir((prev) => {
					const c = prev[dirPath];
					if (areEntriesEqual(c, normalizedEntries)) return prev;
					return { ...prev, [dirPath]: normalizedEntries };
				});
			} else {
				updateRootEntries((prev) =>
					areEntriesEqual(prev, normalizedEntries) ? prev : normalizedEntries,
				);
			}
			loadedDirsRef.current.add(dirPath);
		},
		[updateChildrenByDir, updateRootEntries],
	);

	// The root is always on screen (FileTreeContext loads it without loadDir). Other cached
	// dirs are exactly the visible ones (collapse evicts descendants), whether they appear
	// through expansion, a focused folder view or the folio space container.
	// A removed dir that reappears (e.g. Finder "Put Back") starts collapsed and uncached.
	const forgetRemovedDirs = useCallback(
		(removed: readonly string[]) => {
			if (removed.length === 0) return;
			for (const removedPath of removed) evictDirState(removedPath, true);
			const isRemoved = (dirPath: string) =>
				removed.some((path) => dirPath === path || dirPath.startsWith(`${path}/`));
			updateExpandedDirsAndRef((prev) =>
				[...prev].some(isRemoved) ? new Set([...prev].filter((dir) => !isRemoved(dir))) : prev,
			);
		},
		[evictDirState, updateExpandedDirsAndRef],
	);

	const refreshLoadedDirs = useCallback(
		async ({ dirs, removed, all }: TreeRefresh) => {
			forgetRemovedDirs([...removed]);
			const targets = all ? ["", ...loadedDirsRef.current] : [...dirs];
			const loaded = [...new Set(targets)].filter(
				(dirPath) => dirPath === "" || loadedDirsRef.current.has(dirPath),
			);
			// A cached subfolder that can no longer be listed is gone from disk.
			await Promise.all(
				loaded.map((dirPath) =>
					dirPath
						? loadDir(dirPath, true).catch(() => forgetRemovedDirs([dirPath]))
						: loadDir(dirPath, true),
				),
			);
		},
		[forgetRemovedDirs, loadDir],
	);

	const toggleDir = useCallback(
		(dirPath: string) => {
			const wasExpanded = expandedDirsRef.current.has(dirPath);
			updateExpandedDirsAndRef((prev) => {
				const next = new Set(prev);
				if (next.has(dirPath)) {
					next.delete(dirPath);
					for (const expanded of prev) {
						if (expanded.startsWith(`${dirPath}/`)) {
							next.delete(expanded);
						}
					}
				} else {
					next.add(dirPath);
				}
				return next;
			});
			if (wasExpanded) {
				evictDirState(dirPath, false);
			} else {
				void loadDir(dirPath);
			}
		},
		[evictDirState, loadDir, updateExpandedDirsAndRef],
	);

	const expandAllDirs = useCallback(async () => {
		if (!spacePath) return;
		try {
			setError("");
			const nextChildrenByDir: Record<string, FsEntry[] | undefined> = {};
			const nextExpandedDirs = new Set<string>();
			const loadedDirs = new Set<string>();
			const pendingDirs = [""];

			for (let index = 0; index < pendingDirs.length; index += 1) {
				const dirPath = pendingDirs[index];
				if (dirPath === undefined || loadedDirs.has(dirPath)) continue;
				const entries = normalizeEntries(
					await invoke("space_list_dir", dirPath ? { dir: dirPath } : {}),
				);
				loadedDirs.add(dirPath);
				if (dirPath) {
					nextChildrenByDir[dirPath] = entries;
				} else {
					updateRootEntries((prev) => (areEntriesEqual(prev, entries) ? prev : entries));
				}

				for (const entry of entries) {
					if (entry.kind !== "dir") continue;
					nextExpandedDirs.add(entry.rel_path);
					pendingDirs.push(entry.rel_path);
				}
			}

			updateChildrenByDir(nextChildrenByDir);
			updateExpandedDirsAndRef(nextExpandedDirs);
			loadedDirsRef.current = loadedDirs;
			loadRequestVersionRef.current.clear();
		} catch (error) {
			setError(extractErrorMessage(error));
		}
	}, [spacePath, setError, updateChildrenByDir, updateExpandedDirsAndRef, updateRootEntries]);

	const collapseAllDirs = useCallback(() => {
		updateExpandedDirsAndRef(new Set());
		updateChildrenByDir({});
		loadedDirsRef.current = new Set(loadedDirsRef.current.has("") ? [""] : []);
		loadRequestVersionRef.current.clear();
	}, [updateChildrenByDir, updateExpandedDirsAndRef]);

	const openMarkdownFile = useCallback(
		async (relPath: string) => {
			setError("");
			setActiveFilePath(relPath);
			setActiveDirPath(parentDir(relPath));
		},
		[setActiveDirPath, setActiveFilePath, setError],
	);

	const openNonMarkdownExternally = useCallback(
		async (relPath: string) => {
			if (!spacePath) return;
			if (relPath.startsWith("http://") || relPath.startsWith("https://")) {
				await openUrl(relPath);
				return;
			}
			const abs = await invoke("space_resolve_abs_path", {
				path: relPath,
			}).catch(async () => join(spacePath, relPath));
			await openPath(abs);
		},
		[spacePath],
	);

	const openFile = useCallback(
		async (relPath: string) => {
			if (!relPath) return;
			if (isMarkdownPath(relPath)) {
				await openMarkdownFile(relPath);
				return;
			}
			setActiveFilePath(relPath);
			setActiveDirPath(parentDir(relPath));
			await openNonMarkdownExternally(relPath);
			if (spacePath) await addRecentFile(relPath, spacePath);
		},
		[
			addRecentFile,
			openMarkdownFile,
			openNonMarkdownExternally,
			setActiveFilePath,
			setActiveDirPath,
			spacePath,
		],
	);

	const crud = useFileTreeCRUD({
		spacePath,
		updateChildrenByDir,
		updateExpandedDirs: updateExpandedDirsAndRef,
		updateRootEntries,
		renameItemAppearance,
		deleteItemAppearance,
		setActiveFilePath,
		activeFilePath,
		setError,
		loadDir,
		loadedDirsRef,
	});

	const {
		createFolderInDir,
		createMarkdownFileAtPath,
		onNewFile,
		onNewFileInDir,
		onNewCanvasInDir,
		onDuplicateFile,
		onRenameDir,
		onDeletePath,
		onMovePath,
	} = crud;

	const requestCreateFolder = useCallback(
		async (dirPath: string) => {
			if (!spacePath) return null;
			try {
				const folderName = await promptCreateFolderName({
					parentDir: dirPath,
					spacePath,
					prepareParentDir: (parent) => loadDir(parent, true),
				});
				if (!folderName) return null;
				const createdPath = await createFolderInDir(dirPath, folderName);
				if (!createdPath) return null;
				setActiveDirPath(createdPath);
				return createdPath;
			} catch (error) {
				const message = extractErrorMessage(error);
				toast.error("Could not create folder", { description: message });
				return null;
			}
		},
		[createFolderInDir, loadDir, setActiveDirPath, spacePath],
	);

	return {
		loadDir,
		refreshLoadedDirs,
		toggleDir,
		expandAllDirs,
		collapseAllDirs,
		openFile,
		openMarkdownFile,
		openNonMarkdownExternally,
		createMarkdownFileAtPath,
		onNewFile,
		onNewFileInDir,
		onNewCanvasInDir,
		createFolderInDir,
		requestCreateFolder,
		onDuplicateFile,
		onRenameDir,
		onDeletePath,
		onMovePath,
	};
}
