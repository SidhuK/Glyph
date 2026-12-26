import { useNoteArchive } from "../../hooks/useNoteArchive";
import { useSetNoteStatus } from "../../hooks/useSetNoteStatus";
import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { useDraggable } from "@dnd-kit/react";
import { PinIcon } from "@hugeicons/core-free-icons";
import { type CSSProperties, forwardRef, memo, useCallback, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useEditorContext, useSpace } from "../../contexts";
import { useHoverPrefetch } from "../../hooks/useHoverPrefetch";
import { openMarkdownInExternalWindow } from "../../lib/externalMarkdown";
import { type NativeContextMenuEvent, showNativeContextMenu } from "../../lib/nativeContextMenu";
import type { FolioListVisibility } from "../../lib/settings/folioVisibility";
import type { FileTreeAppearance, NoteTaskSummary } from "../../lib/tauri";
import { invoke } from "../../lib/tauri";
import { basename, displayNameFromPath, parentDir, splitEditableFileName } from "../../utils/path";
import { AppearanceIcon } from "../AppearanceIcon";
import { InlineRenameInput } from "../InlineRenameInput";
import { TaskProgressIndicator } from "../checklists/TaskProgressIndicator";
import {
	type EditorTextColor,
	getEditorTextColorOption,
	isEditorTextColor,
} from "../editor/textColors";
import { buildFileTreeFileNativeMenu } from "../filetree/fileTreeNativeContextMenu";
import {
	FILE_TREE_ENTRY_SENSORS,
	FILE_TREE_ENTRY_TYPE,
	fileTreeEntryDragId,
} from "../filetree/fileTreeDnd";
import { FolioNoteDetails } from "./FolioNoteDetails";
import { FolioNoteMoreButton } from "./FolioNoteMoreButton";
import { FolioNoteStatusIcon } from "./FolioNoteStatusIcon";
import { folioRowShape } from "./folioRowShape";
import type { FolioItem } from "./useFolioNotes";

interface FolioNoteListItemProps {
	note: FolioItem;
	selected: boolean;
	onOpen: (path: string) => void;
	onOpenInNewTab: (path: string) => void;
	onShowInFolder: (path: string) => void;
	onPrefetch: (path: string) => void;
	onRename?: (path: string) => void;
	onDelete: (path: string) => void;
	onDuplicate: (path: string) => void;
	onNewFileInDir: (dirPath: string) => unknown;
	onCreateFromTemplateInDir: (dirPath: string) => unknown;
	onRequestCreateFolder: (dirPath: string) => unknown;
	onFocus: () => void;
	isPinned: boolean;
	onTogglePinned: (path: string) => Promise<void> | void;
	nowMs: number;
	taskSummary?: NoteTaskSummary | null;
	statusColors: Record<string, EditorTextColor>;
	isRenaming?: boolean;
	onCommitRename: (path: string, nextName: string) => Promise<boolean> | boolean;
	onCancelRename: () => void;
	appearance?: FileTreeAppearance | null;
	shown: FolioListVisibility;
	showFolder: boolean;
	onOpenAppearancePicker: (path: string) => void;
	className?: string;
	virtualStart?: number;
	virtualIndex?: number;
}

const FOLIO_DRAG_CLICK_DISTANCE_PX = 5;

