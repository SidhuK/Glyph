import type { ArchivedPathLists } from "./tauri";

export interface ArchivedPaths {
	notes: ReadonlySet<string>;
	folders: readonly string[];
	inFolder: (path: string) => boolean;
	has: (path: string) => boolean;
}

function isWithin(path: string, folder: string): boolean {
	return path === folder || path.startsWith(`${folder}/`);
}

export function toArchivedPaths(lists: ArchivedPathLists): ArchivedPaths {
	const notes = new Set(lists.notes);
	const folders = lists.folders.filter(
		(folder) => !lists.folders.some((other) => other !== folder && isWithin(folder, other)),
	);
	const inFolder = (path: string) => folders.some((folder) => isWithin(path, folder));
	return { notes, folders, inFolder, has: (path) => notes.has(path) || inFolder(path) };
}

export function ancestorDirs(path: string): string[] {
	const segments = path.split("/").slice(0, -1);
	return ["", ...segments.map((_, index) => segments.slice(0, index + 1).join("/"))];
}
