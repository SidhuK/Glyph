import { useCallback, useMemo, useRef, useState } from "react";
import type { Pdfjs } from "./pdfjsLib";
import { loadPdfjs } from "./pdfjsLib";
import { onPdfPageRequest, takePdfPageRequest } from "../../lib/pdfDocument";
import { type HighlightEditor, commentText, isHighlightEditor } from "./highlightComment";
import { PdfSaveQueue, saveAfterEditorCommands } from "./PdfSaveQueue";

const HIGHLIGHT_COLORS = "yellow=#FFFF98,green=#53FFBC,blue=#80EBFF,pink=#FFCBE6,red=#FF4F5F";

export type PdfTool = "select" | "highlight" | "text";

interface PdfReader {
	pdfjs: Pdfjs;
	viewer: InstanceType<Pdfjs["viewer"]["PDFViewer"]>;
	document: Awaited<ReturnType<Pdfjs["lib"]["getDocument"]>["promise"]>;
}

export type PdfSaveState = "dirty" | "saving" | "saved";

interface UsePdfViewerArgs {
	relPath: string;
	bytes: Uint8Array;
	diskEtag: string;
	write: (bytes: Uint8Array, baseEtag: string) => Promise<string>;
	onSaveStateChange: (state: PdfSaveState) => void;
	onError: (error: unknown) => void;
	onLoadError: (error: unknown) => void;
}

function editorModeFor(pdfjs: Pdfjs, tool: PdfTool): number {
	const { AnnotationEditorType } = pdfjs.lib;
	if (tool === "highlight") return AnnotationEditorType.HIGHLIGHT;
	if (tool === "text") return AnnotationEditorType.FREETEXT;
	return AnnotationEditorType.NONE;
}

