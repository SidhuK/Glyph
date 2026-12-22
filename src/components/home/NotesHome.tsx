import { startOfDay } from "date-fns";
import { MotionConfig } from "motion/react";
import { useCallback, useDeferredValue, useMemo, useState } from "react";
import { useFileTreeContext, useUILayoutContext } from "../../contexts";
import { useMinuteClock } from "../../hooks/useMinuteClock";
import { basename, parentDir } from "../../utils/path";
import { folioScopeName } from "../folio/folioScopeName";
import { HomeHeader } from "./HomeHeader";
import { HomeSurface } from "./HomeSurface";
import { colorOf } from "./homeModel";
import { useHomeDates } from "./useHomeDates";
import { useHomeNotes } from "./useHomeNotes";
import { useSearchShortcut } from "./useSearchShortcut";
import { YearTray } from "./year/YearTray";
import type { DaySpan } from "./year/daySpan";

interface NotesHomeProps {
	focused: boolean;
	onOpenFile: (path: string) => Promise<void>;
	onOpenDailyNote: () => void;
	onNewNote: () => void;
}

function scrollPaneToTop(marker: HTMLElement | null) {
	marker?.closest(".homePane")?.scrollTo({ top: 0 });
}

export function NotesHome({ focused, onOpenFile, onOpenDailyNote, onNewNote }: NotesHomeProps) {
	const { itemAppearance, setActiveDirPath } = useFileTreeContext();
	const { folioScope, setFolioScope } = useUILayoutContext();
	const [query, setQuery] = useState("");
	const [span, setSpan] = useState<DaySpan | null>(null);
	const [yearOpen, setYearOpen] = useState(false);
	const [glance, setGlance] = useState<string | null>(null);
	const [pane, setPane] = useState<HTMLElement | null>(null);
	const { frame, searchInput } = useSearchShortcut(focused);
	const search = useDeferredValue(query.trim());
	const nowMs = useMinuteClock();
	const todayMs = startOfDay(nowMs).getTime();
	const today = useMemo(() => new Date(todayMs), [todayMs]);
	const dates = useHomeDates(new Date(nowMs), today);
	const home = useHomeNotes(search, span, glance);
	const { place } = home.view;
	const { focus, trayDays } = home.activity;
	const scopeName = folioScopeName(folioScope);

	const viewKey = JSON.stringify([folioScope, span]);
	const [flight, setFlight] = useState({ viewKey, flying: false });
	if (flight.viewKey !== viewKey) setFlight({ viewKey, flying: true });

	const showPlace = (path: string | null) => {
		setActiveDirPath(path ?? "");
		setFolioScope(path ? { kind: "folder", folderPrefix: path } : { kind: "all" });
	};
	const openNote = useCallback((path: string) => void onOpenFile(path), [onOpenFile]);
	const trayFolder = () => {
		if (focus) return { name: basename(focus), color: colorOf(focus, itemAppearance) };
		return scopeName ? { name: scopeName, color: null } : null;
	};
	return (
		<MotionConfig reducedMotion="user">
			<div
				ref={frame}
				className="homeFrame"
				tabIndex={-1}
				data-year={yearOpen ? "open" : undefined}
				onKeyDown={(event) => {
					if (event.key !== "Escape" || event.nativeEvent.isComposing) return;
					if (span) setSpan(null);
					else if (scopeName) showPlace(place ? parentDir(place) || null : null);
				}}
			>
				<section
					ref={setPane}
					className="homePane"
					onScroll={(event) => {
						if (flight.flying && event.currentTarget.scrollTop > 0) {
							setFlight({ viewKey, flying: false });
						}
					}}
				>
					<span key={`${viewKey}${search}`} ref={scrollPaneToTop} hidden />
					<div className="homeColumn">
						<HomeHeader
							dates={dates}
							query={query}
							scopeName={scopeName}
							searchInput={searchInput}
							onQuery={setQuery}
							onSubmit={() => {
								const [first] = home.cards.cards;
								if (search && first) openNote(first.note_path);
							}}
							onOpenDailyNote={onOpenDailyNote}
							onNewNote={onNewNote}
						/>
						<HomeSurface
							home={home}
							dates={dates}
							today={today}
							search={search}
							scopeName={scopeName}
							span={span}
							flying={flight.flying}
							pane={pane}
							onPlace={showPlace}
							onSpan={setSpan}
							onGlance={setGlance}
							onOpenNote={openNote}
						/>
					</div>
				</section>
				<YearTray
					days={trayDays}
					folder={trayFolder()}
					today={today}
					open={yearOpen}
					span={span}
					onOpen={setYearOpen}
					onSpan={setSpan}
				/>
			</div>
		</MotionConfig>
	);
}
