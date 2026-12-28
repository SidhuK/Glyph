import { useVirtualizer } from "@tanstack/react-virtual";
import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { useFolderArchive } from "../../../hooks/useFolderArchive";
import { extractErrorMessage } from "../../../lib/errorUtils";
import { basename, parentDir } from "../../../utils/path";
import { ChevronRight } from "../../Icons";
import { getFileTypeInfo } from "../../filetree/fileTypeUtils";
import { Button } from "../../ui/shadcn/button";
import { useArchivedFolderFiles } from "./useArchivedFolderFiles";

interface ArchivedFolderViewProps {
	folder: string;
	onBack: () => void;
	onOpenFile: (relPath: string) => Promise<void>;
}

const ARCHIVED_FILE_ROW_HEIGHT = 32;

export function ArchivedFolderView({ folder, onBack, onOpenFile }: ArchivedFolderViewProps) {
	const { t } = useTranslation("shell");
	const folderArchive = useFolderArchive();
	const filesQuery = useArchivedFolderFiles(folder);
	const files = filesQuery.data?.files ?? [];
	const [paneElement, setPaneElement] = useState<HTMLElement | null>(null);
	const [scrollMargin, setScrollMargin] = useState(0);
	const listRef = useCallback((list: HTMLUListElement | null) => {
		const pane = list?.closest(".activityTimelinePane");
		if (!list || !pane) return;
		setScrollMargin(
			list.getBoundingClientRect().top - pane.getBoundingClientRect().top + pane.scrollTop,
		);
	}, []);
	const rowVirtualizer = useVirtualizer<HTMLElement, HTMLLIElement>({
		count: files.length,
		estimateSize: () => ARCHIVED_FILE_ROW_HEIGHT,
		getItemKey: (index) => files[index]?.rel_path ?? index,
		getScrollElement: () => paneElement,
		scrollMargin,
		overscan: 8,
	});
	const name = basename(folder);

	return (
		<section ref={setPaneElement} className="activityTimelinePane archivedFolderPane">
			<header className="activityTimelineHeader">
				<nav className="archivedFolderBreadcrumb" aria-label={t("breadcrumbs.label")}>
					<button type="button" onClick={onBack}>
						{t("sidebar.archive")}
					</button>
					<ChevronRight size="var(--icon-xs)" aria-hidden="true" />
					<span aria-current="page">{name}</span>
				</nav>
				<div className="archivedFolderTitleRow">
					<h1 className="activityTimelineTitle" title={folder}>
						{name}
					</h1>
					<Button
						type="button"
						variant="secondary"
						size="sm"
						disabled={folderArchive.isPending}
						onClick={() => folderArchive.setArchived(folder, false)}
					>
						{t("noteCollections.unarchiveFolder")}
					</Button>
				</div>
				{filesQuery.data ? (
					<p className="archivedFolderSummary">
						{filesQuery.data.truncated
							? t("folio.filesTruncated", { count: files.length })
							: t("noteCollections.folderHidden", { count: files.length })}
					</p>
				) : null}
				{filesQuery.error ? (
					<p className="archivedFolderSummary" role="alert">
						{extractErrorMessage(filesQuery.error)}
					</p>
				) : null}
			</header>
			{files.length > 0 ? (
				<ul
					ref={listRef}
					className="archivedFolderFiles"
					style={{ height: rowVirtualizer.getTotalSize() }}
				>
					{rowVirtualizer.getVirtualItems().map((virtualItem) => {
						const file = files[virtualItem.index];
						if (!file) return null;
						const { Icon, color } = getFileTypeInfo(file.rel_path, file.is_markdown);
						const subfolder = parentDir(file.rel_path).slice(folder.length + 1);
						return (
							<li
								key={virtualItem.key}
								style={{
									height: virtualItem.size,
									transform: `translateY(${virtualItem.start - scrollMargin}px)`,
								}}
							>
								<button
									type="button"
									title={file.rel_path}
									onClick={() => void onOpenFile(file.rel_path)}
								>
									<Icon
										size="var(--icon-lg)"
										style={file.is_markdown ? undefined : { color }}
										aria-hidden="true"
									/>
									<span className="archivedFolderFileName">{file.name}</span>
									{subfolder ? <span className="archivedFolderFileParent">{subfolder}</span> : null}
								</button>
							</li>
						);
					})}
				</ul>
			) : null}
		</section>
	);
}
