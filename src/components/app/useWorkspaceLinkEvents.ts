import { useCallback, useEffect } from "react";
import type { UseFileTreeResult } from "../../hooks/useFileTree";
import { isGlyphDeeplink } from "../../lib/deeplink";
import { openDeeplink } from "../../lib/deeplinkOpen";
import { pdfPageFromAnchor, requestPdfPage } from "../../lib/pdfDocument";
import { invoke } from "../../lib/tauri";
import {
	isImagePath,
	isMarkdownCreatablePath,
	isMarkdownPath,
	isPdfPath,
	normalizeRelPath,
	parentDir,
} from "../../utils/path";
import {
	MARKDOWN_LINK_CLICK_EVENT,
	type MarkdownLinkClickDetail,
	PERSON_CLICK_EVENT,
	type PersonClickDetail,
	TAG_CLICK_EVENT,
	type TagClickDetail,
	WIKI_LINK_CLICK_EVENT,
	dispatchInternalAnchorClick,
	isWikiLinkClickEvent,
} from "../editor/markdown/editorEvents";
import { requestHeadingNavigation } from "../editor/markdown/headingAnchor";

interface UseWorkspaceLinkEventsArgs {
	activeMarkdownTabPath: string | null;
	fileTree: UseFileTreeResult;
	noteSidePeekEnabled: boolean;
	openPalette: (mode: "commands" | "search", query?: string) => void;
	openWorkspaceFile: (path: string) => Promise<void>;
	openBrowseNote: (path: string) => Promise<void>;
	setError: (error: string) => void;
}

