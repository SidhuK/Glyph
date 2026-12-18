import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Copy01Icon, PlayIcon, Tick02Icon } from "@hugeicons/core-free-icons";
import type { Editor } from "@tiptap/core";
import { EditorContent } from "@tiptap/react";
import { memo } from "react";
import { useTranslation } from "react-i18next";
import { TableInlineControls } from "./TableInlineControls";
import { TableCopyControl } from "./table/TableCopyControl";
import { useTableCopyControl } from "./table/useTableCopyControl";
import {
	type SupportedCodeBlockLanguage,
	getCodeBlockLanguageOptions,
} from "./extensions/codeBlockHighlighting";
import type { SelectedCodeBlockState, TableInlineControlsProps } from "./noteEditorOverlayTypes";
import { RolloverTaskActions } from "./rollover/RolloverTaskActions";
import type { RolloverTaskActions as RolloverTaskActionsConfig } from "./types";

interface NoteEditorSurfaceProps {
	editor: Editor | null;
	mode: "rich" | "preview" | "plain";
	colorfulHeadings: boolean;
	showHeadingPrefixes: boolean;
	canEdit: boolean;
	hostRef: (node: HTMLDivElement | null) => void;
	hostNode: HTMLDivElement | null;
	rolloverTaskActions?: RolloverTaskActionsConfig | null;

	tableControls: TableInlineControlsProps | null;

	codeBlock: {
		selected: SelectedCodeBlockState | null;
		language: SupportedCodeBlockLanguage | null;
		copied: boolean;
		onCodeBlockActionMouseDown: (event: React.MouseEvent<HTMLElement>) => void;
		onApplyLanguage: (language: SupportedCodeBlockLanguage) => void;
		onCopy: () => void;
		canPreview: boolean;
		onPreview: () => void;
	};
}

export const NoteEditorSurface = memo(function NoteEditorSurface({
	editor,
	mode,
	colorfulHeadings,
	showHeadingPrefixes,
	canEdit,
	hostRef,
	hostNode,
	rolloverTaskActions,
	tableControls,
	codeBlock,
}: NoteEditorSurfaceProps) {
	const { t } = useTranslation("editor");
	const tableCopy = useTableCopyControl(editor, mode === "rich" && canEdit);
	const languageOptions = getCodeBlockLanguageOptions();
	const hostClassName = [
		"tiptapHostInline",
		mode === "preview" ? "is-preview" : "",
		"nodrag",
		"nopan",
		"nowheel",
	]
		.filter(Boolean)
		.join(" ");

	return (
		<div
			ref={hostRef}
			className={hostClassName}
			data-colorful-headings={mode === "rich" && colorfulHeadings ? "true" : undefined}
			data-heading-prefixes={mode === "rich" && showHeadingPrefixes ? "true" : undefined}
			onMouseMove={tableCopy.onHostMouseMove}
			onMouseLeave={tableCopy.onHostMouseLeave}
		>
			<EditorContent editor={editor} />
			{canEdit && editor && hostNode && rolloverTaskActions ? (
				<RolloverTaskActions actions={rolloverTaskActions} editor={editor} host={hostNode} />
			) : null}
			{/* Rendered first so the column "+" control stays on top where they overlap. */}
			{tableCopy.control ? <TableCopyControl {...tableCopy.control} /> : null}
			{canEdit && tableControls ? <TableInlineControls {...tableControls} /> : null}
			{canEdit && codeBlock.selected ? (
				<div
					className="codeBlockInlineControls"
					style={{
						top: `${codeBlock.selected.top}px`,
						left: `${codeBlock.selected.controlsLeft}px`,
					}}
				>
					<select
						className="codeBlockLanguageSelect"
						value={codeBlock.language ?? "plaintext"}
						onChange={(event) => {
							const option = languageOptions.find(
								(candidate) => candidate.value === event.currentTarget.value,
							);
							if (option) codeBlock.onApplyLanguage(option.value);
						}}
						aria-label={t("codeBlock.setLanguage")}
					>
						{languageOptions.map((option) => (
							<option key={option.value} value={option.value}>
								{option.label}
							</option>
						))}
					</select>
				</div>
			) : null}
			{canEdit && codeBlock.selected ? (
				<div
					className="codeBlockActionBtns"
					style={{
						top: `${codeBlock.selected.top}px`,
						left: `${codeBlock.selected.controlsRight}px`,
					}}
				>
					{codeBlock.canPreview ? (
						<button
							type="button"
							className="codeBlockActionBtn"
							onMouseDown={codeBlock.onCodeBlockActionMouseDown}
							onClick={codeBlock.onPreview}
							title={t("codeBlock.runPreview")}
							aria-label={t("codeBlock.runPreview")}
						>
							<HugeiconsIcon icon={PlayIcon} size="var(--icon-sm)" />
						</button>
					) : null}
					<button
						type="button"
						className="codeBlockActionBtn"
						data-copied={codeBlock.copied || undefined}
						onMouseDown={codeBlock.onCodeBlockActionMouseDown}
						onClick={codeBlock.onCopy}
						title={codeBlock.copied ? t("codeBlock.copied") : t("codeBlock.copy")}
						aria-label={codeBlock.copied ? t("codeBlock.copied") : t("codeBlock.copy")}
					>
						<span className="iconSwap" data-state={codeBlock.copied ? "copied" : "idle"}>
							<span className="iconSwapIcon" data-icon="idle">
								<HugeiconsIcon icon={Copy01Icon} size="var(--icon-sm)" />
							</span>
							<span className="iconSwapIcon" data-icon="copied">
								<HugeiconsIcon icon={Tick02Icon} size="var(--icon-sm)" />
							</span>
						</span>
					</button>
				</div>
			) : null}
		</div>
	);
});
