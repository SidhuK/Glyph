import { infiniteQueryOptions, useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";
import { type AllDocsPage, navigationQueryKeys } from "../../lib/navigationPrefetch";
import type { FileTreeSortMode } from "../../lib/settings/model";
import { isInTemplatesFolder } from "../../lib/templates";
import type { AllDocsItem, FsEntry } from "../../lib/tauri";
import { invoke } from "../../lib/tauri";
import { useArchivedPaths } from "../../hooks/useNoteArchive";
import { useShowNonMarkdownFiles } from "../../hooks/useShowNonMarkdownFiles";
import {
	basename,
	displayNameFromPath,
	isExcalidrawPath,
	normalizeRelPath,
} from "../../utils/path";
import type { FolioListScope } from "./folioScopes";

export interface FolioItem extends Omit<AllDocsItem, "created" | "updated"> {
	created: string | null;
	updated: string | null;
	is_markdown: boolean;
}

interface FolioNotesFilter {
	paths?: string[] | null;
	includeFiles?: boolean;
}

const FOLIO_NOTES_PAGE_SIZE = 200;
const FOLIO_NON_MARKDOWN_FILE_LIMIT = 5_000;
const FILTERED_NOTES_GC_TIME_MS = 10_000;

function scopeQueryKey(scope: FolioListScope): readonly string[] {
	switch (scope.kind) {
		case "folder":
			return ["folder", normalizeRelPath(scope.folderPrefix)];
		case "tag":
			return ["tag", scope.tag.trim()];
		case "person":
			return ["person", scope.handle.trim()];
		case "archive":
			return ["archive"];
		default:
			return ["all"];
	}
}

function scopeInvokeArgs(scope: FolioListScope) {
	switch (scope.kind) {
		case "folder":
			return { folder_prefix: normalizeRelPath(scope.folderPrefix) || null };
		case "tag":
			return { tag: scope.tag };
		case "person":
			return { person: scope.handle };
		case "archive":
			return { archived: true };
		default:
			return {};
	}
}

function fileEntryToFolioItem(entry: FsEntry): FolioItem {
	return {
		note_path: normalizeRelPath(entry.rel_path),
		title: entry.is_markdown ? displayNameFromPath(entry.rel_path) : basename(entry.rel_path),
		preview: "",
		updated: entry.updated ?? null,
		created: entry.created ?? null,
		tags: [],
		people: [],
		is_markdown: entry.is_markdown,
	};
}

async function listNonMarkdownFiles(folderPrefix: string | null) {
	const result = await invoke("space_list_non_markdown_files", {
		dir: folderPrefix,
		limit: FOLIO_NON_MARKDOWN_FILE_LIMIT,
	});
	return {
		files: result.files.map(fileEntryToFolioItem),
		truncated: result.truncated,
	};
}

async function listNotesPage(
	scope: FolioListScope,
	sortMode: FileTreeSortMode,
	query: string,
	pinnedPaths: string[],
	paths: string[] | null,
	offset: number,
): Promise<AllDocsPage> {
	const items = await invoke("all_docs_list", {
		...scopeInvokeArgs(scope),
		limit: FOLIO_NOTES_PAGE_SIZE + 1,
		offset,
		sort_mode: sortMode,
		query: query.trim() || null,
		pinned_paths: pinnedPaths,
		...(paths ? { paths } : {}),
	});
	const pageItems = items.slice(0, FOLIO_NOTES_PAGE_SIZE);
	return {
		items: pageItems,
		nextOffset: items.length > FOLIO_NOTES_PAGE_SIZE ? offset + pageItems.length : null,
	};
}

export function folioNotesQueryOptions(
	scope: FolioListScope,
	sortMode: FileTreeSortMode,
	query: string,
	pinnedPaths: string[],
	paths: string[] | null = null,
) {
	return infiniteQueryOptions({
		queryKey: [
			"navigation",
			"all-docs",
			"folio",
			...scopeQueryKey(scope),
			sortMode,
			query.trim(),
			pinnedPaths,
			...(paths ? [paths] : []),
		],
		queryFn: ({ pageParam }) =>
			listNotesPage(scope, sortMode, query, pinnedPaths, paths, pageParam),
		initialPageParam: 0,
		getNextPageParam: (lastPage) => lastPage.nextOffset ?? undefined,
		...(query.trim() ? { gcTime: FILTERED_NOTES_GC_TIME_MS } : {}),
	});
}

function fileMatchesQuery(file: FolioItem, query: string): boolean {
	const normalizedQuery = query.trim().toLocaleLowerCase();
	if (!normalizedQuery) return true;
	return `${file.title} ${file.note_path}`.toLocaleLowerCase().includes(normalizedQuery);
}

function mergeFolioItems(notes: AllDocsItem[], files: FolioItem[], query: string) {
	const itemsByPath = new Map<string, FolioItem>();
	for (const note of notes) {
		const path = normalizeRelPath(note.note_path);
		if (!path) continue;
		itemsByPath.set(path, { ...note, note_path: path, is_markdown: true });
	}
	for (const file of files) {
		if (!file.note_path || itemsByPath.has(file.note_path) || !fileMatchesQuery(file, query))
			continue;
		itemsByPath.set(file.note_path, file);
	}
	return Array.from(itemsByPath.values());
}

export function useFolioNotes(
	scope: FolioListScope,
	sortMode: FileTreeSortMode,
	query: string,
	pinnedPaths: string[],
	templateFolder: string | null,
	{ paths = null, includeFiles = true }: FolioNotesFilter = {},
) {
	const folderPrefix =
		scope.kind === "folder" ? normalizeRelPath(scope.folderPrefix) || null : null;
	// Templates only show when their folder is browsed; All notes, tags and people skip them.
	const hiddenTemplateFolder = scope.kind === "folder" ? null : templateFolder;
	const includesNonMarkdownFiles =
		includeFiles && (scope.kind === "all" || scope.kind === "folder");
	const showNonMarkdownFiles = useShowNonMarkdownFiles();
	const { data: archivedPaths } = useArchivedPaths();

	const notesQuery = useInfiniteQuery(
		folioNotesQueryOptions(scope, sortMode, query, pinnedPaths, paths),
	);
	const filesQuery = useQuery({
		queryKey: [...navigationQueryKeys.nonMarkdownFiles(), folderPrefix],
		queryFn: () => listNonMarkdownFiles(folderPrefix),
		enabled: includesNonMarkdownFiles,
	});
	const noteCountQuery = useQuery({
		queryKey: [
			"navigation",
			"all-docs",
			"folio-count",
			...scopeQueryKey(scope),
			hiddenTemplateFolder,
		],
		queryFn: () =>
			invoke("all_docs_count", {
				...scopeInvokeArgs(scope),
				excluded_folder_prefix: hiddenTemplateFolder,
			}),
	});
	const listedFiles = useMemo(() => {
		if (!includesNonMarkdownFiles) return [];
		const files = (filesQuery.data?.files ?? []).filter(
			(file) => !archivedPaths?.inFolder(file.note_path),
		);
		return showNonMarkdownFiles === false
			? files.filter((file) => isExcalidrawPath(file.note_path))
			: files;
	}, [archivedPaths, filesQuery.data?.files, includesNonMarkdownFiles, showNonMarkdownFiles]);
	const visibleFiles = useMemo(
		() => listedFiles.filter((file) => !isInTemplatesFolder(file.note_path, hiddenTemplateFolder)),
		[hiddenTemplateFolder, listedFiles],
	);
	const filesPending =
		includesNonMarkdownFiles && (filesQuery.data === undefined || showNonMarkdownFiles === null);
	const filesTruncated = includesNonMarkdownFiles && (filesQuery.data?.truncated ?? false);
	const totalCount =
		noteCountQuery.data === undefined || filesPending || filesTruncated
			? null
			: noteCountQuery.data + visibleFiles.length;

	const items = useMemo(
		() =>
			mergeFolioItems(
				notesQuery.data?.pages.flatMap((page) => page.items) ?? [],
				listedFiles,
				query,
			).filter((item) => !isInTemplatesFolder(item.note_path, hiddenTemplateFolder)),
		[hiddenTemplateFolder, listedFiles, notesQuery.data?.pages, query],
	);
	const loadedPageCount = notesQuery.data?.pages.length ?? 0;
	const contentUpdatedAtMs = Math.max(
		notesQuery.dataUpdatedAt,
		includesNonMarkdownFiles ? filesQuery.dataUpdatedAt : 0,
	);
	const fetchNextPage = useCallback(async () => {
		const result = await notesQuery.fetchNextPage();
		return (result.data?.pages[loadedPageCount]?.items ?? []).filter(
			(item) => !isInTemplatesFolder(item.note_path, hiddenTemplateFolder),
		);
	}, [hiddenTemplateFolder, loadedPageCount, notesQuery.fetchNextPage]);

	return {
		notes: items,
		totalCount,
		contentUpdatedAtMs,
		filesTruncated,
		error: notesQuery.error ?? (includesNonMarkdownFiles ? filesQuery.error : null),
		nonMarkdownFileLimit: FOLIO_NON_MARKDOWN_FILE_LIMIT,
		hasNextPage: notesQuery.hasNextPage,
		isFetchingNextPage: notesQuery.isFetchingNextPage,
		isLoading: notesQuery.isPending,
		fetchNextPage,
	};
}
