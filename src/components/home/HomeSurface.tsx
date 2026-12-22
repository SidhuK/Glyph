import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { extractErrorMessage } from "../../lib/errorUtils";
import { invalidateAllDocsPrefetch } from "../../lib/navigationPrefetch";
import { HomeCards } from "./HomeCards";
import { HomeHeading } from "./HomeHeading";
import { HomeShelf } from "./HomeShelf";
import { folderMouth, layoutShelf } from "./homeLayout";
import { foldersAbove } from "./homeModel";
import { useElementHeight, useElementSize } from "./useElementSize";
import type { HomeDates } from "./useHomeDates";
import type { HomeNotes } from "./useHomeNotes";
import { type DaySpan, spanLabel } from "./year/daySpan";

interface HomeSurfaceProps {
	home: HomeNotes;
	dates: HomeDates;
	today: Date;
	scopeName: string | null;
	span: DaySpan | null;
	flying: boolean;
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
	flying,
	pane,
	onPlace,
	onSpan,
	onGlance,
	onOpenNote,
}: HomeSurfaceProps) {
	const { t, i18n } = useTranslation("shell");
	const { ref, width, top } = useElementSize(0);
	const heading = useElementHeight();
	const { view, activity, cards, isLoading, error } = home;
	const { folders, count } = activity;
	const shelf = useMemo(() => layoutShelf(folders.length, width), [folders.length, width]);
	const headingTitle = () => {
		if (span) return spanLabel(span, today, i18n.language);
		return scopeName ?? (folders.length ? t("home.recent") : null);
	};
	const countLabel = () => {
		if (!span && !scopeName) return null;
		return span && scopeName
			? t("home.noteCountIn", { count, name: scopeName })
			: t("home.noteCount", { count });
	};
	const close = () => (span ? onSpan(null) : onPlace(null));
	const title = headingTitle();
	const headingHeight = title ? heading.height : 0;
	const mouths = useMemo(
		() =>
			new Map(
				folders.map(({ path }, index) => [path, folderMouth(shelf, headingHeight, index)] as const),
			),
		[folders, headingHeight, shelf],
	);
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
						place={view.place}
						previews={cards.previews}
						titleOf={dates.titleOf}
						onPlace={onPlace}
						onGlance={onGlance}
					/>
					{title ? (
						<HomeHeading
							sizeRef={heading.ref}
							above={view.place && !span ? foldersAbove(view.place) : []}
							title={title}
							countLabel={countLabel()}
							innerFolders={activity.innerFolders}
							onPlace={onPlace}
							onClose={span || scopeName ? close : null}
						/>
					) : null}
					<HomeCards
						list={cards}
						place={view.place}
						dates={dates}
						width={width}
						mouths={mouths}
						flying={flying}
						pane={pane}
						scrollMargin={top + shelf.height + headingHeight}
						onOpenNote={onOpenNote}
					/>
					{isEmpty ? <p className="homeNotice">{t("home.empty")}</p> : null}
				</>
			) : null}
			{error ? (
				<div className="homeNotice" role="alert">
					<p>{t("home.loadError", { message: extractErrorMessage(error) })}</p>
					<button type="button" onClick={invalidateAllDocsPrefetch}>
						{t("home.retry")}
					</button>
				</div>
			) : null}
		</div>
	);
}
