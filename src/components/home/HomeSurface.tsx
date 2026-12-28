import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useFileTreeContext } from "../../contexts";
import { extractErrorMessage } from "../../lib/errorUtils";
import { invalidateAllDocsPrefetch } from "../../lib/navigationPrefetch";
import { HomeCards } from "./HomeCards";
import { HomeHeading } from "./HomeHeading";
import { HomeShelf } from "./HomeShelf";
import { type Flight, doorsFor, shelfTopFor } from "./homeFlight";
import { folderMouths, headingHeight, layoutShelf } from "./homeLayout";
import { colorOf, foldersAbove } from "./homeModel";
import { useElementSize } from "./useElementSize";
import type { HomeDates } from "./useHomeDates";
import type { HomeNotes } from "./useHomeNotes";
import { useTextScale } from "./useTextScale";
import { type DaySpan, spanLabel } from "./year/daySpan";

interface HomeSurfaceProps {
	home: HomeNotes;
	dates: HomeDates;
	today: Date;
	scopeName: string | null;
	span: DaySpan | null;
	flight: Flight;
	pane: HTMLElement | null;
	onPlace: (path: string | null) => void;
	onSpan: (span: DaySpan | null) => void;
	onGlance: (path: string | null) => void;
	onOpenNote: (path: string) => void;
}

export function HomeSurface({
	home,
	dates,
	today,
	scopeName,
	span,
	flight,
	pane,
	onPlace,
	onSpan,
	onGlance,
	onOpenNote,
}: HomeSurfaceProps) {
	const { t, i18n } = useTranslation("shell");
	const { itemAppearance } = useFileTreeContext();
	const { ref, width, top } = useElementSize(0);
	const { view, activity, cards, isLoading, error } = home;
	const { place } = view;
	const { folders, previousFolders, count } = activity;
	const textScale = useTextScale();
	const shelf = useMemo(
		() => layoutShelf(folders.length, width, textScale),
		[folders.length, width, textScale],
	);
	const headingTitle = () => {
		if (span) return spanLabel(span, today, i18n.language);
		return scopeName ?? (folders.length ? t("home.recent") : null);
	};
	const countLabel = () => {
		if (!span && !scopeName) return null;
		return span && scopeName && place === null
			? t("home.noteCountIn", { count, name: scopeName })
			: t("home.noteCount", { count });
	};
	const title = headingTitle();
	const cardsTop = shelf.height + (title ? headingHeight(textScale) : 0);
	const shelfTop = shelfTopFor(place, textScale);
	const mouths = useMemo(() => folderMouths(folders, shelf, shelfTop), [folders, shelf, shelfTop]);
	const doors = useMemo(
		() => doorsFor(flight, mouths, previousFolders, width, textScale),
		[flight, mouths, previousFolders, width, textScale],
	);
	const above = place === null ? [] : foldersAbove(place);
	const openAbove = (path: string | null) => {
		onSpan(null);
		if (path !== place) onPlace(path);
	};
	const isSettled = !error && !cards.isLoading;
	const isEmpty = isSettled && !span && count === 0 && cards.cards.length === 0;
	const isReady = width > 0 && !isLoading;
	return (
		<div ref={ref} className="homeSurface" aria-busy={isLoading}>
			{isReady ? (
				<>
					<HomeShelf
						folders={folders}
						counts={activity.folderCounts}
						layout={shelf}
						top={shelfTop}
						doors={doors}
						previews={cards.previews}
						titleOf={dates.titleOf}
						onPlace={onPlace}
						onGlance={onGlance}
					/>
					{title ? (
						<HomeHeading
							height={headingHeight(textScale)}
							top={place === null ? shelf.height : 0}
							above={place === null ? null : span ? [...above, place] : above}
							title={title}
							countLabel={countLabel()}
							folder={place !== null && !span ? { color: colorOf(place, itemAppearance) } : null}
							onAbove={openAbove}
							onClose={
								span ? () => onSpan(null) : scopeName && place === null ? () => onPlace(null) : null
							}
						/>
					) : null}
					<HomeCards
						list={cards}
						place={place}
						dates={dates}
						width={width}
						textScale={textScale}
						mouths={mouths}
						flight={flight}
						doors={doors}
						pane={pane}
						top={cardsTop}
						scrollMargin={top + cardsTop}
						onOpenNote={onOpenNote}
					/>
					{isEmpty ? (
						<p className="homeNotice" style={{ marginTop: cardsTop }}>
							{t("home.empty")}
						</p>
					) : null}
				</>
			) : null}
			{error ? (
				<div className="homeNotice" style={{ marginTop: cardsTop }} role="alert">
					<p>{t("home.loadError", { message: extractErrorMessage(error) })}</p>
					<button type="button" onClick={invalidateAllDocsPrefetch}>
						{t("home.retry")}
					</button>
				</div>
			) : null}
		</div>
	);
}
