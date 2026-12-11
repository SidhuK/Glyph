import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
	type CSSProperties,
	memo,
	useCallback,
	useDeferredValue,
	useMemo,
	useRef,
	useState,
} from "react";
import { useTranslation } from "react-i18next";
import { useFileTreeContext, useSpace, useUILayoutContext } from "../../contexts";
import { useVirtualLoadMore } from "../../hooks/useLoadMoreTriggers";
import {
	STATUS_PROPERTY_COLORS_QUERY_KEY,
	normalizeStatusColors,
} from "../../hooks/useStatusPropertyColors";
import { useTaskSummariesForPaths } from "../../hooks/useTaskSummariesForPaths";
import { extractErrorMessage } from "../../lib/errorUtils";
import { prefetchNote } from "../../lib/navigationPrefetch";
import type { FileTreeSortMode } from "../../lib/settings";
import { type FileTreeAppearance, invoke } from "../../lib/tauri";
import { toast } from "../../lib/toast";
import { isDeleteKey, isEditableTarget } from "../../utils/keyboard";
import { isMarkdownPath, parentDir } from "../../utils/path";
import { AppearancePicker } from "../AppearancePicker";
import { EDITOR_TEXT_COLORS, type EditorTextColor, isEditorTextColor } from "../editor/textColors";
import { isFolioFilterShortcut } from "./FolioFilterField";
import { FolioNoteListItem } from "./FolioNoteListItem";
import { FolioScopeHeader } from "./FolioScopeHeader";
import { type FolioItem, useFolioNotes } from "./useFolioNotes";

interface FolioNotesListPaneProps {
	activeTabPath: string | null;
	onOpenFile: (relPath: string) => Promise<void>;
	onOpenFileInNewTab: (relPath: string) => Promise<void>;
	onNavigateBreadcrumbPath?: (dirPath: string) => void;
	onRenameFile?: (relPath: string, nextName: string) => Promise<string | null>;
	onDeleteFile: (relPath: string) => Promise<boolean>;
	onNewFileInDir: (dirPath: string) => Promise<string | null>;
	onCreateFromTemplateInDir: (dirPath: string) => void;
	onRequestCreateFolder: (dirPath: string) => void;
	onDuplicateFile: (path: string) => Promise<string | null>;
}

const FOLIO_NOTE_ROW_ESTIMATE = 100;
const FOLIO_FILE_ROW_ESTIMATE = 42;
/** Matches --scroll-fade-size: the list's top fade covers this blank band until it scrolls. */
const FOLIO_LIST_TOP_FADE = 12;
const FOLIO_RELATIVE_TIME_REFRESH_MS = 60_000;
const NO_STATUS_COLORS: Record<string, EditorTextColor> = {};

function sqliteNoCase(value: string): string {
	return value.replace(/[A-Z]/g, (character) => character.toLowerCase());
}

function compareSqliteNoCase(left: string, right: string): number {
	const normalizedLeft = sqliteNoCase(left);
	const normalizedRight = sqliteNoCase(right);
	if (normalizedLeft < normalizedRight) return -1;
	if (normalizedLeft > normalizedRight) return 1;
	return 0;
}

function timestampMs(value: string | null): number | null {
	if (!value) return null;
	const parsed = Date.parse(value);
	return Number.isNaN(parsed) ? null : parsed;
}

function compareNullableDates(
	left: string | null,
	right: string | null,
	direction: "asc" | "desc",
): number {
	const leftMs = timestampMs(left);
	const rightMs = timestampMs(right);
	if (leftMs === null && rightMs === null) return 0;
	if (leftMs === null) return 1;
	if (rightMs === null) return -1;
	return direction === "desc" ? rightMs - leftMs : leftMs - rightMs;
}

function compareTitles(left: FolioItem, right: FolioItem): number {
	const leftTitle = left.title.trim() || left.note_path;
	const rightTitle = right.title.trim() || right.note_path;
	return (
		compareSqliteNoCase(leftTitle, rightTitle) ||
		compareSqliteNoCase(left.note_path, right.note_path)
	);
}