export function usePdfViewer({
	relPath,
	bytes,
	diskEtag,
	write,
	onSaveStateChange,
	onError,
	onLoadError,
}: UsePdfViewerArgs) {
	const readerRef = useRef<PdfReader | null>(null);
	const [initialEtag] = useState(diskEtag);
	const saveQueue = useMemo(
		() =>
			new PdfSaveQueue({
				initialEtag,
				serialize: async () => {
					const document = readerRef.current?.document;
					if (!document) throw new Error("PDF is not open");
					return document.saveDocument();
				},
				write,
				onStateChange: onSaveStateChange,
				onError,
			}),
		[initialEtag, onError, onSaveStateChange, write],
	);
	const [pageNumber, setPageNumber] = useState(1);
	const [pageCount, setPageCount] = useState(0);
	const [scale, setScale] = useState(1);
	const [tool, setToolState] = useState<PdfTool>("select");
	const selectedEditorRef = useRef<HighlightEditor | null>(null);
	const [selectedHighlight, setSelectedHighlight] = useState<{
		id: string;
		comment: string;
	} | null>(null);

	const containerRef = useCallback(
		(container: HTMLDivElement | null) => {
			if (!container) return;
			let disposed = false;
			const abortController = new AbortController();
			let loadingTask: ReturnType<Pdfjs["lib"]["getDocument"]> | null = null;
			let mountedViewer: PdfReader["viewer"] | null = null;
			let openedReader: PdfReader | null = null;
			let stopPageRequests: (() => void) | null = null;
			const open = async () => {
				const pdfjs = await loadPdfjs();
				if (disposed) return;
				const eventBus = new pdfjs.viewer.EventBus();
				const linkService = new pdfjs.viewer.PDFLinkService({ eventBus });
				const viewerOptions = {
					container,
					eventBus,
					linkService,
					annotationEditorMode: pdfjs.lib.AnnotationEditorType.NONE,
					enableHighlightFloatingButton: true,
					annotationEditorHighlightColors: HIGHLIGHT_COLORS,
					abortSignal: abortController.signal,
				};
				const viewer = new pdfjs.viewer.PDFViewer(viewerOptions);
				mountedViewer = viewer;
				linkService.setViewer(viewer);
				const goToRequestedPage = () => {
					const page = takePdfPageRequest(relPath);
					if (page) viewer.currentPageNumber = Math.min(page, viewer.pagesCount);
				};
				eventBus.on("pagesinit", () => {
					viewer.currentScaleValue = "page-width";
					goToRequestedPage();
				});
				stopPageRequests = onPdfPageRequest((path) => {
					if (path === relPath && viewer.pagesCount > 0) goToRequestedPage();
				});
				let editorManager: InstanceType<Pdfjs["lib"]["AnnotationEditorUIManager"]> | null = null;
				eventBus.on(
					"annotationeditoruimanager",
					(event: { uiManager: InstanceType<Pdfjs["lib"]["AnnotationEditorUIManager"]> }) => {
						editorManager = event.uiManager;
						saveAfterEditorCommands(event.uiManager, () => {
							if (!disposed) saveQueue.enqueue();
						});
					},
				);
				const syncSelectedHighlight = () => {
					const selected: unknown = editorManager?.hasSelection
						? editorManager.firstSelectedEditor
						: null;
					const editor = isHighlightEditor(selected) ? selected : null;
					selectedEditorRef.current = editor;
					setSelectedHighlight(editor && { id: editor.id, comment: commentText(editor) });
				};
				eventBus.on("editingstateschanged", syncSelectedHighlight);
				eventBus.on("annotationeditorparamschanged", syncSelectedHighlight);
				eventBus.on("pagechanging", (event: { pageNumber: number }) => {
					setPageNumber(event.pageNumber);
				});
				eventBus.on("scalechanging", (event: { scale: number }) => setScale(event.scale));
				eventBus.on("annotationeditormodechanged", (event: { mode: number }) => {
					const { AnnotationEditorType } = pdfjs.lib;
					setToolState(
						event.mode === AnnotationEditorType.HIGHLIGHT
							? "highlight"
							: event.mode === AnnotationEditorType.FREETEXT
								? "text"
								: "select",
					);
				});
				eventBus.on("showannotationeditorui", (event: { mode: number }) => {
					viewer.annotationEditorMode = { mode: event.mode };
				});
				loadingTask = pdfjs.lib.getDocument({ data: bytes.slice() });
				const document = await loadingTask.promise;
				if (disposed) return;
				Object.assign(document.annotationStorage, { onSetModified: () => saveQueue.enqueue() });
				viewer.setDocument(document);
				linkService.setDocument(document);
				setPageCount(document.numPages);
				openedReader = { pdfjs, viewer, document };
				readerRef.current = openedReader;
			};
			open().catch((cause: unknown) => {
				if (!disposed) onLoadError(cause);
			});
			return () => {
				disposed = true;
				stopPageRequests?.();
				void saveQueue.flush().finally(() => {
					if (readerRef.current === openedReader) readerRef.current = null;
					mountedViewer?.setDocument(null);
					abortController.abort();
					void loadingTask?.destroy();
				});
			};
		},
		[bytes, onLoadError, relPath, saveQueue],
	);

	const setTool = useCallback((next: PdfTool) => {
		const reader = readerRef.current;
		if (!reader) return;
		reader.viewer.annotationEditorMode = { mode: editorModeFor(reader.pdfjs, next) };
	}, []);

	const zoom = useCallback((direction: "in" | "out") => {
		const viewer = readerRef.current?.viewer;
		if (!viewer) return;
		if (direction === "in") viewer.increaseScale();
		else viewer.decreaseScale();
	}, []);

	const setComment = useCallback(
		(text: string) => {
			const editor = selectedEditorRef.current;
			if (!editor) return;
			const next = text.trim();
			if (next === commentText(editor).trim()) return;
			editor.comment = next || null;
			saveQueue.enqueue();
			setSelectedHighlight({ id: editor.id, comment: commentText(editor) });
		},
		[saveQueue],
	);

	return {
		containerRef,
		pageNumber,
		pageCount,
		scale,
		tool,
		setTool,
		zoom,
		selectedHighlight,
		setComment,
	};
}
