import { isInTemplatesFolder } from "../../lib/templates";
import type { FileTreeAppearance } from "../../lib/tauri";
import { basename, parentDir } from "../../utils/path";
import type { ActivityNote } from "../app/activity/activityDays";
import { type EditorTextColor, isEditorTextColor } from "../editor/textColors";
import type { FolioScope } from "../folio/folioScopes";
import type { FolioItem } from "../folio/useFolioNotes";

type Appearance = Record<string, FileTreeAppearance>;

export interface DatedPath {
	note_path: string;
	updated: string | null;
}

export interface HomeFolder {
	path: string;
	name: string;
	color: EditorTextColor | null;
	icon: string | null;
	notePaths: string[];
}

export interface HomeView {
	place: string | null;
	tag: string | null;
	person: string | null;
}

export function viewOf(scope: FolioScope): HomeView {
	return {
		place: scope.kind === "folder" ? scope.folderPrefix || null : null,
		tag: scope.kind === "tag" ? scope.tag.trim().replace(/^#+/, "").toLowerCase() : null,
		person: scope.kind === "person" ? scope.handle.trim().replace(/^@+/, "").toLowerCase() : null,
	};
}

export function noteTime(note: DatedPath): number {
	return (note.updated && Date.parse(note.updated)) || 0;
}

export function newestFirst<T extends DatedPath>(notes: T[], files: T[]): T[] {
	if (!files.length) return notes;
	return [...notes, ...files].sort((left, right) => noteTime(right) - noteTime(left));
}

export function withDates(files: FolioItem[]): ActivityNote[] {
	return files.flatMap(({ note_path, title, created, updated }) =>
		created && updated ? [{ note_path, title, created, updated }] : [],
	);
}

export function isInside(path: string, folder: string | null): boolean {
	return folder === null || path.startsWith(`${folder}/`);
}

export function childFolderOf(path: string, parent: string | null): string | null {
	if (!isInside(path, parent)) return null;
	const slash = path.indexOf("/", parent === null ? 0 : parent.length + 1);
	return slash < 0 ? null : path.slice(0, slash);
}

export function foldersAbove(place: string): string[] {
	const parent = parentDir(place);
	return parent ? [...foldersAbove(parent), parent] : [];
}

export function hiddenTemplates(place: string | null, templateFolder: string | null) {
	return place !== null && isInTemplatesFolder(`${place}/_`, templateFolder)
		? null
		: templateFolder;
}

export function matchesView(note: FolioItem, { place, tag, person }: HomeView): boolean {
	return (
		isInside(note.note_path, place) &&
		(tag === null || note.tags.includes(tag)) &&
		(person === null || (note.people?.includes(person) ?? false))
	);
}

export function colorOf(path: string, appearance: Appearance): EditorTextColor | null {
	for (let at = path; at; at = parentDir(at)) {
		const color = appearance[at]?.color;
		if (color && isEditorTextColor(color)) return color;
	}
	return null;
}

export function buildFolders(
	notes: DatedPath[],
	appearance: Appearance,
	parent: string | null,
): HomeFolder[] {
	const byPath = new Map<string, string[]>();
	for (const { note_path } of notes) {
		const path = childFolderOf(note_path, parent);
		if (!path) continue;
		const group = byPath.get(path);
		if (group) group.push(note_path);
		else byPath.set(path, [note_path]);
	}
	return [...byPath].map(([path, notePaths]) => ({
		path,
		name: basename(path),
		color: colorOf(path, appearance),
		icon: appearance[path]?.icon ?? null,
		notePaths,
	}));
}

export function countByFolder(notes: DatedPath[], parent: string | null): Map<string, number> {
	const counts = new Map<string, number>();
	for (const { note_path } of notes) {
		const folder = childFolderOf(note_path, parent);
		if (folder) counts.set(folder, (counts.get(folder) ?? 0) + 1);
	}
	return counts;
}
