import { ShelfFolder } from "./ShelfFolder";
import type { ShelfLayout } from "./homeLayout";
import { type HomeFolder, topFolderOf } from "./homeModel";
import { paperText } from "./homePreview";

interface HomeShelfProps {
	folders: HomeFolder[];
	counts: Map<string, number>;
	layout: ShelfLayout;
	place: string | null;
	previews: Map<string, string>;
	titleOf: (path: string) => string;
	onPlace: (path: string | null) => void;
	onGlance: (path: string | null) => void;
}

export function HomeShelf({
	folders,
	counts,
	layout,
	place,
	previews,
	titleOf,
	onPlace,
	onGlance,
}: HomeShelfProps) {
	const openFolder = place === null ? null : (topFolderOf(place) ?? place);
	return (
		<div className="homeShelf" style={{ height: layout.height }}>
			{folders.map((folder, index) => {
				const isOpen = folder.path === openFolder;
				return (
					<ShelfFolder
						key={folder.path}
						folder={folder}
						sheets={folder.notePaths.slice(0, 2).map((path) => ({
							path,
							title: titleOf(path),
							text: paperText(previews.get(path) ?? ""),
						}))}
						count={counts.get(folder.path) ?? 0}
						spot={layout.spots[index]}
						scale={layout.scale}
						open={isOpen}
						onGlance={(on) => onGlance(on ? folder.path : null)}
						onToggle={() => onPlace(isOpen ? null : folder.path)}
					/>
				);
			})}
		</div>
	);
}
