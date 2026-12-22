import { startOfDay } from "date-fns";
import { MotionConfig } from "motion/react";
import { useCallback, useMemo, useRef, useState } from "react";
import { useFileTreeContext, useUILayoutContext } from "../../contexts";
import { useMinuteClock } from "../../hooks/useMinuteClock";
import { basename, parentDir } from "../../utils/path";
import { folioScopeName } from "../folio/folioScopeName";
import { HomeSurface } from "./HomeSurface";
import type { Flight } from "./homeFlight";
import { colorOf, viewOf } from "./homeModel";
import { useHomeDates } from "./useHomeDates";
import { useHomeNotes } from "./useHomeNotes";
import { YearTray } from "./year/YearTray";
import type { DaySpan } from "./year/daySpan";

interface NotesHomeProps {
	onOpenFile: (path: string) => Promise<void>;
}

function scrollPaneToTop(marker: HTMLElement | null) {
	marker?.closest(".homePane")?.scrollTo({ top: 0 });
}

export function NotesHome({ onOpenFile }: NotesHomeProps) {
	const { itemAppearance, setActiveDirPath } = useFileTreeContext();
	const { folioScope, setFolioScope } = useUILayoutContext();
	const [span, setSpan] = useState<DaySpan | null>(null);
	const [yearOpen, setYearOpen] = useState(false);
	const [glance, setGlance] = useState<string | null>(null);
	const frame = useRef<HTMLDivElement>(null);
	const [pane, setPane] = useState<HTMLElement | null>(null);
	const nowMs = useMinuteClock();
	const todayMs = startOfDay(nowMs).getTime();
	const today = useMemo(() => new Date(todayMs), [todayMs]);
	const dates = useHomeDates(new Date(nowMs), today);
	const scopeName = folioScopeName(folioScope);

	const viewKey = JSON.stringify([folioScope, span]);
	const { place } = viewOf(folioScope);
	const [flight, setFlight] = useState<Flight>({
		viewKey,
		place,
		previousPlace: place,
		flying: false,
	});
	if (flight.viewKey !== viewKey) {
		setFlight({ viewKey, place, previousPlace: flight.place, flying: true });
	}
	const home = useHomeNotes(span, glance, flight.previousPlace);
	const { focus, trayDays } = home.activity;

	const showPlace = (path: string | null) => {
		frame.current?.focus({ preventScroll: true });
		setGlance(null);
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
							setFlight({ ...flight, flying: false });
						}
					}}
				>
					<span key={viewKey} ref={scrollPaneToTop} hidden />
					<div className="homeColumn">
						<HomeSurface
							home={home}
							dates={dates}
							today={today}
							scopeName={scopeName}
							span={span}
							flight={flight}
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
