export const PDF_DOCUMENT_QUERY_ROOT = ["pdf-document"] as const;

export function pdfDocumentQueryKey(spacePath: string | null, relPath: string) {
	return [...PDF_DOCUMENT_QUERY_ROOT, spacePath, relPath] as const;
}

export function pdfPageFromAnchor(anchor: string | null | undefined): number | null {
	const match = /^page=(\d+)$/i.exec(anchor?.trim() ?? "");
	const page = match ? Number(match[1]) : 0;
	return page >= 1 ? page : null;
}

export function pdfPageLink(relPath: string, page: number): string {
	return `[[${relPath}#page=${page}]]`;
}

const pendingPageRequests = new Map<string, number>();
const pageRequestListeners = new Set<(path: string) => void>();

export function requestPdfPage(path: string, page: number): void {
	pendingPageRequests.set(path, page);
	for (const listener of pageRequestListeners) listener(path);
}

export function takePdfPageRequest(path: string): number | null {
	const page = pendingPageRequests.get(path) ?? null;
	pendingPageRequests.delete(path);
	return page;
}

export function onPdfPageRequest(listener: (path: string) => void): () => void {
	pageRequestListeners.add(listener);
	return () => pageRequestListeners.delete(listener);
}
