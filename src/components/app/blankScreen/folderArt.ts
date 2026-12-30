import folderLayers from "../../../assets/blank-screen-folder.json";

export const ART_COLUMNS = 180;

export type FolderArt = ReturnType<typeof createFolderArt>;

function createFolderArt(layers: typeof folderLayers.light) {
	const dots = layers.flatMap(({ phase, paths }) =>
		paths.flatMap(({ tone, dots: path }) => {
			let column = 0;
			let row = 0;
			return Array.from(path.matchAll(/m(-?\d+) (-?\d+)/gi), ([, x, y]) => {
				column += Number(x);
				row += Number(y);
				return { column, row, tone, phase };
			});
		}),
	);
	return { dots, cells: new Set(dots.map(({ column, row }) => `${column},${row}`)) };
}

export const FOLDER_ART = {
	light: createFolderArt(folderLayers.light),
	dark: createFolderArt(folderLayers.dark),
};
