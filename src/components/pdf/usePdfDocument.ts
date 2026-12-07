import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useSpace } from "../../contexts";
import { pdfDocumentQueryKey } from "../../lib/pdfDocument";
import { invoke, writeSpacePdf } from "../../lib/tauri";

export interface LoadedPdfDocument {
	revision: number;
	diskEtag: string;
	bytes: Uint8Array<ArrayBuffer>;
}

async function sha256Hex(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
	const digest = await crypto.subtle.digest("SHA-256", bytes);
	return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export function usePdfDocumentQuery(relPath: string) {
	const { spacePath } = useSpace();
	const queryClient = useQueryClient();
	const queryKey = pdfDocumentQueryKey(spacePath, relPath);
	return useQuery({
		queryKey,
		queryFn: async (): Promise<LoadedPdfDocument> => {
			const bytes = new Uint8Array(await invoke("space_read_pdf", { path: relPath }));
			const diskEtag = await sha256Hex(bytes);
			const previous = queryClient.getQueryData<LoadedPdfDocument>(queryKey);
			if (
				previous &&
				(previous.diskEtag === diskEtag || queryClient.isMutating({ mutationKey: queryKey }) > 0)
			) {
				return previous;
			}
			return { revision: (previous?.revision ?? 0) + 1, diskEtag, bytes };
		},
		staleTime: Number.POSITIVE_INFINITY,
		gcTime: 0,
	});
}

export function usePdfSaveMutation(relPath: string) {
	const { spacePath } = useSpace();
	const queryClient = useQueryClient();
	const queryKey = pdfDocumentQueryKey(spacePath, relPath);
	return useMutation({
		mutationKey: queryKey,
		mutationFn: ({ bytes, baseEtag }: { bytes: Uint8Array; baseEtag: string }) =>
			writeSpacePdf(relPath, bytes, baseEtag),
		onSuccess: (result, { bytes }) => {
			queryClient.setQueryData<LoadedPdfDocument>(
				queryKey,
				(current) => current && { ...current, diskEtag: result.etag, bytes: new Uint8Array(bytes) },
			);
		},
		onSettled: () => {
			void queryClient.invalidateQueries({ queryKey });
		},
	});
}
