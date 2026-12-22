import { HEADING_HEIGHT, type Spot, folderMouths, layoutShelf } from "./homeLayout";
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

export function shelfTopFor(place: string | null): number {
	return place === null ? 0 : HEADING_HEIGHT;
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
): Doors {
	if (place === previousPlace) return { entry: null, exit: null };
	const previousMouths = folderMouths(
		previousFolders,
		layoutShelf(previousFolders.length, width),
		shelfTopFor(previousPlace),
	);
	return {
		entry: doorTo(previousMouths, place, previousPlace),
		exit: doorTo(mouths, previousPlace, place),
	};
}
