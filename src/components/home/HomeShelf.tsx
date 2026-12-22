import { AnimatePresence } from "motion/react";
import { ShelfFolder } from "./ShelfFolder";
import type { Doors } from "./homeFlight";
import type { ShelfLayout } from "./homeLayout";
import type { HomeFolder } from "./homeModel";
import { paperText } from "./homePreview";

interface HomeShelfProps {
	folders: HomeFolder[];
	counts: Map<string, number>;
	layout: ShelfLayout;
	top: number;
	doors: Doors;
	previews: Map<string, string>;
	titleOf: (path: string) => string;
	onPlace: (path: string) => void;
	onGlance: (path: string | null) => void;
}

export function HomeShelf({
	folders,
	counts,
	layout,
	top,
	doors,
	previews,
	titleOf,
	onPlace,
	onGlance,
}: HomeShelfProps) {
	return (
		<div className="homeShelf">
			<AnimatePresence initial={false} custom={doors.exit}>
				{folders.map((folder, index) => (
					<ShelfFolder
						key={folder.path}
						folder={folder}
						sheets={folder.notePaths.slice(0, 2).map((path) => ({
							path,
							title: titleOf(path),
							text: paperText(previews.get(path) ?? ""),
						}))}
						count={counts.get(folder.path) ?? 0}
						spot={{ x: layout.spots[index].x, y: top + layout.spots[index].y }}
						scale={layout.scale}
						entry={doors.entry}
						onGlance={(on) => onGlance(on ? folder.path : null)}
						onOpen={() => onPlace(folder.path)}
					/>
				))}
			</AnimatePresence>
		</div>
	);
}
