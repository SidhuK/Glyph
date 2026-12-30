import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Folder01Icon } from "@hugeicons/core-free-icons";
import type { Ref } from "react";
import { useTranslation } from "react-i18next";
import { uniqueSiblingFileName } from "../../hooks/fileTreeHelpers";
import { validateFolderName } from "../../lib/fileTreeFolderName";
import { InlineRenameInput } from "../InlineRenameInput";
import { buildRowStyle, treeItemStyle } from "./fileTreeItemHelpers";
import type { NewFolderDraft } from "./useNewFolderDraft";

interface FileTreeNewFolderRowProps {
	draft: NewFolderDraft;
	depth: number;
	virtualRowRef: Ref<HTMLLIElement>;
	virtualStart: number;
	virtualRowIndex: number;
}

export function FileTreeNewFolderRow({
	draft,
	depth,
	virtualRowRef,
	virtualStart,
	virtualRowIndex,
}: FileTreeNewFolderRowProps) {
	const { t } = useTranslation("shell");
	const defaultName = t("fileTree.newFolderName");

	const findProblem = (name: string) => {
		const problem = validateFolderName(
			name,
			draft.siblings.map((entry) => entry.name),
		);
		return problem && t(`fileTree.folderNameProblem.${problem}`);
	};

	return (
		<li
			ref={virtualRowRef}
			className="fileTreeItem"
			style={treeItemStyle(virtualStart, depth)}
			data-index={virtualRowIndex}
		>
			<div className="fileTreeRowShell">
				<div className="fileTreeRow" style={buildRowStyle(depth)}>
					<HugeiconsIcon
						icon={Folder01Icon}
						size="var(--icon-lg)"
						className="fileTreeChevron fileTreeFolderIcon"
					/>
					<InlineRenameInput
						initialValue={uniqueSiblingFileName(draft.siblings, defaultName)}
						className="plainTextInput fileTreeRenameInput"
						placeholder={defaultName}
						findProblem={findProblem}
						onCommit={draft.onCommit}
						onCancel={draft.onCancel}
					/>
				</div>
			</div>
		</li>
	);
}