export function useWorkspaceLinkEvents({
	activeMarkdownTabPath,
	fileTree,
	noteSidePeekEnabled,
	openPalette,
	openWorkspaceFile,
	openBrowseNote,
	setError,
}: UseWorkspaceLinkEventsArgs) {
	const openOrCreateWikiLinkTarget = useCallback(
		async (
			rawTarget: string,
			sourcePath: string | null,
			headingAnchor?: string | null,
		): Promise<string | null> => {
			const targetWithoutAnchor = rawTarget.split("#", 1)[0];
			const normalizedTarget = normalizeRelPath(targetWithoutAnchor);
			if (!normalizedTarget) return null;
			if (isPdfPath(normalizedTarget)) {
				const resolved = await invoke("space_resolve_wikilink", {
					target: normalizedTarget,
				});
				if (resolved) {
					const page = pdfPageFromAnchor(headingAnchor);
					if (page) requestPdfPage(resolved, page);
					await openWorkspaceFile(resolved);
					return resolved;
				}
				setError(`Could not resolve PDF wikilink: ${rawTarget}`);
				return null;
			}
			if (!isMarkdownCreatablePath(normalizedTarget)) {
				setError(`Only markdown notes are creatable via [[...]]: ${rawTarget}`);
				return null;
			}

			const resolved = await invoke("space_resolve_wikilink", {
				target: normalizedTarget,
			});
			if (resolved) {
				if (headingAnchor) {
					requestHeadingNavigation({
						path: resolved,
						anchor: headingAnchor,
					});
				}
				await openBrowseNote(resolved);
				return resolved;
			}

			const sourceDir = sourcePath ? parentDir(sourcePath) : "";
			const hasExplicitPath = normalizedTarget.includes("/");
			const nextRelPathBase =
				hasExplicitPath || !sourceDir ? normalizedTarget : `${sourceDir}/${normalizedTarget}`;
			const nextRelPath = isMarkdownPath(nextRelPathBase)
				? nextRelPathBase
				: `${nextRelPathBase}.md`;
			const createdPath = await fileTree.createMarkdownFileAtPath({
				path: nextRelPath,
				text: "",
				openParentDir: parentDir(nextRelPath),
			});
			if (createdPath) {
				await openWorkspaceFile(createdPath);
				return createdPath;
			}

			setError("");
			const fallbackResolved = await invoke("space_resolve_wikilink", {
				target: normalizedTarget,
			});
			if (fallbackResolved) {
				if (headingAnchor) {
					requestHeadingNavigation({
						path: fallbackResolved,
						anchor: headingAnchor,
					});
				}
				await openBrowseNote(fallbackResolved);
				return fallbackResolved;
			}

			setError(`Could not resolve wikilink: ${rawTarget}`);
			return null;
		},
		[fileTree, openBrowseNote, openWorkspaceFile, setError],
	);

	useEffect(() => {
		const onWikiLinkClick = (event: Event) => {
			if (!isWikiLinkClickEvent(event)) return;
			const detail = event.detail;
			if (!detail.target) return;
			void (async () => {
				try {
					const targetWithoutAnchor = detail.target.split("#", 1)[0];
					const normalizedTarget = normalizeRelPath(targetWithoutAnchor);
					if (!normalizedTarget) return;

					if (isImagePath(normalizedTarget)) {
						const resolvedImage = await invoke("space_resolve_image_wikilink", {
							target: normalizedTarget,
						});
						if (resolvedImage) {
							await openWorkspaceFile(resolvedImage);
							return;
						}
						setError(`Could not resolve image wikilink: ${detail.target}`);
						return;
					}

					const sourcePath = detail.sourcePath ?? activeMarkdownTabPath;
					if (isPdfPath(normalizedTarget)) {
						await openOrCreateWikiLinkTarget(detail.target, sourcePath, detail.anchor);
						return;
					}

					if (!isMarkdownCreatablePath(normalizedTarget)) {
						setError(`Unsupported non-markdown wikilink target: ${detail.target}`);
						return;
					}
					const headingAnchor = detail.anchorKind === "heading" ? detail.anchor : null;
					const openedPath = await openOrCreateWikiLinkTarget(
						detail.target,
						sourcePath,
						headingAnchor,
					);
					if (openedPath && headingAnchor && !noteSidePeekEnabled) {
						dispatchInternalAnchorClick({
							anchor: `#${headingAnchor}`,
							sourcePath: openedPath,
						});
					}
				} catch (e) {
					setError(`Failed to open wikilink: ${e instanceof Error ? e.message : String(e)}`);
				}
			})();
		};
		const onMarkdownLinkClick = (event: Event) => {
			const detail = (event as CustomEvent<MarkdownLinkClickDetail>).detail;
			if (!detail?.href) return;
			void (async () => {
				try {
					if (isGlyphDeeplink(detail.href)) {
						await openDeeplink(detail.href);
						return;
					}
					const resolved = await invoke("space_resolve_markdown_link", {
						href: detail.href,
						sourcePath: detail.sourcePath,
					});
					const pageAnchor = detail.href.split("#")[1];
					if (resolved) {
						const page = isPdfPath(resolved) ? pdfPageFromAnchor(pageAnchor) : null;
						if (page) requestPdfPage(resolved, page);
						await openBrowseNote(resolved);
						return;
					}
					const wikiFallback = await invoke("space_resolve_wikilink", {
						target: detail.href,
					});
					if (wikiFallback) {
						const page = isPdfPath(wikiFallback) ? pdfPageFromAnchor(pageAnchor) : null;
						if (page) requestPdfPage(wikiFallback, page);
						await openBrowseNote(wikiFallback);
						return;
					}
					setError(`Could not resolve markdown link: ${detail.href}`);
				} catch (e) {
					setError(`Failed to open markdown link: ${e instanceof Error ? e.message : String(e)}`);
				}
			})();
		};
		const onTagClick = (event: Event) => {
			const detail = (event as CustomEvent<TagClickDetail>).detail;
			if (!detail?.tag) return;
			const tag = detail.tag.startsWith("#") ? detail.tag : `#${detail.tag}`;
			openPalette("search", detail.tagOnly ? `${tag} tag:only` : tag);
		};
		const onPersonClick = (event: Event) => {
			const detail = (event as CustomEvent<PersonClickDetail>).detail;
			if (!detail?.handle) return;
			openPalette("search", detail.handle.startsWith("@") ? detail.handle : `@${detail.handle}`);
		};
		window.addEventListener(WIKI_LINK_CLICK_EVENT, onWikiLinkClick);
		window.addEventListener(MARKDOWN_LINK_CLICK_EVENT, onMarkdownLinkClick);
		window.addEventListener(TAG_CLICK_EVENT, onTagClick);
		window.addEventListener(PERSON_CLICK_EVENT, onPersonClick);
		return () => {
			window.removeEventListener(WIKI_LINK_CLICK_EVENT, onWikiLinkClick);
			window.removeEventListener(MARKDOWN_LINK_CLICK_EVENT, onMarkdownLinkClick);
			window.removeEventListener(TAG_CLICK_EVENT, onTagClick);
			window.removeEventListener(PERSON_CLICK_EVENT, onPersonClick);
		};
	}, [
		activeMarkdownTabPath,
		noteSidePeekEnabled,
		openBrowseNote,
		openOrCreateWikiLinkTarget,
		openPalette,
		openWorkspaceFile,
		setError,
	]);
}
