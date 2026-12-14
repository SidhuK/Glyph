import {
	type ReactNode,
	createContext,
	useCallback,
	useContext,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import { extractErrorMessage } from "../lib/errorUtils";
import type { InitialFileTree } from "../lib/initialSpace";
import {
	type FileTreeSortMode,
	isFileTreeSortMode,
	loadSettings,
	writeSpaceSetting,
} from "../lib/settings";
import {
	DURABLE_SETTINGS,
	MAX_SIDEBAR_FOLDER_TABS,
	SPACE_SETTINGS,
	normalizeSidebarFolderTabs,
} from "../lib/settings/definitions";
import { normalizeTagIconKey } from "../lib/tagIcons";
import type {
	FileTreeAppearance,
	FsEntry,
	PersonCount,
	TagAppearance,
	TagCount,
} from "../lib/tauri";
import { invoke } from "../lib/tauri";
import { useTauriEvent } from "../lib/tauriEvents";
import { normalizeRelPath } from "../utils/path";
import { useSpace } from "./SpaceContext";

interface FileTreeContextValue {
	rootEntries: FsEntry[];
	updateRootEntries: (next: FsEntry[] | ((prev: FsEntry[]) => FsEntry[])) => void;
	childrenByDir: Record<string, FsEntry[] | undefined>;
	updateChildrenByDir: (
		next:
			| Record<string, FsEntry[] | undefined>
			| ((prev: Record<string, FsEntry[] | undefined>) => Record<string, FsEntry[] | undefined>),
	) => void;
	expandedDirs: Set<string>;
	updateExpandedDirs: (next: Set<string> | ((prev: Set<string>) => Set<string>)) => void;
	activeDirPath: string | null;
	setActiveDirPath: (path: string | null) => void;
	activeFilePath: string | null;
	setActiveFilePath: (path: string | null) => void;
	activeNoteId: string | null;
	activeNoteTitle: string | null;
	pinnedFiles: string[];
	refreshPinnedFiles: () => Promise<void>;
	togglePinnedFile: (path: string) => Promise<void>;
	renamePinnedPath: (fromPath: string, toPath: string) => Promise<void>;
	deletePinnedPath: (path: string) => Promise<void>;
	itemAppearance: Record<string, FileTreeAppearance>;
	setItemAppearance: (path: string, appearance: FileTreeAppearance) => Promise<void>;
	renameItemAppearance: (fromPath: string, toPath: string) => Promise<void>;
	deleteItemAppearance: (path: string) => Promise<void>;
	tags: TagCount[];
	people: PersonCount[];
	beautifulTags: boolean;
	showTaskProgressRings: boolean;
	tagAppearance: Record<string, TagAppearance>;
	tagsError: string;
	refreshTags: () => Promise<void>;
	ensureTagsFresh: () => Promise<void>;
	refreshTagAppearance: () => Promise<void>;
	setTagAppearance: (tag: string, icon: string | null) => Promise<void>;
	fileTreeSortMode: FileTreeSortMode;
	isSavingFileTreeSortMode: boolean;
	setFileTreeSortMode: (sortMode: FileTreeSortMode) => Promise<void>;
	sidebarFolderTabs: string[];
	toggleSidebarFolderTab: (path: string) => Promise<void>;
	renameSidebarFolderPath: (fromPath: string, toPath: string, recursive: boolean) => Promise<void>;
	deleteSidebarFolderPath: (path: string, recursive: boolean) => Promise<void>;
}

const FileTreeContext = createContext<FileTreeContextValue | null>(null);

// Keeping the previous array when nothing changed stops every fs event from re-rendering all consumers.
function sameRecordLists<T extends object>(prev: readonly T[], next: readonly T[]): boolean {
	if (prev.length !== next.length) return false;
	return prev.every((item, index) => {
		const other = next[index];
		if (!other) return false;
		const keys = Object.keys(item);
		return (
			keys.length === Object.keys(other).length &&
			keys.every((key) => Reflect.get(item, key) === Reflect.get(other, key))
		);
	});
}

// Tags and people share a page size so metadata lists do not silently truncate.
const TAG_METADATA_PAGE_SIZE = 500;

export async function fetchAllTags(): Promise<TagCount[]> {
	const tags: TagCount[] = [];
	for (let offset = 0; ; offset += TAG_METADATA_PAGE_SIZE) {
		const page = await invoke("tags_list", {
			limit: TAG_METADATA_PAGE_SIZE,
			offset,
		});
		tags.push(...page);
		if (page.length < TAG_METADATA_PAGE_SIZE) return tags;
	}
}

async function fetchAllPeople(): Promise<PersonCount[]> {
	const people: PersonCount[] = [];
	for (let offset = 0; ; offset += TAG_METADATA_PAGE_SIZE) {
		const page = await invoke("people_list", {
			limit: TAG_METADATA_PAGE_SIZE,
			offset,
		});
		people.push(...page);
		if (page.length < TAG_METADATA_PAGE_SIZE) return people;
	}
}

type TagsApplied = { space: string; generation: number };

function isTagsFresh(
	applied: TagsApplied | null,
	space: string | null,
	generation: number,
): boolean {
	return (
		space !== null &&
		applied !== null &&
		applied.space === space &&
		applied.generation === generation
	);
}

export function FileTreeProvider({
	children,
	initialFileTree,
}: {
	children: ReactNode;
	initialFileTree: InitialFileTree | null;
}) {
	const { spacePath, startIndexSync } = useSpace();

	const [rootEntries, setRootEntries] = useState<FsEntry[]>(initialFileTree?.rootEntries ?? []);
	const [childrenByDir, setChildrenByDir] = useState<Record<string, FsEntry[] | undefined>>({});
	const [expandedDirs, setExpandedDirs] = useState<Set<string>>(() => new Set());
	const [activeDirPath, setActiveDirPath] = useState<string | null>(null);
	const [activeFilePath, setActiveFilePath] = useState<string | null>(null);
	const [pinnedFiles, setPinnedFiles] = useState<string[]>(initialFileTree?.pinnedFiles ?? []);
	const [itemAppearance, setItemAppearanceState] = useState<Record<string, FileTreeAppearance>>(
		initialFileTree?.itemAppearance ?? {},
	);
	const [tags, setTags] = useState<TagCount[]>([]);
	const [people, setPeople] = useState<PersonCount[]>([]);
	const [beautifulTags, setBeautifulTags] = useState(false);
	const [showTaskProgressRings, setShowTaskProgressRings] = useState(true);
	const [tagAppearance, setTagAppearanceState] = useState<Record<string, TagAppearance>>({});
	const [tagsError, setTagsError] = useState("");
	const [fileTreeSortMode, setFileTreeSortModeState] = useState<FileTreeSortMode>("name-asc");
	const [isSavingFileTreeSortMode, setIsSavingFileTreeSortMode] = useState(false);
	const [sidebarFolderTabs, setSidebarFolderTabs] = useState<string[]>([]);
	const peopleMentionsEnabledRef = useRef(false);
	const tagsRequestIdRef = useRef(0);
	const tagsGenerationRef = useRef(0);
	const tagsAppliedRef = useRef<TagsApplied | null>(null);
	const tagsRefreshPromiseRef = useRef<Promise<void> | null>(null);
	const tagAppearanceRequestIdRef = useRef(0);
	const fileTreeSortModeRequestVersionRef = useRef(0);
	const sidebarFolderTabsRef = useRef<string[]>([]);
	const sidebarFolderTabsMutationVersionRef = useRef(0);
	const sidebarFolderTabsWriteQueueRef = useRef<Promise<void>>(Promise.resolve());
	const currentSpacePathRef = useRef<string | null>(spacePath);
	currentSpacePathRef.current = spacePath;
	const loadedSpacePathRef = useRef<string | null>(spacePath);
	const unconsumedInitialFileTreeRef = useRef(initialFileTree);
	const applySidebarFolderTabs = useCallback((next: string[]) => {
		sidebarFolderTabsRef.current = next;
		setSidebarFolderTabs(next);
	}, []);

	const refreshTags = useCallback(() => {
		const requestId = tagsRequestIdRef.current + 1;
		tagsRequestIdRef.current = requestId;
		const peopleEnabled = peopleMentionsEnabledRef.current;
		const originSpace = currentSpacePathRef.current;
		const generation = tagsGenerationRef.current;
		if (!originSpace) {
			return Promise.resolve();
		}
		const refreshPromise = (async () => {
			try {
				if (requestId === tagsRequestIdRef.current) {
					setTagsError("");
				}
				const [nextTags, nextPeople] = await Promise.all([
					fetchAllTags(),
					peopleEnabled ? fetchAllPeople() : Promise.resolve([] as PersonCount[]),
				]);
				if (requestId !== tagsRequestIdRef.current || originSpace !== currentSpacePathRef.current) {
					return;
				}
				setTags((prev) => (sameRecordLists(prev, nextTags) ? prev : nextTags));
				setPeople((prev) => (sameRecordLists(prev, nextPeople) ? prev : nextPeople));
				tagsAppliedRef.current = { space: originSpace, generation };
			} catch (e) {
				if (requestId !== tagsRequestIdRef.current || originSpace !== currentSpacePathRef.current) {
					return;
				}
				setTags([]);
				setPeople([]);
				setTagsError(extractErrorMessage(e));
				tagsAppliedRef.current = null;
			}
		})();
		tagsRefreshPromiseRef.current = refreshPromise;
		void refreshPromise.finally(() => {
			if (tagsRefreshPromiseRef.current === refreshPromise) {
				tagsRefreshPromiseRef.current = null;
			}
		});
		return refreshPromise;
	}, []);

	const ensureTagsFresh = useCallback(async () => {
		const space = currentSpacePathRef.current;
		if (!space || isTagsFresh(tagsAppliedRef.current, space, tagsGenerationRef.current)) {
			return;
		}
		await (tagsRefreshPromiseRef.current ?? refreshTags());
		const nextSpace = currentSpacePathRef.current;
		const applied = tagsAppliedRef.current;
		if (
			!nextSpace ||
			applied === null ||
			isTagsFresh(applied, nextSpace, tagsGenerationRef.current)
		) {
			return;
		}
		await (tagsRefreshPromiseRef.current ?? refreshTags());
	}, [refreshTags]);

	const refreshTagAppearance = useCallback(async () => {
		const requestId = tagAppearanceRequestIdRef.current + 1;
		tagAppearanceRequestIdRef.current = requestId;
		const originSpace = currentSpacePathRef.current;
		if (!originSpace) {
			setTagAppearanceState({});
			return;
		}
		try {
			const nextAppearance = await invoke("tag_appearance_list");
			if (
				requestId !== tagAppearanceRequestIdRef.current ||
				originSpace !== currentSpacePathRef.current
			) {
				return;
			}
			setTagAppearanceState(nextAppearance);
		} catch {
			if (
				requestId !== tagAppearanceRequestIdRef.current ||
				originSpace !== currentSpacePathRef.current
			) {
				return;
			}
			setTagAppearanceState({});
		}
	}, []);

	useEffect(() => {
		let cancelled = false;
		const requestVersion = fileTreeSortModeRequestVersionRef.current + 1;
		const folderTabsMutationVersion = sidebarFolderTabsMutationVersionRef.current;
		fileTreeSortModeRequestVersionRef.current = requestVersion;
		void loadSettings({ spacePath })
			.then((settings) => {
				if (cancelled || currentSpacePathRef.current !== spacePath) return;
				peopleMentionsEnabledRef.current = settings.editor.enablePeopleMentionsAsTags;
				setBeautifulTags(settings.editor.beautifulTags);
				setShowTaskProgressRings(settings.ui.showTaskProgressRings);
				if (folderTabsMutationVersion === sidebarFolderTabsMutationVersionRef.current) {
					applySidebarFolderTabs(normalizeSidebarFolderTabs(settings.ui.sidebarFolderTabs));
				}
				if (requestVersion === fileTreeSortModeRequestVersionRef.current) {
					setFileTreeSortModeState(settings.ui.fileTreeSortMode);
				}
				if (currentSpacePathRef.current) {
					void refreshTags();
					void refreshTagAppearance();
				}
			})
			.catch(() => {
				if (cancelled || currentSpacePathRef.current !== spacePath) return;
				peopleMentionsEnabledRef.current = false;
				setBeautifulTags(false);
				if (folderTabsMutationVersion === sidebarFolderTabsMutationVersionRef.current) {
					applySidebarFolderTabs([]);
				}
				if (currentSpacePathRef.current) {
					void refreshTags();
					void refreshTagAppearance();
				}
			});
		return () => {
			cancelled = true;
		};
	}, [applySidebarFolderTabs, refreshTagAppearance, refreshTags, spacePath]);

	useTauriEvent("settings:updated", (payload) => {
		if (typeof payload.editor?.enablePeopleMentionsAsTags === "boolean") {
			peopleMentionsEnabledRef.current = payload.editor.enablePeopleMentionsAsTags;
			if (!payload.editor.enablePeopleMentionsAsTags) {
				setPeople([]);
			}
			if (currentSpacePathRef.current) {
				void refreshTags();
			}
		}
		if (typeof payload.editor?.beautifulTags === "boolean") {
			setBeautifulTags(payload.editor.beautifulTags);
		}
		if (typeof payload.ui?.showTaskProgressRings === "boolean") {
			setShowTaskProgressRings(payload.ui.showTaskProgressRings);
		}
		const nextSortMode = payload.ui?.fileTreeSortMode;
		if (isFileTreeSortMode(nextSortMode)) {
			fileTreeSortModeRequestVersionRef.current += 1;
			setIsSavingFileTreeSortMode(false);
			setFileTreeSortModeState(nextSortMode);
		}
		const nextFolderTabs = payload.ui?.sidebarFolderTabs;
		if (
			Array.isArray(nextFolderTabs) &&
			(payload.spacePath === undefined || payload.spacePath === currentSpacePathRef.current)
		) {
			applySidebarFolderTabs(normalizeSidebarFolderTabs(nextFolderTabs));
		}
	});

	useEffect(() => {
		tagsRequestIdRef.current += 1;
		tagsGenerationRef.current = 0;
		tagsAppliedRef.current = null;
		tagsRefreshPromiseRef.current = null;
		if (loadedSpacePathRef.current !== spacePath) {
			loadedSpacePathRef.current = spacePath;
			setRootEntries([]);
			setChildrenByDir({});
			setExpandedDirs(new Set());
			setActiveDirPath(null);
			setActiveFilePath(null);
			setPinnedFiles([]);
			applySidebarFolderTabs([]);
			setItemAppearanceState({});
			setTags([]);
			setPeople([]);
			setTagAppearanceState({});
			setTagsError("");
		}
		if (!spacePath) return;

		let cancelled = false;
		const indexSync = startIndexSync();
		const keepEmptyDefault = () => null;
		const seededFromBoot = unconsumedInitialFileTreeRef.current !== null;
		unconsumedInitialFileTreeRef.current = null;
		if (!seededFromBoot) {
			void Promise.all([
				invoke("space_list_dir", {}).catch(keepEmptyDefault),
				invoke("file_tree_appearance_list").catch(keepEmptyDefault),
				invoke("pinned_files_list").catch(keepEmptyDefault),
			]).then(([entries, appearance, files]) => {
				if (cancelled) return;
				if (entries) setRootEntries(entries);
				if (appearance) setItemAppearanceState(appearance);
				if (files) setPinnedFiles(files);
			});
		}
		void indexSync.then(() => {
			if (!cancelled) void refreshTags();
		});
		return () => {
			cancelled = true;
		};
	}, [applySidebarFolderTabs, spacePath, startIndexSync, refreshTags]);

	const refreshPinnedFiles = useCallback(async () => {
		if (!spacePath) {
			setPinnedFiles([]);
			return;
		}
		try {
			const currentSpacePath = spacePath;
			const files = await invoke("pinned_files_list");
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setPinnedFiles(files);
		} catch {
			if (currentSpacePathRef.current === spacePath) {
				setPinnedFiles([]);
			}
		}
	}, [spacePath]);

	const activeNoteId = activeFilePath?.toLowerCase().endsWith(".md") ? activeFilePath : null;
	const activeNoteTitle = activeNoteId ? activeNoteId.split("/").pop() || activeNoteId : null;

	const togglePinnedFile = useCallback<FileTreeContextValue["togglePinnedFile"]>(
		async (path) => {
			const currentSpacePath = spacePath;
			const next = await invoke("pinned_files_toggle", { path });
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setPinnedFiles(next);
		},
		[spacePath],
	);

	const renamePinnedPath = useCallback<FileTreeContextValue["renamePinnedPath"]>(
		async (fromPath, toPath) => {
			const currentSpacePath = spacePath;
			const next = await invoke("pinned_files_rename_path", {
				from_path: fromPath,
				to_path: toPath,
			});
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setPinnedFiles(next);
		},
		[spacePath],
	);

	const deletePinnedPath = useCallback<FileTreeContextValue["deletePinnedPath"]>(
		async (path) => {
			const currentSpacePath = spacePath;
			const next = await invoke("pinned_files_delete_path", { path });
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setPinnedFiles(next);
		},
		[spacePath],
	);

	const setItemAppearance = useCallback<FileTreeContextValue["setItemAppearance"]>(
		async (path, appearance) => {
			const currentSpacePath = spacePath;
			const next = await invoke("file_tree_appearance_set", {
				path,
				color: appearance.color ?? null,
				icon: appearance.icon ?? null,
			});
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setItemAppearanceState((prev) => {
				if (next) return { ...prev, [path]: next };
				if (!(path in prev)) return prev;
				const nextMap = { ...prev };
				delete nextMap[path];
				return nextMap;
			});
		},
		[spacePath],
	);

	const renameItemAppearance = useCallback<FileTreeContextValue["renameItemAppearance"]>(
		async (fromPath, toPath) => {
			const currentSpacePath = spacePath;
			await invoke("file_tree_appearance_rename_path", {
				from_path: fromPath,
				to_path: toPath,
			});
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setItemAppearanceState((prev) => {
				const next: Record<string, FileTreeAppearance> = {};
				for (const [path, appearance] of Object.entries(prev)) {
					if (path === fromPath) {
						next[toPath] = appearance;
						continue;
					}
					const prefix = `${fromPath}/`;
					if (path.startsWith(prefix)) {
						next[`${toPath}/${path.slice(prefix.length)}`] = appearance;
						continue;
					}
					next[path] = appearance;
				}
				return next;
			});
		},
		[spacePath],
	);

	const deleteItemAppearance = useCallback<FileTreeContextValue["deleteItemAppearance"]>(
		async (path) => {
			const currentSpacePath = spacePath;
			await invoke("file_tree_appearance_delete_path", { path });
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setItemAppearanceState((prev) =>
				Object.fromEntries(
					Object.entries(prev).filter(
						([entryPath]) => entryPath !== path && !entryPath.startsWith(`${path}/`),
					),
				),
			);
		},
		[spacePath],
	);

	const setTagAppearance = useCallback<FileTreeContextValue["setTagAppearance"]>(
		async (tag, icon) => {
			const currentSpacePath = spacePath;
			const next = await invoke("tag_appearance_set", {
				tag,
				icon,
			});
			if (currentSpacePathRef.current !== currentSpacePath) return;
			setTagAppearanceState((prev) => {
				const normalizedTag = normalizeTagIconKey(tag) ?? tag;
				if (!next) {
					if (!(normalizedTag in prev) && !(tag in prev)) return prev;
					const nextMap = { ...prev };
					delete nextMap[normalizedTag];
					delete nextMap[tag];
					return nextMap;
				}
				return { ...prev, [normalizedTag]: next };
			});
		},
		[spacePath],
	);

	const updateRootEntries = useCallback<FileTreeContextValue["updateRootEntries"]>((next) => {
		setRootEntries((prev) =>
			typeof next === "function" ? (next as (value: FsEntry[]) => FsEntry[])(prev) : next,
		);
	}, []);

	const updateChildrenByDir = useCallback<FileTreeContextValue["updateChildrenByDir"]>((next) => {
		setChildrenByDir((prev) =>
			typeof next === "function"
				? (
						next as (
							value: Record<string, FsEntry[] | undefined>,
						) => Record<string, FsEntry[] | undefined>
					)(prev)
				: next,
		);
	}, []);

	const updateExpandedDirs = useCallback<FileTreeContextValue["updateExpandedDirs"]>((next) => {
		setExpandedDirs((prev) =>
			typeof next === "function" ? (next as (value: Set<string>) => Set<string>)(prev) : next,
		);
	}, []);

	const setFileTreeSortMode = useCallback<FileTreeContextValue["setFileTreeSortMode"]>(
		(nextSortMode) => {
			if (nextSortMode === fileTreeSortMode) return Promise.resolve();
			const previous = fileTreeSortMode;
			const requestVersion = fileTreeSortModeRequestVersionRef.current + 1;
			fileTreeSortModeRequestVersionRef.current = requestVersion;
			setFileTreeSortModeState(nextSortMode);
			setIsSavingFileTreeSortMode(true);
			return DURABLE_SETTINGS.fileTreeSortMode
				.write(nextSortMode)
				.catch((error) => {
					if (requestVersion === fileTreeSortModeRequestVersionRef.current) {
						setFileTreeSortModeState(previous);
					}
					throw error;
				})
				.finally(() => {
					if (requestVersion === fileTreeSortModeRequestVersionRef.current) {
						setIsSavingFileTreeSortMode(false);
					}
				});
		},
		[fileTreeSortMode],
	);

	const updateSidebarFolderTabs = useCallback(
		(update: (current: readonly string[]) => readonly string[]) => {
			const currentSpacePath = spacePath;
			if (!currentSpacePath) return Promise.resolve();
			sidebarFolderTabsMutationVersionRef.current += 1;
			const run = sidebarFolderTabsWriteQueueRef.current.then(async () => {
				if (currentSpacePathRef.current !== currentSpacePath) return;
				const current = sidebarFolderTabsRef.current;
				const next = normalizeSidebarFolderTabs(update(current));
				if (
					next.length === current.length &&
					next.every((path, index) => path === current[index])
				) {
					return;
				}
				await writeSpaceSetting(SPACE_SETTINGS.sidebarFolderTabs, next, {
					spacePath: currentSpacePath,
				});
				if (currentSpacePathRef.current === currentSpacePath) {
					applySidebarFolderTabs(next);
				}
			});
			sidebarFolderTabsWriteQueueRef.current = run.catch(() => undefined);
			return run;
		},
		[applySidebarFolderTabs, spacePath],
	);

	const toggleSidebarFolderTab = useCallback<FileTreeContextValue["toggleSidebarFolderTab"]>(
		async (rawPath) => {
			const path = normalizeRelPath(rawPath);
			if (!path) return;
			await updateSidebarFolderTabs((current) => {
				const isOpen = current.includes(path);
				if (!isOpen && current.length >= MAX_SIDEBAR_FOLDER_TABS) {
					return current;
				}
				return isOpen ? current.filter((tabPath) => tabPath !== path) : [...current, path];
			});
		},
		[updateSidebarFolderTabs],
	);

	const renameSidebarFolderPath = useCallback<FileTreeContextValue["renameSidebarFolderPath"]>(
		(fromPath, toPath, recursive) =>
			updateSidebarFolderTabs((current) =>
				current.map((path) => {
					if (path === fromPath) return toPath;
					if (recursive && path.startsWith(`${fromPath}/`)) {
						return `${toPath}/${path.slice(fromPath.length + 1)}`;
					}
					return path;
				}),
			),
		[updateSidebarFolderTabs],
	);

	const deleteSidebarFolderPath = useCallback<FileTreeContextValue["deleteSidebarFolderPath"]>(
		(path, recursive) =>
			updateSidebarFolderTabs((current) =>
				current.filter(
					(tabPath) => tabPath !== path && (!recursive || !tabPath.startsWith(`${path}/`)),
				),
			),
		[updateSidebarFolderTabs],
	);

	const value = useMemo<FileTreeContextValue>(
		() => ({
			rootEntries,
			updateRootEntries,
			childrenByDir,
			updateChildrenByDir,
			expandedDirs,
			updateExpandedDirs,
			activeDirPath,
			setActiveDirPath,
			activeFilePath,
			setActiveFilePath,
			activeNoteId,
			activeNoteTitle,
			pinnedFiles,
			refreshPinnedFiles,
			togglePinnedFile,
			renamePinnedPath,
			deletePinnedPath,
			itemAppearance,
			setItemAppearance,
			renameItemAppearance,
			deleteItemAppearance,
			tags,
			people,
			beautifulTags,
			showTaskProgressRings,
			tagAppearance,
			tagsError,
			refreshTags,
			ensureTagsFresh,
			refreshTagAppearance,
			setTagAppearance,
			fileTreeSortMode,
			isSavingFileTreeSortMode,
			setFileTreeSortMode,
			sidebarFolderTabs,
			toggleSidebarFolderTab,
			renameSidebarFolderPath,
			deleteSidebarFolderPath,
		}),
		[
			rootEntries,
			updateRootEntries,
			childrenByDir,
			updateChildrenByDir,
			expandedDirs,
			updateExpandedDirs,
			activeDirPath,
			activeFilePath,
			activeNoteId,
			activeNoteTitle,
			pinnedFiles,
			refreshPinnedFiles,
			togglePinnedFile,
			renamePinnedPath,
			deletePinnedPath,
			itemAppearance,
			setItemAppearance,
			renameItemAppearance,
			deleteItemAppearance,
			tags,
			people,
			beautifulTags,
			showTaskProgressRings,
			tagAppearance,
			tagsError,
			refreshTags,
			ensureTagsFresh,
			refreshTagAppearance,
			setTagAppearance,
			fileTreeSortMode,
			isSavingFileTreeSortMode,
			setFileTreeSortMode,
			sidebarFolderTabs,
			toggleSidebarFolderTab,
			renameSidebarFolderPath,
			deleteSidebarFolderPath,
		],
	);

	return <FileTreeContext.Provider value={value}>{children}</FileTreeContext.Provider>;
}

export function useFileTreeContext(): FileTreeContextValue {
	const ctx = useContext(FileTreeContext);
	if (!ctx) throw new Error("useFileTreeContext must be used within FileTreeProvider");
	return ctx;
}
