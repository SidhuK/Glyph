import type { VirtualItem, Virtualizer } from "@tanstack/react-virtual";
import { memo } from "react";
import type { FileTreeAppearance, NoteTaskSummary } from "../../../lib/tauri";
import { TaskProgressIndicator } from "../../checklists/TaskProgressIndicator";
import { springPresets } from "../../ui/animations";
import { AllDocsCard, prepareAllDocsCardProps } from "../AllDocsCard";
import type { ActivityCardRow } from "./useActivityFeedRows";

interface ActivityFeedProps {
	virtualRows: ActivityCardRow[];
	virtualItems: VirtualItem[];
	rowVirtualizer: Virtualizer<HTMLElement, HTMLDivElement>;
	itemAppearance: Record<string, FileTreeAppearance>;
	selectedNotePath: string | null;
	taskSummariesByPath: Record<string, NoteTaskSummary>;
	shouldReduceMotion: boolean;
	onSelectNote: (notePath: string) => void;
	onOpenFile: (relPath: string) => Promise<void>;
}

export function ActivityFeed({
	virtualRows,
	virtualItems,
	rowVirtualizer,
	itemAppearance,
	selectedNotePath,
	taskSummariesByPath,
	shouldReduceMotion,
	onSelectNote,
	onOpenFile,
}: ActivityFeedProps) {
	return (
		<div
			className="activityFeed"
			style={{ height: `${rowVirtualizer.getTotalSize()}px` }}
		>
			{virtualItems.map((virtualRow) => {
				const row = virtualRows[virtualRow.index];
				if (!row) return null;
				return (
					<div
						key={row.id}
						data-index={virtualRow.index}
						ref={rowVirtualizer.measureElement}
						className="activityVirtualRow"
						style={{
							transform: `translateY(${virtualRow.start - rowVirtualizer.options.scrollMargin}px)`,
						}}
					>
						<ActivityCardsRow
							row={row}
							itemAppearance={itemAppearance}
							selectedNotePath={selectedNotePath}
							taskSummariesByPath={taskSummariesByPath}
							shouldReduceMotion={shouldReduceMotion}
							onSelectNote={onSelectNote}
							onOpenFile={onOpenFile}
						/>
					</div>
				);
			})}
		</div>
	);
}

interface ActivityCardsRowProps {
	row: ActivityCardRow;
	itemAppearance: Record<string, FileTreeAppearance>;
	selectedNotePath: string | null;
	taskSummariesByPath: Record<string, NoteTaskSummary>;
	shouldReduceMotion: boolean;
	onSelectNote: (notePath: string) => void;
	onOpenFile: (relPath: string) => Promise<void>;
}

const ActivityCardsRow = memo(function ActivityCardsRow({
	row,
	itemAppearance,
	selectedNotePath,
	taskSummariesByPath,
	shouldReduceMotion,
	onSelectNote,
	onOpenFile,
}: ActivityCardsRowProps) {
	return (
		<section className="activityCardsOnlyRow">
			<div className="allDocsGrid">
				{row.notes.map((note, noteIndex) => {
					const absoluteNoteIndex = row.startIndex + noteIndex;
					const cardProps = prepareAllDocsCardProps({
						note,
						index: absoluteNoteIndex,
						sectionIndex: 0,
						selectedNotePath,
						taskSummariesByPath,
						selectNote: onSelectNote,
						onOpenFile,
					});
					return (
						<AllDocsCard
							key={note.note_path}
							{...cardProps}
							noteAppearance={itemAppearance[note.note_path] ?? null}
							shouldReduceMotion={shouldReduceMotion}
							springPreset={springPresets.snappy}
							TaskProgressComponent={TaskProgressIndicator}
						/>
					);
				})}
			</div>
		</section>
	);
});
