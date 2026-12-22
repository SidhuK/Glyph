import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useMemo, useState } from "react";
import { ACTIVITY_DOCS_PAGE_SIZE } from "../../../lib/navigationPrefetch";
import type { AllDocsItem } from "../../../lib/tauri";

export interface ActivityCardRow {
	id: string;
	startIndex: number;
	notes: AllDocsItem[];
}

const ACTIVITY_CONTENT_MAX_WIDTH = 860;
/** Matches --all-docs-card-gap, the grid gap on both axes. */
const ACTIVITY_CARD_GAP = 12;

export function useActivityRows(notes: AllDocsItem[]): ActivityCardRow[] {
	return useMemo(() => {
		const rows: ActivityCardRow[] = [];
		for (let startIndex = 0; startIndex < notes.length; startIndex += ACTIVITY_DOCS_PAGE_SIZE) {
			rows.push({
				id: `cards:${startIndex}`,
				startIndex,
				notes: notes.slice(startIndex, startIndex + ACTIVITY_DOCS_PAGE_SIZE),
			});
		}
		return rows;
	}, [notes]);
}

export function useActivityVirtualization(
	paneElement: HTMLElement | null,
	virtualRows: ActivityCardRow[],
) {
	const [paneWidth, setPaneWidth] = useState(0);
	const [feedOffset, setFeedOffset] = useState(0);
	const contentWidth =
		paneWidth <= 0 ? ACTIVITY_CONTENT_MAX_WIDTH : Math.min(paneWidth, ACTIVITY_CONTENT_MAX_WIDTH);
	const minCardWidth = contentWidth <= 640 ? 144 : 160;
	const gap = ACTIVITY_CARD_GAP;
	const columnCount = Math.max(1, Math.floor((contentWidth + gap) / (minCardWidth + gap)));
	const width = (contentWidth - gap * (columnCount - 1)) / columnCount;
	const minHeight = contentWidth <= 640 ? 176 : 184;
	const cardEstimate = Math.max(minHeight, width) + gap;
	const rowVirtualizer = useVirtualizer<HTMLElement, HTMLDivElement>({
		count: virtualRows.length,
		estimateSize: (index) => {
			const row = virtualRows[index];
			if (!row) return 96;
			const noteCount = row.notes.length;
			const cardRows = Math.max(1, Math.ceil(noteCount / columnCount));
			return cardRows * cardEstimate + 24;
		},
		getItemKey: (index) => virtualRows[index]?.id ?? index,
		getScrollElement: () => paneElement,
		scrollMargin: feedOffset,
		// Card rows hold up to a page of cards (~1,500px), so one row of overscan already covers fast scrolls.
		overscan: 1,
	});
	const virtualItems = rowVirtualizer.getVirtualItems();

	useEffect(() => {
		if (!paneElement) return;
		const measureFeedOffset = () => {
			const feed = paneElement.querySelector(".activityFeed");
			if (!feed) return;
			const paneTop = paneElement.getBoundingClientRect().top;
			setFeedOffset(Math.round(feed.getBoundingClientRect().top - paneTop + paneElement.scrollTop));
		};
		const observer = new ResizeObserver((entries) => {
			const paneEntry = entries.find((entry) => entry.target === paneElement);
			if (paneEntry) setPaneWidth(paneEntry.contentRect.width);
			measureFeedOffset();
		});
		const observeChildren = () => {
			for (const child of paneElement.children) observer.observe(child);
		};
		const mutations = new MutationObserver(() => {
			observeChildren();
			measureFeedOffset();
		});
		observer.observe(paneElement);
		observeChildren();
		mutations.observe(paneElement, { childList: true });
		setPaneWidth(paneElement.clientWidth);
		measureFeedOffset();
		return () => {
			observer.disconnect();
			mutations.disconnect();
		};
	}, [paneElement]);

	return { rowVirtualizer, virtualItems };
}
