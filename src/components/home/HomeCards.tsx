import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { AnimatePresence } from "motion/react";
import { useCallback, useMemo } from "react";
import { useFileTreeContext, useSpace } from "../../contexts";
import { useVirtualLoadMore } from "../../hooks/useLoadMoreTriggers";
import { statusPropertyColorsQueryOptions } from "../../hooks/useStatusPropertyColors";
import { useTaskSummariesForPaths } from "../../hooks/useTaskSummariesForPaths";
import { basename, parentDir } from "../../utils/path";
import type { EditorTextColor } from "../editor/textColors";
import { type CardExit, NoteCard } from "./NoteCard";
import type { Doors, Flight } from "./homeFlight";
import { type Spot, layoutCards, measurePreview } from "./homeLayout";
import { childFolderOf, colorOf } from "./homeModel";
import type { HomeCardList } from "./useHomeCards";
import type { HomeDates } from "./useHomeDates";

const NO_COLORS: Record<string, EditorTextColor> = {};
const FLIGHT_REACH = 900;
const OVERSCAN = 14;
const LOAD_AHEAD = 24;

interface HomeCardsProps {
	list: HomeCardList;
	place: string | null;
	dates: HomeDates;
	width: number;
	mouths: Map<string, Spot>;
	flight: Flight;
	doors: Doors;
	top: number;
	pane: HTMLElement | null;
	scrollMargin: number;
	onOpenNote: (path: string) => void;
}

export function HomeCards({
	list,
	place,
	dates,
	width,
	mouths,
	flight,
	doors,
	top,
	pane,
	scrollMargin,
	onOpenNote,
}: HomeCardsProps) {
	const { cards } = list;
	const { itemAppearance } = useFileTreeContext();
	const { spacePath } = useSpace();
	const { data: statusColors = NO_COLORS } = useQuery(statusPropertyColorsQueryOptions(spacePath));
	const taskPaths = useMemo(
		() => cards.filter((note) => note.is_markdown).map((note) => note.note_path),
		[cards],
	);
	const tasks = useTaskSummariesForPaths(taskPaths, true);
	const lineLengths = useMemo(() => cards.map((note) => measurePreview(note.preview)), [cards]);
	const { spots, cardWidth, height } = useMemo(
		() => layoutCards(lineLengths, width, top),
		[lineLengths, top, width],
	);
	const track = useMemo(
		() =>
			cards.map((note, index) => ({
				key: note.note_path,
				size: (index + 1 < spots.length ? spots[index + 1].y : height) - spots[index].y,
			})),
		[cards, height, spots],
	);
	const getItemKey = useCallback((index: number) => track[index].key, [track]);
	const virtualizer = useVirtualizer<HTMLElement, HTMLButtonElement>({
		count: track.length,
		estimateSize: (index) => track[index].size,
		getItemKey,
		getScrollElement: () => pane,
		overscan: OVERSCAN,
		scrollMargin,
	});
	const virtualItems = virtualizer.getVirtualItems();
	useVirtualLoadMore({
		hasMore: list.hasMore,
		isLoading: list.isLoadingMore,
		onLoadMore: list.loadMore,
		virtualItems,
		totalItems: cards.length,
		remainingItems: LOAD_AHEAD,
	});
	const exit: CardExit = {
		flying: flight.flying,
		door: doors.exit,
		leftPlace: flight.previousPlace,
	};
	return (
		<div className="homeCards" style={{ height }}>
			<AnimatePresence initial={false} custom={exit}>
				{virtualItems.map(({ index }) => {
					const note = cards[index];
					const path = note.note_path;
					const spot = spots[index];
					const parent = parentDir(path);
					return (
						<NoteCard
							key={path}
							note={note}
							title={dates.titleOf(path)}
							age={dates.ageOf(note)}
							preview={note.preview}
							index={index}
							spot={spot}
							width={cardWidth}
							flying={flight.flying}
							mouth={
								spot.y < FLIGHT_REACH
									? (doors.entry ?? mouths.get(childFolderOf(path, place) ?? "") ?? null)
									: null
							}
							folderName={parent && parent !== place ? basename(parent) : null}
							folderColor={colorOf(parent, itemAppearance)}
							appearance={itemAppearance[path]}
							tasks={tasks[path]}
							statusColors={statusColors}
							onOpen={onOpenNote}
						/>
					);
				})}
			</AnimatePresence>
		</div>
	);
}