function compareNotes(
	left: FolioItem,
	right: FolioItem,
	sortMode: FileTreeSortMode,
	pinnedRanks: ReadonlyMap<string, number>,
): number {
	const leftPinnedRank = pinnedRanks.get(left.note_path);
	const rightPinnedRank = pinnedRanks.get(right.note_path);
	if (leftPinnedRank !== undefined || rightPinnedRank !== undefined) {
		if (leftPinnedRank === undefined) return 1;
		if (rightPinnedRank === undefined) return -1;
		return leftPinnedRank - rightPinnedRank;
	}
	switch (sortMode) {
		case "name-desc":
			return -compareTitles(left, right);
		case "modified-desc":
			return (
				compareNullableDates(left.updated, right.updated, "desc") || compareTitles(left, right)
			);
		case "modified-asc":
			return compareNullableDates(left.updated, right.updated, "asc") || compareTitles(left, right);
		case "created-desc":
			return (
				compareNullableDates(left.created, right.created, "desc") || compareTitles(left, right)
			);
		case "created-asc":
			return compareNullableDates(left.created, right.created, "asc") || compareTitles(left, right);
		default:
			return compareTitles(left, right);
	}
}

export const FolioNotesListPane = memo(function FolioNotesListPane({
	activeTabPath,
	onOpenFile,
	onOpenFileInNewTab,
	onNavigateBreadcrumbPath,
	onRenameFile,
	onDeleteFile,
	onNewFileInDir,
	onCreateFromTemplateInDir,
	onRequestCreateFolder,
	onDuplicateFile,
}: FolioNotesListPaneProps) {
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const { folioScope, folioSortMode, setFolioScope, setFolioSortMode, templateFolder } =
		useUILayoutContext();
	const { itemAppearance, pinnedFiles, setActiveDirPath, setItemAppearance, togglePinnedFile } =
		useFileTreeContext();
	const [searchQuery, setSearchQuery] = useState("");
	const deferredSearchQuery = useDeferredValue(searchQuery);
	const navigationQueryIdentity = JSON.stringify([
		folioScope,
		folioSortMode,
		searchQuery.trim(),
		deferredSearchQuery.trim(),
		activeTabPath,
		pinnedFiles,
	]);
	const navigationQueryIdentityRef = useRef(navigationQueryIdentity);
	const {
		notes,
		totalCount,
		contentUpdatedAtMs,
		filesTruncated,
		error,
		nonMarkdownFileLimit,
		hasNextPage,
		isFetchingNextPage,
		isLoading,
		fetchNextPage,
	} = useFolioNotes(folioScope, folioSortMode, deferredSearchQuery, pinnedFiles, templateFolder);
	const [renamingPath, setRenamingPath] = useState<string | null>(null);
	const [appearancePickerTarget, setAppearancePickerTarget] = useState<{
		path: string;
		anchor: Element | null;
		pending?: FileTreeAppearance;
	} | null>(null);
	const appearancePickerPath = appearancePickerTarget?.path ?? null;
	const paneRef = useRef<HTMLElement | null>(null);
	const searchInputRef = useRef<HTMLInputElement | null>(null);
	const listRef = useRef<HTMLUListElement | null>(null);
	const { data: clockNowMs } = useQuery({
		queryKey: ["folio", "relative-time-clock"],
		queryFn: () => Date.now(),
		initialData: () => Date.now(),
		refetchInterval: FOLIO_RELATIVE_TIME_REFRESH_MS,
	});
	const nowMs = Math.max(clockNowMs, contentUpdatedAtMs);
	const { data: statusColors = NO_STATUS_COLORS } = useQuery({
		queryKey: [...STATUS_PROPERTY_COLORS_QUERY_KEY, spacePath],
		queryFn: async () => normalizeStatusColors(await invoke("databases_status_colors_get")),
	});
	const pinnedRanks = useMemo(() => {
		const ranks = new Map<string, number>();
		pinnedFiles.forEach((path, index) => ranks.set(path, index));
		return ranks;
	}, [pinnedFiles]);
	const sortedNotes = useMemo(
		() => [...notes].sort((left, right) => compareNotes(left, right, folioSortMode, pinnedRanks)),
		[folioSortMode, notes, pinnedRanks],
	);
	const selectedIndex = useMemo(
		() => (activeTabPath ? sortedNotes.findIndex((note) => note.note_path === activeTabPath) : -1),
		[activeTabPath, sortedNotes],
	);
	const taskSummaryPaths = useMemo(
		() => sortedNotes.filter((note) => note.is_markdown).map((note) => note.note_path),
		[sortedNotes],
	);
	const taskSummariesByPath = useTaskSummariesForPaths(taskSummaryPaths, true);
	const rowVirtualizer = useVirtualizer<HTMLElement, HTMLLIElement>({
		count: sortedNotes.length,
		estimateSize: (index) => {
			const note = sortedNotes[index];
			if (note && !note.is_markdown) return FOLIO_FILE_ROW_ESTIMATE;
			return FOLIO_NOTE_ROW_ESTIMATE;
		},
		getScrollElement: () => listRef.current,
		getItemKey: (index) => sortedNotes[index]?.note_path ?? index,
		paddingStart: FOLIO_LIST_TOP_FADE,
		scrollPaddingStart: FOLIO_LIST_TOP_FADE,
		overscan: 4,
	});
	const virtualItems = rowVirtualizer.getVirtualItems();
	const setListElement = useCallback(
		(element: HTMLUListElement | null) => {
			listRef.current = element;
			navigationQueryIdentityRef.current = navigationQueryIdentity;
			if (element && activeTabPath && selectedIndex >= 0) {
				rowVirtualizer.scrollToIndex(selectedIndex, { align: "auto" });
			}
		},
		[activeTabPath, navigationQueryIdentity, rowVirtualizer, selectedIndex],
	);
	const paginationBoundary = sortedNotes.reduce(
		(boundary, note, index) => (note.is_markdown ? index + 1 : boundary),
		0,
	);
	useVirtualLoadMore({
		hasMore: hasNextPage,
		isLoading: isFetchingNextPage,
		onLoadMore: fetchNextPage,
		virtualItems,
		totalItems: paginationBoundary,
		remainingItems: 4,
	});

	const openAppearancePicker = useCallback((path: string) => {
		const anchor = paneRef.current?.querySelector(`[data-folio-note-path="${CSS.escape(path)}"]`);
		setAppearancePickerTarget({ path, anchor: anchor ?? null });
	}, []);
	const focusPane = useCallback(() => {
		requestAnimationFrame(() => paneRef.current?.focus({ preventScroll: true }));
	}, []);
	const scrollNoteIntoView = useCallback(
		(path: string) => {
			const index = sortedNotes.findIndex((note) => note.note_path === path);
			if (index < 0) return;
			rowVirtualizer.scrollToIndex(index, { align: "auto" });
		},
		[rowVirtualizer, sortedNotes],
	);
	const openNote = useCallback(
		(path: string) => {
			void onOpenFile(path);
			focusPane();
		},
		[focusPane, onOpenFile],
	);
	const createNote = useCallback(
		async (dirPath: string) => {
			const path = await onNewFileInDir(dirPath);
			if (!path) return;
			await onOpenFile(path);
			if (onRenameFile && (folioScope.kind === "all" || folioScope.kind === "folder")) {
				setSearchQuery("");
				setRenamingPath(path);
			}
		},
		[folioScope.kind, onNewFileInDir, onOpenFile, onRenameFile],
	);
	const openNoteInNewTab = useCallback(
		(path: string) => {
			void onOpenFileInNewTab(path);
		},
		[onOpenFileInNewTab],
	);
	const showNoteInFolder = useCallback(
		(path: string) => {
			const folder = parentDir(path);
			setFolioScope(folder ? { kind: "folder", folderPrefix: folder } : { kind: "all" });
			(onNavigateBreadcrumbPath ?? setActiveDirPath)(folder);
		},
		[onNavigateBreadcrumbPath, setActiveDirPath, setFolioScope],
	);
	const renameNote = useCallback((path: string) => {
		setRenamingPath(path);
	}, []);
	const cancelRename = useCallback(() => {
		setRenamingPath(null);
	}, []);
	const commitRename = useCallback(
		async (path: string, nextName: string) => {
			if (!onRenameFile) return false;
			const renamed = await onRenameFile?.(path, nextName);
			if (renamed) {
				setRenamingPath(null);
				return true;
			}
			return false;
		},
		[onRenameFile],
	);
	const duplicateFile = useCallback(
		async (path: string) => {
			const duplicatedPath = await onDuplicateFile(path);
			if (duplicatedPath) setRenamingPath(duplicatedPath);
		},
		[onDuplicateFile],
	);
	const deleteNote = useCallback(
		async (path: string) => {
			const item = notes.find((note) => note.note_path === path);
			const isMarkdown = item?.is_markdown ?? isMarkdownPath(path);
			const { confirm } = await import("@tauri-apps/plugin-dialog");
			const confirmed = await confirm(
				isMarkdown ? t("folio.delete.confirmNote") : t("folio.delete.confirmFile"),
				{
					title: t("folio.delete.title"),
					okLabel: t("folio.delete.confirm"),
					cancelLabel: t("folio.delete.cancel"),
				},
			);
			if (!confirmed) return;
			await onDeleteFile(path);
		},
		[notes, onDeleteFile, t],
	);
	const changeAppearance = useCallback(
		async (path: string, appearance: FileTreeAppearance) => {
			try {
				await setItemAppearance(path, appearance);
			} catch (error) {
				setAppearancePickerTarget((target) =>
					target?.path === path ? { path, anchor: target.anchor } : target,
				);
				toast.error(t("fileTree.appearance.updateFailed"), {
					description: extractErrorMessage(error),
				});
			}
		},
		[setItemAppearance, t],
	);
	const pickerAppearance = appearancePickerTarget
		? (appearancePickerTarget.pending ?? itemAppearance[appearancePickerTarget.path] ?? null)
		: null;
	const pickerColor =
		pickerAppearance?.color && isEditorTextColor(pickerAppearance.color)
			? pickerAppearance.color
			: null;
	const pickerIcon = pickerAppearance?.icon ?? null;
	const updatePickerAppearance = useCallback(
		(nextAppearance: FileTreeAppearance) => {
			if (!appearancePickerTarget) return;
			const mergedAppearance = { ...pickerAppearance, ...nextAppearance };
			setAppearancePickerTarget({ ...appearancePickerTarget, pending: mergedAppearance });
			void changeAppearance(appearancePickerTarget.path, mergedAppearance);
		},
		[appearancePickerTarget, changeAppearance, pickerAppearance],
	);
	const openAdjacentNote = useCallback(
		async (direction: 1 | -1) => {
			if (!sortedNotes.length || selectedIndex < 0) return;
			if (direction === 1 && selectedIndex === sortedNotes.length - 1 && hasNextPage) {
				if (isFetchingNextPage || searchQuery.trim() !== deferredSearchQuery.trim()) return;
				const pendingQueryIdentity = navigationQueryIdentity;
				const [nextNote] = await fetchNextPage();
				if (
					listRef.current &&
					navigationQueryIdentityRef.current === pendingQueryIdentity &&
					nextNote
				) {
					openNote(nextNote.note_path);
				}
				return;
			}
			const nextIndex = (selectedIndex + direction + sortedNotes.length) % sortedNotes.length;
			const nextNote = sortedNotes[nextIndex];
			if (!nextNote) return;
			scrollNoteIntoView(nextNote.note_path);
			openNote(nextNote.note_path);
			const followingIndex = (nextIndex + direction + sortedNotes.length) % sortedNotes.length;
			const followingNote = sortedNotes[followingIndex];
			if (followingIndex !== selectedIndex && followingNote?.is_markdown) {
				prefetchNote(followingNote.note_path);
			}
		},
		[
			deferredSearchQuery,
			fetchNextPage,
			hasNextPage,
			isFetchingNextPage,
			navigationQueryIdentity,
			openNote,
			searchQuery,
			scrollNoteIntoView,
			selectedIndex,
			sortedNotes,
		],
	);

	const body = (() => {
		if (isLoading) {
			return <div className="folioNotesState">{t("calendar.loading")}</div>;
		}
		if (error) {
			return (
				<div className="folioNotesState">
					{t("calendar.loadFailed", { message: extractErrorMessage(error) })}
				</div>
			);
		}
		if (!sortedNotes.length) {
			return (
				<div className="folioNotesState">
					{searchQuery.trim() ? t("folio.emptySearch") : t("folio.empty")}
				</div>
			);
		}
		return (
			<>
				{filesTruncated ? (
					<div className="folioNotesState">
						{t("folio.filesTruncated", {
							count: nonMarkdownFileLimit.toLocaleString(),
						})}
					</div>
				) : null}
				<ul
					ref={setListElement}
					className="folioNotesList is-virtualized"
					style={
						{
							"--folio-virtual-height": `${rowVirtualizer.getTotalSize()}px`,
						} as CSSProperties
					}
				>
					{virtualItems.map((virtualRow) => {
						const note = sortedNotes[virtualRow.index];
						if (!note) return null;
						return (
							<FolioNoteListItem
								key={virtualRow.key}
								virtualIndex={virtualRow.index}
								ref={rowVirtualizer.measureElement}
								className="folioNotesVirtualRow"
								virtualStart={virtualRow.start}
								note={note}
								selected={activeTabPath === note.note_path}
								onOpen={openNote}
								onOpenInNewTab={openNoteInNewTab}
								onShowInFolder={showNoteInFolder}
								onPrefetch={prefetchNote}
								onRename={onRenameFile ? renameNote : undefined}
								onDelete={deleteNote}
								onDuplicate={duplicateFile}
								onNewFileInDir={onNewFileInDir}
								onCreateFromTemplateInDir={onCreateFromTemplateInDir}
								onRequestCreateFolder={onRequestCreateFolder}
								onFocus={focusPane}
								isPinned={pinnedRanks.has(note.note_path)}
								onTogglePinned={togglePinnedFile}
								nowMs={nowMs}
								isRenaming={Boolean(onRenameFile) && renamingPath === note.note_path}
								onCommitRename={commitRename}
								onCancelRename={cancelRename}
								appearance={itemAppearance[note.note_path] ?? null}
								onOpenAppearancePicker={openAppearancePicker}
								statusColors={statusColors}
								taskSummary={
									note.is_markdown ? (taskSummariesByPath?.[note.note_path] ?? null) : null
								}
							/>
						);
					})}
				</ul>
			</>
		);
	})();

	return (
		<aside
			ref={paneRef}
			className="folioNotesPane"
			aria-label={t("folio.listAria")}
			aria-busy={isLoading || isFetchingNextPage}
			tabIndex={-1}
			onKeyDown={(event) => {
				if (isFolioFilterShortcut(event)) {
					event.preventDefault();
					searchInputRef.current?.focus();
					searchInputRef.current?.select();
					return;
				}
				if (isEditableTarget(event.target)) return;
				if (event.key === "ArrowDown" || event.key === "ArrowUp") {
					event.preventDefault();
					void openAdjacentNote(event.key === "ArrowDown" ? 1 : -1);
					return;
				}
				if (event.key === "Enter") {
					event.preventDefault();
					const note = selectedIndex >= 0 ? sortedNotes[selectedIndex] : null;
					if (note) openNote(note.note_path);
					return;
				}
				if (isDeleteKey(event)) {
					const row =
						event.target instanceof HTMLElement
							? event.target.closest<HTMLElement>("[data-folio-note-path]")
							: null;
					const pathFromFocusedRow = event.currentTarget.contains(row)
						? row?.dataset.folioNotePath
						: null;
					const selectedNote = selectedIndex >= 0 ? sortedNotes[selectedIndex] : null;
					const path = pathFromFocusedRow ?? selectedNote?.note_path;
					if (!path) return;
					event.preventDefault();
					void deleteNote(path);
				}
			}}
		>
			<AppearancePicker
				title={t("fileTree.appearance.title")}
				open={appearancePickerPath !== null}
				onOpenChange={(open) => {
					if (!open) setAppearancePickerTarget(null);
				}}
				iconValue={pickerIcon}
				anchor={appearancePickerTarget?.anchor}
				showDefaultIcon
				allowEmoji
				onIconChange={(icon) => {
					updatePickerAppearance({
						icon,
					});
				}}
				showColors
				colorValue={pickerColor}
				colorOptions={EDITOR_TEXT_COLORS}
				onColorChange={(color) => {
					updatePickerAppearance({
						color,
					});
				}}
				onReset={() => updatePickerAppearance({ icon: null, color: null })}
			/>
			<FolioScopeHeader
				count={totalCount}
				searchInputRef={searchInputRef}
				searchQuery={searchQuery}
				sortMode={folioSortMode}
				onSearchQueryChange={setSearchQuery}
				onSortModeChange={setFolioSortMode}
				onNewNote={(dirPath) => void createNote(dirPath)}
			/>
			{body}
		</aside>
	);
});