export const FolioNoteListItem = memo(
	forwardRef<HTMLLIElement, FolioNoteListItemProps>(function FolioNoteListItem(
		{
			note,
			selected,
			onOpen,
			onOpenInNewTab,
			onShowInFolder,
			onPrefetch,
			onRename,
			onDelete,
			onDuplicate,
			onNewFileInDir,
			onCreateFromTemplateInDir,
			onRequestCreateFolder,
			onFocus,
			isPinned,
			onTogglePinned,
			nowMs,
			taskSummary = null,
			statusColors,
			isRenaming = false,
			onCommitRename,
			onCancelRename,
			appearance = null,
			shown,
			showFolder,
			onOpenAppearancePicker,
			className,
			virtualStart,
			virtualIndex,
		},
		ref,
	) {
		const { t } = useTranslation("shell");
		const untitledLabel = t("folio.untitled");
		const title = displayNameFromPath(note.note_path) || untitledLabel;
		const isMarkdown = note.is_markdown;
		const shape = folioRowShape(note, shown, showFolder);
		const { spacePath } = useSpace();
		const { getEditorState, saveCurrentEditor } = useEditorContext();
		const { stem: fileStem, ext: fileExt } = splitEditableFileName(basename(note.note_path));
		const customColor =
			appearance?.color && isEditorTextColor(appearance.color) ? appearance.color : null;
		const rowStyle = customColor
			? ({
					"--folio-file-color": `var(${getEditorTextColorOption(customColor).cssVar})`,
				} as CSSProperties)
			: undefined;
		const extBadge = !isMarkdown && fileExt ? fileExt.slice(1) : "";
		const folder = parentDir(note.note_path);
		const taskProgress =
			taskSummary && taskSummary.total_count > 0 ? (
				<TaskProgressIndicator summary={taskSummary} className="folioNoteTaskProgress" />
			) : null;
		const { cancelHoverPrefetch, hoverPrefetchProps } = useHoverPrefetch(() => {
			if (isMarkdown) onPrefetch(note.note_path);
		});
		const dragOriginRef = useRef<{ x: number; y: number } | null>(null);
		const suppressDragClickRef = useRef(false);
		const {
			ref: draggableRef,
			handleRef,
			isDragging,
		} = useDraggable({
			id: fileTreeEntryDragId("file", note.note_path),
			type: FILE_TREE_ENTRY_TYPE,
			sensors: FILE_TREE_ENTRY_SENSORS,
			data: {
				path: note.note_path,
				kind: "file",
			},
		});
		const setRowRef = useCallback(
			(element: HTMLButtonElement | null) => {
				draggableRef(element);
				handleRef(element);
			},
			[draggableRef, handleRef],
		);
		const handleRevealInFinder = useCallback(async () => {
			try {
				await invoke("space_reveal_path", { path: note.note_path });
			} catch (error) {
				console.error("Failed to show file in Finder", error);
			}
		}, [note.note_path]);
		const handleOpenInSeparateWindow = useCallback(async () => {
			const editorState = getEditorState();
			if (editorState?.relPath === note.note_path && editorState.isDirty) {
				await saveCurrentEditor();
			}
			await openMarkdownInExternalWindow(note.note_path);
		}, [getEditorState, note.note_path, saveCurrentEditor]);
		const archive = useNoteArchive();
		const setNoteStatus = useSetNoteStatus();
		const handleContextMenu = useCallback(
			(event: NativeContextMenuEvent) => {
				void showNativeContextMenu(
					event,
					buildFileTreeFileNativeMenu({
						path: note.note_path,
						spacePath,
						isMarkdown,
						isPinned,
						onOpen: () => onOpen(note.note_path),
						onOpenInNewTab: () => onOpenInNewTab(note.note_path),
						onOpenInNewWindow: () => void handleOpenInSeparateWindow(),
						onBrowseFolder: () => onShowInFolder(note.note_path),
						onRevealInFinder: () => void handleRevealInFinder(),
						...(onRename ? { onRename: () => onRename(note.note_path) } : {}),
						onDuplicate: () => onDuplicate(note.note_path),
						onTogglePinned: () => void onTogglePinned(note.note_path),
						onOpenAppearancePicker: () => onOpenAppearancePicker(note.note_path),
						status: note.status,
						onSetStatus: (nextStatus) => setNoteStatus(note.note_path, nextStatus),
						onNewFile: () => void onNewFileInDir(folder),
						onCreateFromTemplate: () => void onCreateFromTemplateInDir(folder),
						onCreateFolder: () => void onRequestCreateFolder(folder),
						onDelete: () => onDelete(note.note_path),
						onArchive: archive.enabled
							? () => archive.setArchived([note.note_path], true)
							: undefined,
					}),
				).catch((error: unknown) => {
					console.error("Failed to show folio context menu", error);
				});
			},
			[
				archive,
				setNoteStatus,
				folder,
				handleOpenInSeparateWindow,
				handleRevealInFinder,
				isMarkdown,
				isPinned,
				note.note_path,
				onCreateFromTemplateInDir,
				onDelete,
				onDuplicate,
				onNewFileInDir,
				onOpen,
				onOpenAppearancePicker,
				onOpenInNewTab,
				onRename,
				onRequestCreateFolder,
				onShowInFolder,
				onTogglePinned,
				spacePath,
			],
		);
		const pinIcon = isPinned ? (
			<>
				<HugeiconsIcon
					icon={PinIcon}
					size="var(--icon-sm)"
					className="folioNotePinIcon pinnedFileIcon"
					aria-hidden="true"
				/>
				<span className="sr-only">{t("sidebar.pinned")}</span>
			</>
		) : null;
		const statusIcon = shown.status ? (
			<FolioNoteStatusIcon status={note.status} colors={statusColors} />
		) : null;
		const customIcon = appearance?.icon ? (
			<AppearanceIcon iconName={appearance.icon} className="folioNoteCustomIcon" />
		) : null;
		const rowDetails = (
			<FolioNoteDetails
				note={note}
				title={title}
				shown={shown}
				showsMeta={shape.showsMeta}
				showFolder={showFolder}
				nowMs={nowMs}
			/>
		);
		const fileDetails = (
			<span className="folioFileLine">
				{isRenaming ? null : pinIcon}
				{isRenaming ? null : customIcon}
				<span className="folioFileName">{fileStem || title}</span>
				{extBadge ? <span className="fileTreeExtBadge">{extBadge}</span> : null}
			</span>
		);

		return (
			<li
				ref={ref}
				className={`folioNoteListItem${className ? ` ${className}` : ""}`}
				style={
					virtualStart === undefined ? undefined : { transform: `translateY(${virtualStart}px)` }
				}
				data-index={virtualIndex}
				data-shape={shape.kind}
			>
				{isRenaming ? (
					<div
						className="folioNoteRow"
						data-state={selected ? "selected" : "idle"}
						data-folio-note-path={note.note_path}
						title={note.note_path}
						style={rowStyle}
						data-pinned={isPinned ? "true" : undefined}
					>
						<span className="folioNoteRowTop">
							{pinIcon}
							{isMarkdown ? statusIcon : null}
							{customIcon}
							<InlineRenameInput
								key={`${note.note_path}:${fileStem}`}
								initialValue={fileStem || displayNameFromPath(note.note_path) || untitledLabel}
								className="plainTextInput folioNoteRenameInput"
								placeholder={untitledLabel}
								onCommit={(draftName) => {
									const initialName =
										fileStem || displayNameFromPath(note.note_path) || untitledLabel;
									const nextStem = draftName.trim() || fileStem || initialName.trim();
									return onCommitRename(note.note_path, `${nextStem}${fileExt}`);
								}}
								onCancel={onCancelRename}
							/>
							{taskProgress}
						</span>
						{isMarkdown ? rowDetails : fileDetails}
					</div>
				) : (
					<button
						ref={setRowRef}
						type="button"
						className="folioNoteRow"
						data-state={selected ? "selected" : "idle"}
						data-folio-note-path={note.note_path}
						aria-current={selected ? "page" : undefined}
						onClick={(event) => {
							cancelHoverPrefetch();
							if (suppressDragClickRef.current) {
								suppressDragClickRef.current = false;
								return;
							}
							if (isMarkdown && (event.metaKey || event.ctrlKey)) {
								onOpenInNewTab(note.note_path);
								return;
							}
							onOpen(note.note_path);
						}}
						onPointerDown={(event) => {
							event.currentTarget.setPointerCapture(event.pointerId);
							dragOriginRef.current = { x: event.clientX, y: event.clientY };
							suppressDragClickRef.current = false;
						}}
						onPointerMove={(event) => {
							const origin = dragOriginRef.current;
							if (!origin) return;
							const distanceX = event.clientX - origin.x;
							const distanceY = event.clientY - origin.y;
							if (
								distanceX * distanceX + distanceY * distanceY >=
								FOLIO_DRAG_CLICK_DISTANCE_PX * FOLIO_DRAG_CLICK_DISTANCE_PX
							) {
								suppressDragClickRef.current = true;
							}
						}}
						onPointerCancel={() => {
							dragOriginRef.current = null;
							suppressDragClickRef.current = false;
						}}
						onContextMenu={handleContextMenu}
						onDoubleClick={() => {
							if (isMarkdown) onOpenInNewTab(note.note_path);
						}}
						onAuxClick={(event) => {
							cancelHoverPrefetch();
							if (isMarkdown && event.button === 1) onOpenInNewTab(note.note_path);
						}}
						{...hoverPrefetchProps}
						onFocus={(event) => {
							if (event.target !== event.currentTarget) return;
							onFocus();
							if (isMarkdown) onPrefetch(note.note_path);
						}}
						title={note.note_path}
						style={rowStyle}
						data-draggable="true"
						data-dragging={isDragging ? "true" : undefined}
						data-pinned={isPinned ? "true" : undefined}
					>
						{isMarkdown ? (
							<>
								<span className="folioNoteRowTop">
									{pinIcon}
									{statusIcon}
									{customIcon}
									<span className="folioNoteTitle">{title}</span>
									{taskProgress}
								</span>
								{rowDetails}
							</>
						) : (
							fileDetails
						)}
					</button>
				)}
				{isRenaming ? null : <FolioNoteMoreButton onOpenMenu={handleContextMenu} />}
			</li>
		);
	}),
);
