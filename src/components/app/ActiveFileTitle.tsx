import { useCallback, useEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { basename, splitEditableFileName } from "../../utils/path";
import { MorphText } from "../ui/MorphText";

interface ActiveFileTitleProps {
	path: string | null;
	renamedFrom?: string;
	onRenameFile: (path: string, nextName: string) => Promise<string | null>;
	onContextMenu?: (event: MouseEvent<HTMLButtonElement>) => void;
}

export function ActiveFileTitle({
	path,
	renamedFrom,
	onRenameFile,
	onContextMenu,
}: ActiveFileTitleProps) {
	const { t } = useTranslation("shell");
	const fileName = path ? basename(path) : "";
	const editableName = splitEditableFileName(fileName);
	const activeTitleKey = path ?? "";
	const [isRenaming, setIsRenaming] = useState(false);
	const [draftName, setDraftName] = useState(editableName.stem);
	const [committedFromName, setCommittedFromName] = useState<string | null>(null);
	const inputRef = useRef<HTMLInputElement | null>(null);
	const submittedRef = useRef(false);

	useEffect(() => {
		setIsRenaming(false);
		setDraftName(activeTitleKey ? editableName.stem : "");
		submittedRef.current = false;
	}, [activeTitleKey, editableName.stem]);

	useEffect(() => {
		if (!isRenaming) return;
		inputRef.current?.focus();
		inputRef.current?.select();
	}, [isRenaming]);

	const commitRename = useCallback(async () => {
		if (!path || submittedRef.current) return;
		submittedRef.current = true;
		const fallbackName = editableName.stem || t("tabs.untitled");
		const nextStem = draftName.trim() || fallbackName;
		const nextName = `${nextStem}${editableName.ext || ".md"}`;
		if (nextName === fileName) {
			setIsRenaming(false);
			return;
		}
		setCommittedFromName(editableName.stem);
		try {
			await onRenameFile(path, nextName);
		} finally {
			setIsRenaming(false);
		}
	}, [draftName, editableName.ext, editableName.stem, fileName, onRenameFile, path, t]);

	const cancelRename = useCallback(() => {
		submittedRef.current = true;
		setDraftName(editableName.stem);
		setIsRenaming(false);
	}, [editableName.stem]);

	if (!path) return null;

	if (isRenaming) {
		return (
			<input
				ref={inputRef}
				className="plainTextInput mainTabActiveTitleInput"
				value={draftName}
				placeholder={t("tabs.untitled")}
				aria-label={t("tabs.renameCurrent")}
				onChange={(event) => {
					submittedRef.current = false;
					setDraftName(event.target.value);
				}}
				onBlur={() => void commitRename()}
				onKeyDown={(event: KeyboardEvent<HTMLInputElement>) => {
					if (event.key === "Enter") {
						event.preventDefault();
						void commitRename();
						return;
					}
					if (event.key === "Escape") {
						event.preventDefault();
						cancelRename();
					}
				}}
			/>
		);
	}

	return (
		<button
			type="button"
			className="mainTabActiveTitle"
			title={t("tabs.renameNamed", { name: fileName })}
			aria-label={t("tabs.renameNamed", { name: fileName })}
			onClick={() => {
				submittedRef.current = false;
				setCommittedFromName(null);
				setDraftName(editableName.stem);
				setIsRenaming(true);
			}}
			onContextMenu={onContextMenu}
		>
			<MorphText
				className="mainTabActiveTitleText"
				text={editableName.stem}
				sourceKey={path}
				morphFromKey={renamedFrom}
				mountFromText={committedFromName}
			/>
		</button>
	);
}
