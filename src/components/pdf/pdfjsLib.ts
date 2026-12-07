import workerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import viewerCss from "pdfjs-dist/legacy/web/pdf_viewer.css?inline";

export const PDF_READER_SCOPE_ATTRIBUTE = "data-pdf-reader";

function installScopedViewerCss() {
	const style = document.createElement("style");
	style.textContent = `@scope ([${PDF_READER_SCOPE_ATTRIBUTE}]) {\n${viewerCss.replace(/:root/g, ":scope")}\n}`;
	document.head.append(style);
}

async function importPdfjs() {
	const lib = await import("pdfjs-dist/legacy/build/pdf.mjs");
	lib.GlobalWorkerOptions.workerSrc = workerUrl;
	Object.assign(globalThis, { pdfjsLib: lib });
	const viewer = await import("pdfjs-dist/legacy/web/pdf_viewer.mjs");
	installScopedViewerCss();
	return { lib, viewer };
}

let pdfjsPromise: ReturnType<typeof importPdfjs> | null = null;

export function loadPdfjs() {
	pdfjsPromise ??= importPdfjs();
	return pdfjsPromise;
}

export type Pdfjs = Awaited<ReturnType<typeof importPdfjs>>;
