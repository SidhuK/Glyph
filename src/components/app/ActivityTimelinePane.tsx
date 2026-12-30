import { useReducedMotion } from "motion/react";
import { type ReactNode, memo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useFileTreeContext, useSpace, useUILayoutContext } from "../../contexts";
import { useVirtualLoadMore } from "../../hooks/useLoadMoreTriggers";
import { Button } from "../ui/shadcn/button";
import { CanvasPaneAwait } from "./CanvasPaneAwait";
import { ActivityFeed } from "./activity/ActivityFeed";
import { useActivityRows, useActivityVirtualization } from "./activity/useActivityFeedRows";
import { useNoteCollection } from "./activity/useNoteCollection";

interface ActivityTimelinePaneProps {
	kind: "inbox" | "archive";
	archivedFolders?: ReactNode;
	onOpenFile: (relPath: string) => Promise<void>;
}

export const ActivityTimelinePane = memo(function ActivityTimelinePane({
	kind,
	archivedFolders = null,
	onOpenFile,
}: ActivityTimelinePaneProps) {
	const { itemAppearance } = useFileTreeContext();
	const { t } = useTranslation("shell");
	const { spacePath } = useSpace();
	const { templateFolder, defaultNewNoteFolder, settingsSpacePath, openSettings, archiveEnabled } =
		useUILayoutContext();
	const folder = kind === "inbox" && settingsSpacePath === spacePath ? defaultNewNoteFolder : null;
	const needsSetup =
		(kind === "inbox" && !folder) ||
		(kind === "archive" && (!archiveEnabled || settingsSpacePath !== spacePath));
	const shouldReduceMotion = useReducedMotion() ?? false;
	const [paneElement, setPaneElement] = useState<HTMLElement | null>(null);
	const [selectedNotePath, setSelectedNotePath] = useState<string | null>(null);
	const { notes, notesQuery, taskSummariesByPath } = useNoteCollection({
		folder,
		templateFolder,
		archived: kind === "archive",
		enabled: Boolean(spacePath) && !needsSetup,
	});
	const hasMore = !needsSetup && notesQuery.hasNextPage;
	const virtualRows = useActivityRows(notes);
	const { rowVirtualizer, virtualItems } = useActivityVirtualization(paneElement, virtualRows);

	useVirtualLoadMore({
		hasMore,
		isLoading: notesQuery.isFetchingNextPage,
		onLoadMore: notesQuery.fetchNextPage,
		virtualItems,
		totalItems: virtualRows.length,
		remainingItems: 6,
	});

	if (needsSetup) {
		return (
			<section className="activityTimelinePane">
				<header className="activityTimelineHeader">
					<h1 className="activityTimelineTitle">{t(`sidebar.${kind}`)}</h1>
				</header>
				<div className="activityTimelineActions">
					<Button variant="secondary" onClick={() => openSettings("space")}>
						{t(
							kind === "archive"
								? "noteCollections.enableArchive"
								: "noteCollections.configureInbox",
						)}
					</Button>
				</div>
			</section>
		);
	}

	if (notesQuery.isLoading) {
		return <CanvasPaneAwait variant="all-docs" />;
	}

	if (notesQuery.error) {
		return (
			<div className="databaseLoadingState">
				{t("activity.loadError", {
					message:
						notesQuery.error instanceof Error ? notesQuery.error.message : String(notesQuery.error),
				})}
			</div>
		);
	}

	return (
		<section ref={setPaneElement} className="activityTimelinePane">
			<header className="activityTimelineHeader">
				<h1 className="activityTimelineTitle">{t(`sidebar.${kind}`)}</h1>
			</header>
			{archivedFolders}
			{archivedFolders && notes.length > 0 ? (
				<h2 className="archiveSectionTitle">{t("noteCollections.notesSection")}</h2>
			) : null}
			{notes.length > 0 ? (
				<ActivityFeed
					virtualRows={virtualRows}
					virtualItems={virtualItems}
					rowVirtualizer={rowVirtualizer}
					itemAppearance={itemAppearance}
					selectedNotePath={selectedNotePath}
					taskSummariesByPath={taskSummariesByPath}
					shouldReduceMotion={shouldReduceMotion}
					onSelectNote={setSelectedNotePath}
					onOpenFile={onOpenFile}
				/>
			) : archivedFolders ? null : (
				<p className="activityTimelineEmpty">
					{t(kind === "inbox" ? "noteCollections.inboxEmpty" : "noteCollections.archiveEmpty")}
				</p>
			)}
			{hasMore ? (
				<div className="activityTimelineActions">
					<Button
						type="button"
						variant="secondary"
						size="sm"
						disabled={notesQuery.isFetchingNextPage}
						onClick={() => void notesQuery.fetchNextPage()}
					>
						{t(notesQuery.isFetchingNextPage ? "activity.loadingOlder" : "activity.loadOlder")}
					</Button>
				</div>
			) : null}
		</section>
	);
});
