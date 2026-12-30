import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { AnimatePresence } from "motion/react";
import { useCallback, useMemo } from "react";
import { useFileTreeContext, useSpace } from "../../contexts";
import { useFolioVisibility } from "../../hooks/useFolioVisibility";
import { useVirtualLoadMore } from "../../hooks/useLoadMoreTriggers";
import { statusPropertyColorsQueryOptions } from "../../hooks/useStatusPropertyColors";
import { useTaskSummariesForPaths } from "../../hooks/useTaskSummariesForPaths";
import { basename, parentDir } from "../../utils/path";
import type { EditorTextColor } from "../editor/textColors";
import { type CardExit, NoteCard } from "./NoteCard";
import type { Doors, Flight } from "./homeFlight";
import { type CardContent, type Spot, layoutCards, measurePreview } from "./homeLayout";
import { childFolderOf, colorOf } from "./homeModel";
import type { HomeCardList } from "./useHomeCards";
import type { HomeDates } from "./useHomeDates";

const NO_COLORS: Record<string, EditorTextColor> = {};
const FLIGHT_REACH = 900;
const OVERSCAN = 14;
const LOAD_AHEAD = 24;

function folderLabel(path: string, place: string | null): string | null {
	const parent = parentDir(path);
	return parent && parent !== place ? basename(parent) : null;
}

interface HomeCardsProps {
	list: HomeCardList;
	place: string | null;
	dates: HomeDates;
	width: number;
	textScale: number;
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
	textScale,
	mouths,
	flight,
	doors,
	top,
	pane,
	scrollMargin,
	onOpenNote,
}: HomeCardsProps) {
	const { cards } = list;
	const { itemAppearance, showTaskProgressRings } = useFileTreeContext();
	const { card: shown } = useFolioVisibility();
	const { spacePath } = useSpace();
	const { data: statusColors = NO_COLORS } = useQuery(statusPropertyColorsQueryOptions(spacePath));
	const taskPaths = useMemo(
		() => cards.filter((note) => note.is_markdown).map((note) => note.note_path),
		[cards],
	);
	const tasks = useTaskSummariesForPaths(taskPaths, shown.taskProgress);
	const contents = useMemo(
		() =>
			cards.map((note): CardContent => ({
				lineLengths: shown.preview ? measurePreview(note.preview) : null,
				hasFoot:
					shown.date ||
					(shown.folder && folderLabel(note.note_path, place) !== null) ||
					(shown.taskProgress && showTaskProgressRings && note.is_markdown),
			})),
		[cards, place, showTaskProgressRings, shown],
	);
	const { spots, cardWidth, height } = useMemo(
		() => layoutCards(contents, width, top, textScale),
		[contents, textScale, top, width],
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
					return (
						<NoteCard
							key={path}
							note={note}
							title={dates.titleOf(path)}
							age={shown.date ? dates.ageOf(note) : null}
							preview={shown.preview ? note.preview : null}
							index={index}
							spot={spot}
							width={cardWidth}
							flying={flight.flying}
							mouth={
								spot.y < FLIGHT_REACH
									? (doors.entry ?? mouths.get(childFolderOf(path, place) ?? "") ?? null)
									: null
							}
							folderName={shown.folder ? folderLabel(path, place) : null}
							folderColor={colorOf(parentDir(path), itemAppearance)}
							appearance={itemAppearance[path]}
							tasks={tasks[path]}
							showStatus={shown.status}
							statusColors={statusColors}
							onOpen={onOpenNote}
						/>
					);
				})}
			</AnimatePresence>
		</div>
	);
}
