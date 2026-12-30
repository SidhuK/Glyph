import { compareEntriesForSort, filterVisibleFileTreeEntries } from "../../hooks/fileTreeHelpers";
import type { FileTreeSortMode } from "../../lib/settings";
import type { FsEntry } from "../../lib/tauri";
import { parentDir } from "../../utils/path";

type FileTreeRow =
	| { kind: "entry"; id: string; entry: FsEntry; depth: number }
	| { kind: "newFolder"; id: string; depth: number };

interface FlattenFileTreeOptions {
	entries: FsEntry[];
	rootPath: string;
	childrenByDir: Record<string, FsEntry[] | undefined>;
	expandedDirs: Set<string>;
	showNonMarkdownFiles: boolean;
	sortMode: FileTreeSortMode;
	newFolderParentPath: string | null;
}

export function flattenVisibleFileTreeRows({
	entries,
	rootPath,
	childrenByDir,
	expandedDirs,
	showNonMarkdownFiles,
	sortMode,
	newFolderParentPath,
}: FlattenFileTreeOptions): FileTreeRow[] {
	const rows: FileTreeRow[] = [];
	const walk = (currentEntries: FsEntry[], dirPath: string, depth: number) => {
		if (dirPath === newFolderParentPath) {
			rows.push({ kind: "newFolder", id: `new-folder:${dirPath}`, depth });
		}
		const visibleEntries = filterVisibleFileTreeEntries(currentEntries, showNonMarkdownFiles)
			.slice()
			.sort(compareEntriesForSort(sortMode));
		for (const entry of visibleEntries) {
			rows.push({
				kind: "entry",
				id: entry.rel_path.trim() || `${entry.kind}:${entry.name.trim()}:${depth}`,
				entry,
				depth,
			});
			if (entry.kind !== "dir" || !expandedDirs.has(entry.rel_path)) continue;
			const childEntries = childrenByDir[entry.rel_path];
			if (childEntries) walk(childEntries, entry.rel_path, depth + 1);
		}
	};
	walk(entries, rootPath, 0);
	return rows;
}

export function nearestVisibleDir(rows: FileTreeRow[], openNotePath: string | null): string | null {
	if (!openNotePath) return null;
	const visiblePaths = new Set(
		rows.flatMap((row) => (row.kind === "entry" ? [row.entry.rel_path] : [])),
	);
	if (visiblePaths.has(openNotePath)) return null;
	let dirPath = parentDir(openNotePath);
	while (dirPath && !visiblePaths.has(dirPath)) dirPath = parentDir(dirPath);
	return dirPath || null;
}
