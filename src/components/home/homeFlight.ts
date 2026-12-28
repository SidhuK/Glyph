import { type Spot, folderMouths, headingHeight, layoutShelf } from "./homeLayout";
import { type HomeFolder, childFolderOf } from "./homeModel";

export interface Flight {
	viewKey: string;
	place: string | null;
	previousPlace: string | null;
	flying: boolean;
}

export interface Doors {
	entry: Spot | null;
	exit: Spot | null;
}

export function shelfTopFor(place: string | null, textScale: number): number {
	return place === null ? 0 : headingHeight(textScale);
}

function doorTo(mouths: Map<string, Spot>, inner: string | null, outer: string | null) {
	if (inner === null) return null;
	return mouths.get(childFolderOf(`${inner}/`, outer) ?? "") ?? null;
}

export function doorsFor(
	{ place, previousPlace }: Flight,
	mouths: Map<string, Spot>,
	previousFolders: HomeFolder[],
	width: number,
	textScale: number,
): Doors {
	if (place === previousPlace) return { entry: null, exit: null };
	const previousMouths = folderMouths(
		previousFolders,
		layoutShelf(previousFolders.length, width, textScale),
		shelfTopFor(previousPlace, textScale),
	);
	return {
		entry: doorTo(previousMouths, place, previousPlace),
		exit: doorTo(mouths, previousPlace, place),
	};
}
