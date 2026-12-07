import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import {
	Cursor01Icon,
	HighlighterIcon,
	Link01Icon,
	Loading03Icon,
	MinusSignIcon,
	PlusSignIcon,
	TextFontIcon,
	Tick02Icon,
} from "@hugeicons/core-free-icons";
import { useCallback, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { extractErrorMessage } from "../../lib/errorUtils";
import { pdfPageLink } from "../../lib/pdfDocument";
import { toast } from "../../lib/toast";
import { PdfCommentBar } from "./PdfCommentBar";
import styles from "./PdfReaderPane.module.css";
import { type LoadedPdfDocument, usePdfDocumentQuery, usePdfSaveMutation } from "./usePdfDocument";
import { PDF_READER_SCOPE_ATTRIBUTE } from "./pdfjsLib";
import { type PdfSaveState, type PdfTool, usePdfViewer } from "./usePdfViewer";

interface PdfReaderPaneProps {
	relPath: string;
	onDirtyChange: (dirty: boolean) => void;
}

export function PdfReaderPane(props: PdfReaderPaneProps) {
	const { t } = useTranslation("shell");
	const documentQuery = usePdfDocumentQuery(props.relPath);
	if (documentQuery.isPending) return <div className={styles.root} aria-busy="true" />;
	if (documentQuery.isError) {
		return (
			<div className={styles.root} role="alert">
				<div className={styles.error}>
					{t("pdf.loadError", { message: extractErrorMessage(documentQuery.error) })}
				</div>
			</div>
		);
	}
	return (
		<LoadedPdfReader key={documentQuery.data.revision} {...props} loaded={documentQuery.data} />
	);
}

const TOOLS = [
	{ tool: "select", icon: Cursor01Icon, label: "pdf.toolSelect" },
	{ tool: "highlight", icon: HighlighterIcon, label: "pdf.toolHighlight" },
	{ tool: "text", icon: TextFontIcon, label: "pdf.toolText" },
] as const satisfies readonly { tool: PdfTool; icon: unknown; label: string }[];

function LoadedPdfReader({
	relPath,
	onDirtyChange,
	loaded,
}: PdfReaderPaneProps & { loaded: LoadedPdfDocument }) {
	const { t } = useTranslation("shell");
	const [saveState, setSaveState] = useState<PdfSaveState>("saved");
	const [error, setError] = useState<{
		key: "pdf.saveError" | "pdf.loadError";
		message: string;
	} | null>(null);
	const saveMutation = usePdfSaveMutation(relPath);
	const mutationRef = useRef(saveMutation);
	mutationRef.current = saveMutation;
	const write = useCallback(async (bytes: Uint8Array, baseEtag: string) => {
		const result = await mutationRef.current.mutateAsync({ bytes, baseEtag });
		return result.etag;
	}, []);
	const onSaveStateChange = useCallback(
		(state: PdfSaveState) => {
			setSaveState(state);
			if (state !== "saved") setError(null);
			onDirtyChange(state !== "saved");
		},
		[onDirtyChange],
	);
	const onError = useCallback(
		(cause: unknown) => setError({ key: "pdf.saveError", message: extractErrorMessage(cause) }),
		[],
	);
	const onLoadError = useCallback(
		(cause: unknown) => setError({ key: "pdf.loadError", message: extractErrorMessage(cause) }),
		[],
	);
	const [opened] = useState(loaded);
	const reader = usePdfViewer({
		relPath,
		bytes: opened.bytes,
		diskEtag: opened.diskEtag,
		write,
		onSaveStateChange,
		onError,
		onLoadError,
	});

	const copyPageLink = async () => {
		try {
			await navigator.clipboard.writeText(pdfPageLink(relPath, reader.pageNumber));
			toast.success(t("pdf.pageLinkCopied", { page: reader.pageNumber }));
		} catch (cause) {
			toast.error(t("pdf.pageLinkCopyFailed"), { description: extractErrorMessage(cause) });
		}
	};

	return (
		<div className={styles.root}>
			<div className={styles.toolbar}>
				<span className={styles.muted}>
					{t("pdf.pageOf", { page: reader.pageNumber, count: reader.pageCount })}
				</span>
				<span className={styles.separator} />
				<button
					type="button"
					className={styles.button}
					aria-label={t("pdf.zoomOut")}
					onClick={() => reader.zoom("out")}
				>
					<HugeiconsIcon icon={MinusSignIcon} size={14} />
				</button>
				<span className={styles.muted}>{Math.round(reader.scale * 100)}%</span>
				<button
					type="button"
					className={styles.button}
					aria-label={t("pdf.zoomIn")}
					onClick={() => reader.zoom("in")}
				>
					<HugeiconsIcon icon={PlusSignIcon} size={14} />
				</button>
				<span className={styles.separator} />
				{TOOLS.map(({ tool, icon, label }) => (
					<button
						key={tool}
						type="button"
						className={styles.button}
						aria-pressed={reader.tool === tool}
						title={t(label)}
						aria-label={t(label)}
						onClick={() => reader.setTool(tool)}
					>
						<HugeiconsIcon icon={icon} size={15} />
					</button>
				))}
				<span className={styles.separator} />
				<button
					type="button"
					className={styles.button}
					title={t("pdf.copyPageLink")}
					aria-label={t("pdf.copyPageLink")}
					onClick={() => void copyPageLink()}
				>
					<HugeiconsIcon icon={Link01Icon} size={15} />
				</button>
				<span className={styles.status} role="status">
					{error ? (
						<span className={styles.errorText}>{t(error.key, { message: error.message })}</span>
					) : saveState === "saved" ? (
						<>
							<HugeiconsIcon icon={Tick02Icon} size={13} />
							{t("pdf.savedInFile")}
						</>
					) : (
						<>
							<HugeiconsIcon icon={Loading03Icon} size={13} />
							{t("pdf.saving")}
						</>
					)}
				</span>
			</div>
			<div className={styles.stage} {...{ [PDF_READER_SCOPE_ATTRIBUTE]: "" }}>
				<div ref={reader.containerRef} className={styles.container}>
					<div className="pdfViewer" />
				</div>
				{reader.selectedHighlight ? (
					<PdfCommentBar highlight={reader.selectedHighlight} onSave={reader.setComment} />
				) : null}
			</div>
		</div>
	);
}
